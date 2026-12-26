//! Just enough of a web server for a preview on this machine.
//!
//! A page on another site can point its own name at 127.0.0.1 and ask the
//! browser for what's here. The browser still sends that site's name, so only
//! requests for this machine by its own name get an answer.
//!
//! Every account on this machine can reach the port, so a request also has to
//! carry a secret. The address has it once, and a cookie after that.

use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Enough for any browser's headers.
const MOST: usize = 32 << 10;
/// More than a browser opens. Each takes a thread.
const MOST_AT_ONCE: usize = 64;
/// How long a whole request may take to arrive.
const PATIENCE: Duration = Duration::from_secs(5);

/// What a request has to carry. A new one each time the program starts.
pub struct Key {
    secret: String,
    /// Cookies are shared between ports, so each port's has its own name.
    cookie: String,
}

impl Key {
    /// There's no other source to fall back on, as a guessable secret is worse
    /// than no preview.
    pub fn new(port: u16) -> Result<Self, String> {
        let mut b = [0; 32];
        getrandom::fill(&mut b).map_err(|e| format!("the system gave no random numbers for a secret address: {e}"))?;
        Ok(Self { secret: b.iter().map(|b| format!("{b:02x}")).collect(), cookie: format!("mermarch-{port}") })
    }
    /// Where the page is, for the first visit.
    pub fn path(&self) -> String {
        format!("/?key={}", self.secret)
    }
    /// Takes as long for a near miss as for any other.
    fn is(&self, given: &str) -> bool {
        let (a, b) = (self.secret.as_bytes(), given.as_bytes());
        a.len() == b.len() && std::hint::black_box(a.iter().zip(b).fold(0, |d, (x, y)| std::hint::black_box(d | (x ^ y)))) == 0
    }
    fn way(&self, head: &str) -> Way {
        let mut lines = head.split("\r\n");
        let query = lines.next().and_then(|l| l.split(' ').nth(1)?.split_once('?')).map_or("", |t| t.1);
        if query.split('&').filter_map(|p| p.strip_prefix("key=")).any(|k| self.is(k)) {
            return Way::Address;
        }
        let cookies = lines.filter_map(|l| l.split_once(':')).filter(|h| h.0.eq_ignore_ascii_case("cookie")).flat_map(|h| h.1.split(';'));
        let ours = cookies.filter_map(|c| c.trim().split_once('=')).any(|(name, v)| name == self.cookie && self.is(v));
        if ours { Way::Cookie } else { Way::None }
    }
}

/// How a request carried the secret.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    None,
    Address,
    Cookie,
}

pub struct Request {
    pub path: String,
    pub query: String,
    head: bool,
    way: Way,
}

pub struct Reply {
    code: u16,
    kind: &'static str,
    body: Arc<str>,
    /// Sent with a redirect to the page.
    cookie: Option<String>,
}

impl Reply {
    pub fn html(body: Arc<str>) -> Self {
        Self { code: 200, kind: "text/html", body, cookie: None }
    }
    pub fn json(body: String) -> Self {
        Self { code: 200, kind: "application/json", body: body.into(), cookie: None }
    }
    pub fn error(code: u16, why: &str) -> Self {
        Self { code, kind: "text/plain", body: format!("{why}\n").into(), cookie: None }
    }
    /// The same for everything without the secret, whatever is wrong with it.
    fn stranger() -> Self {
        Self::error(403, "Forbidden")
    }
    fn keep(k: &Key) -> Self {
        let cookie = format!("{}={}; Path=/; HttpOnly; SameSite=Strict", k.cookie, k.secret);
        Self { code: 303, kind: "text/plain", body: "".into(), cookie: Some(cookie) }
    }
}

/// Answers until the program stops.
pub fn listen(door: &TcpListener, port: u16, key: Key, answer: impl Fn(&Request) -> Reply + Send + Sync + 'static) {
    let key = Arc::new(key);
    let (answer, busy) = (Arc::new(answer), Arc::new(AtomicUsize::new(0)));
    for s in door.incoming() {
        let Ok(mut s) = s else {
            // Usually too many open files. Asking again at once would spin.
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if busy.fetch_add(1, Ordering::SeqCst) >= MOST_AT_ONCE {
            busy.fetch_sub(1, Ordering::SeqCst);
            let _ = send(&mut s, &Reply::error(503, "too many requests at once"), false);
            continue;
        }
        let (answer, mine) = (answer.clone(), Leave(busy.clone()));
        // Dropping the closure when no thread can start gives the place back.
        let key = key.clone();
        let _ = std::thread::Builder::new().spawn(move || {
            let _mine = mine;
            serve(s, port, &key, &*answer);
        });
    }
}

struct Leave(Arc<AtomicUsize>);

impl Drop for Leave {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn serve(mut s: TcpStream, port: u16, key: &Key, answer: &dyn Fn(&Request) -> Reply) {
    let until = Instant::now() + PATIENCE;
    let _ = s.set_write_timeout(Some(PATIENCE));
    let (reply, head) = match head(&mut s, until).and_then(|h| parse(&h, port, key)) {
        Ok(r) if r.way == Way::Address => (Reply::keep(key), r.head),
        Ok(r) => (answer(&r), r.head),
        Err(Some(r)) => (r, false),
        Err(None) => return,
    };
    if send(&mut s, &reply, head).is_err() {
        return;
    }
    // Closing with unread words makes some clients lose the answer.
    let _ = s.shutdown(Shutdown::Write);
    let mut waste = [0; 4096];
    while let Some(left) = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
        if s.set_read_timeout(Some(left)).is_err() || !matches!(s.read(&mut waste), Ok(n) if n > 0) {
            break;
        }
    }
}

/// Everything up to the first empty line. No answer goes to a client that left.
fn head(s: &mut TcpStream, until: Instant) -> Result<Vec<u8>, Option<Reply>> {
    let (mut out, mut part) = (Vec::new(), [0; 4096]);
    loop {
        let slow = || Some(Reply::stranger());
        let left = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()).ok_or_else(slow)?;
        s.set_read_timeout(Some(left)).map_err(|_| None)?;
        match s.read(&mut part) {
            Ok(0) => return Err(None),
            Ok(n) => {
                let from = out.len().saturating_sub(3);
                out.extend_from_slice(&part[..n]);
                if let Some(i) = out[from..].windows(4).position(|w| w == b"\r\n\r\n") {
                    out.truncate(from + i);
                    return Ok(out);
                }
                if out.len() > MOST {
                    return Err(Some(Reply::stranger()));
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Err(slow()),
            Err(_) => return Err(None),
        }
    }
}

fn parse(head: &[u8], port: u16, key: &Key) -> Result<Request, Option<Reply>> {
    let bad = |code, why: &str| Some(Reply::error(code, why));
    let text = std::str::from_utf8(head).map_err(|_| Some(Reply::stranger()))?;
    let way = key.way(text);
    if way == Way::None {
        return Err(Some(Reply::stranger()));
    }
    let mut lines = text.split("\r\n");
    let first: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
    let [method, target, version] = first[..] else { return Err(bad(400, "this isn't a web request")) };
    if !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(bad(400, "this isn't a web request"));
    }
    let (mut hosts, mut origins) = (vec![], vec![]);
    for l in lines {
        let (name, v) = l.split_once(':').ok_or_else(|| bad(400, "a header has no name"))?;
        match name.to_ascii_lowercase().as_str() {
            "host" => hosts.push(v.trim()),
            "origin" => origins.push(v.trim()),
            _ => {}
        }
    }
    let [host] = hosts[..] else { return Err(bad(400, "a request needs one Host")) };
    if !local(host, port) || origins.iter().any(|o| !o.strip_prefix("http://").is_some_and(|o| local(o, port))) {
        return Err(bad(403, &format!("this only answers to 127.0.0.1:{port} and localhost:{port}")));
    }
    if !matches!(method, "GET" | "HEAD") {
        return Err(bad(405, "this only answers GET"));
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    Ok(Request { path: path.into(), query: query.into(), head: method == "HEAD", way })
}

/// This machine, at this port. Browsers leave port 80 out.
fn local(host: &str, port: u16) -> bool {
    let host = host.to_ascii_lowercase();
    let name = host.strip_suffix(&format!(":{port}")).unwrap_or(if port == 80 { &host } else { "" });
    matches!(name, "127.0.0.1" | "localhost")
}

fn send(s: &mut TcpStream, r: &Reply, head: bool) -> std::io::Result<()> {
    let name = match r.code {
        200 => "OK",
        303 => "See Other",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Service Unavailable",
    };
    let mut out = format!(
        "HTTP/1.1 {} {name}\r\nContent-Type: {}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nCross-Origin-Resource-Policy: same-origin\r\nReferrer-Policy: no-referrer\r\n{}\r\n",
        r.code,
        r.kind,
        r.body.len(),
        r.cookie.as_ref().map_or(String::new(), |c| format!("Location: /\r\nSet-Cookie: {c}\r\n"))
    );
    if !head {
        out.push_str(&r.body);
    }
    s.write_all(out.as_bytes())?;
    s.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Key {
        Key { secret: "ab12".into(), cookie: "mermarch-5000".into() }
    }

    fn code(head: &str) -> u16 {
        ask(&format!("{head}\nCookie: mermarch-5000=ab12"))
    }

    fn ask(head: &str) -> u16 {
        match parse(head.replace('\n', "\r\n").as_bytes(), 5000, &key()) {
            Ok(_) => 200,
            Err(r) => r.map_or(0, |r| r.code),
        }
    }

    #[test]
    fn only_this_machine_by_name() {
        for host in ["127.0.0.1:5000", "localhost:5000", "LOCALHOST:5000"] {
            assert_eq!(code(&format!("GET / HTTP/1.1\nHost: {host}")), 200, "{host}");
        }
        for host in ["evil.com:5000", "evil.com", "127.0.0.1", "127.0.0.1:80", "localhost.evil.com:5000", "127.0.0.1:5000.evil.com", "x@localhost:5000", ":5000", ""] {
            assert_eq!(code(&format!("GET / HTTP/1.1\nHost: {host}")), 403, "{host}");
        }
        assert!(local("localhost", 80) && !local("evil.com", 80));
    }

    #[test]
    fn only_with_the_secret() {
        let way = |head: &str| key().way(&head.replace('\n', "\r\n"));
        for (head, want) in [
            ("GET /?key=ab12 HTTP/1.1", Way::Address),
            ("GET /?a&key=x&key=ab12 HTTP/1.1", Way::Address),
            ("GET /\ncookie: x=1; mermarch-5000=ab12", Way::Cookie),
            ("GET /\nCookie: mermarch-5000=old\nCookie: mermarch-5000=ab12", Way::Cookie),
            ("GET /?key=stale\nCookie: mermarch-5000=ab12", Way::Cookie),
        ] {
            assert!(way(head) == want, "{head}");
        }
        for head in [
            "GET / HTTP/1.1",
            "",
            "GET /?key= HTTP/1.1",
            "GET /?key=ab1 HTTP/1.1",
            "GET /?key=ab123 HTTP/1.1",
            "GET /?key=AB12 HTTP/1.1",
            "GET /ab12 HTTP/1.1",
            "GET /?xkey=ab12 HTTP/1.1",
            "GET /\nCookie: mermarch-5001=ab12",
            "GET /\nCookie: mermarch-5000=",
            "GET /\nCookie: ab12",
            "GET /\nX: mermarch-5000=ab12",
            "GET /\nReferer: http://x/?key=ab12",
        ] {
            assert!(way(head) == Way::None && ask(head) == 403, "{head}");
        }
        let (a, b) = (Key::new(1).unwrap(), Key::new(1).unwrap());
        assert!(a.secret.len() == 64 && a.secret != b.secret);
    }

    #[test]
    fn odd_requests() {
        let host = "Host: localhost:5000";
        for (head, want) in [
            (format!("GET / HTTP/1.1\n{host}\nOrigin: http://localhost:5000"), 200),
            (format!("GET / HTTP/1.1\n{host}\nOrigin: https://evil.com"), 403),
            (format!("GET / HTTP/1.1\n{host}\nOrigin: null"), 403),
            (format!("GET / HTTP/1.1\n{host}\n{host}"), 400),
            ("GET / HTTP/1.1".into(), 400),
            (format!("GET http://evil.com/ HTTP/1.1\n{host}"), 400),
            (format!("POST / HTTP/1.1\n{host}"), 405),
            (format!("GET /\n{host}"), 400),
            (format!("GET / HTTP/1.1\nrubbish\n{host}"), 400),
        ] {
            assert_eq!(code(&head), want, "{head}");
        }
    }
}
