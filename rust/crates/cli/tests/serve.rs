//! Drives the preview server over plain sockets, politely and not.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Preview {
    child: Child,
    port: u16,
    /// The address it printed, after the port.
    path: String,
    dir: PathBuf,
}

impl Preview {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("mermarch-serve-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        files.iter().for_each(|(f, text)| std::fs::write(dir.join(f), text).unwrap());
        let mut child = Command::new(env!("CARGO_BIN_EXE_mermarch")).args(["serve", "m.mermarch"]).current_dir(&dir).stdout(Stdio::piped()).spawn().unwrap();
        let mut l = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut l).unwrap();
        let (port, path) = l.strip_prefix("http://127.0.0.1:").unwrap_or_else(|| panic!("{l}")).split_once(' ').unwrap().0.split_once('/').unwrap();
        Preview { child, port: port.parse().unwrap(), path: format!("/{path}"), dir }
    }
    fn key(&self) -> &str {
        self.path.strip_prefix("/?key=").unwrap()
    }
    fn cookie(&self) -> String {
        format!("Cookie: mermarch-{}={}", self.port, self.key())
    }
    fn put(&self, f: &str, text: &str) {
        std::fs::write(self.dir.join(f), text).unwrap();
    }
    fn raw(&self, b: &[u8]) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let _ = s.write_all(b);
        let mut out = vec![];
        let _ = s.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into()
    }
    fn get(&self, path: &str) -> String {
        let r = self.raw(format!("GET {path} HTTP/1.1\r\nHost: localhost:{}\r\n{}\r\n\r\n", self.port, self.cookie()).as_bytes());
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        r.split_once("\r\n\r\n").unwrap().1.into()
    }
    fn state(&self) -> Value {
        serde_json::from_str(&self.get("/state")).unwrap()
    }
    /// Waits for a drawing that has what's wanted.
    fn until(&self, what: &str, f: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let s = self.state();
            if f(&s) {
                return s;
            }
            assert!(Instant::now() < end, "{what}: {s}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn fine(s: &Value) -> bool {
    s["problems"].as_array().unwrap().iter().all(|d| d["severity"] != "error")
}

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><rect width=\"9\" height=\"9\" fill=\"#ff0000\"/></svg>";

#[test]
fn redraws_when_a_file_it_uses_changes() {
    let p = Preview::new(
        "save",
        &[
            ("m.mermarch", "include \"part.mermarch\"\na = app \"Shop\" { icon \"./p.svg\" }\na -> b\n"),
            ("part.mermarch", "b = database \"Orders\"\n"),
            ("brand.mermarch", "ink \"#112233\"\n"),
            ("p.svg", SVG),
        ],
    );
    let page = p.get("/");
    assert!(page.contains("Shop") && page.contains("connect-src 'self'") && page.contains("mm-bar"));
    let s = p.state();
    assert_eq!(s["places"]["files"][s["places"]["at"]["b"][0].as_u64().unwrap() as usize][0], "part.mermarch");
    assert_eq!(s["places"]["at"]["a"][1], 2);
    assert_eq!(p.get(&format!("/state?seen={}", s["version"])), "{}");
    let first = s["drawn"].as_u64().unwrap();
    // A comment moves the lines and leaves the drawing alone.
    p.put("part.mermarch", "// More\nb = database \"Orders\"\n");
    let s = p.until("comment", |s| s["places"]["at"]["b"][1] == 2);
    assert_eq!(s["drawn"], first);
    p.put("part.mermarch", "b = database \"Invoices\"\n");
    let after = |old: u64| move |s: &Value| s["drawn"].as_u64().unwrap() > old;
    let s = p.until("include", after(first));
    assert!(p.get("/").contains("Invoices"));
    p.put("p.svg", &SVG.replace("ff0000", "00ff00"));
    let s = p.until("picture", after(s["drawn"].as_u64().unwrap()));
    p.put("mermarch.json", "{ \"theme\": \"dark\" }");
    let s = p.until("configuration", after(s["drawn"].as_u64().unwrap()));
    p.put("mermarch.json", "{ \"theme\": \"brand.mermarch\" }");
    let s = p.until("theme file", after(s["drawn"].as_u64().unwrap()));
    p.put("brand.mermarch", "ink \"#332211\"\n");
    p.until("theme colour", after(s["drawn"].as_u64().unwrap()));
}

#[test]
fn problems_keep_the_last_drawing() {
    let p = Preview::new("bad", &[("m.mermarch", "a = app \"Shop\"\na -> b\nb = appp \"B\"\n")]);
    let s = p.state();
    assert_eq!((&s["drawn"], &s["problems"][0]["severity"], &s["problems"][0]["at"][2]), (&0.into(), &"error".into(), &3.into()));
    assert!(p.get("/").contains("mm-bar"));
    p.put("m.mermarch", "a = app \"Shop\"\n");
    p.until("mended", |s| s["drawn"] != 0 && fine(s));
    std::fs::remove_file(p.dir.join("m.mermarch")).unwrap();
    p.until("gone", |s| s["problems"][0]["text"].as_str().is_some_and(|t| t.contains("no file")));
    assert!(p.get("/").contains("Shop"));
    p.put("m.mermarch", "a = app \"Kiosk\"\n");
    p.until("back", fine);
    assert!(p.get("/").contains("Kiosk"));
}

#[test]
fn only_answers_this_machine() {
    let p = Preview::new("host", &[("m.mermarch", "a = app \"Secret\"\n")]);
    let ask = |head: &str| p.raw(format!("{head}\r\n{}\r\n\r\n", p.cookie()).as_bytes());
    for host in ["evil.example", "evil.example:80", "localhost"] {
        let r = ask(&format!("GET / HTTP/1.1\r\nHost: {host}"));
        assert!(r.starts_with("HTTP/1.1 403") && !r.contains("Secret"), "{r}");
    }
    let host = format!("Host: 127.0.0.1:{}", p.port);
    let r = ask(&format!("GET /state HTTP/1.1\r\n{host}\r\nOrigin: http://evil.example"));
    assert!(r.starts_with("HTTP/1.1 403"), "{r}");
    let r = ask(&format!("HEAD / HTTP/1.1\r\n{host}"));
    assert!(r.starts_with("HTTP/1.1 200") && !r.contains("Secret") && r.contains("X-Frame-Options: DENY"), "{r}");
    assert!(ask(&format!("POST / HTTP/1.1\r\n{host}\r\nContent-Length: 3")).starts_with("HTTP/1.1 405"));
    for path in ["/../m.mermarch", "/m.mermarch", "/%2e%2e/etc/passwd"] {
        assert!(ask(&format!("GET {path} HTTP/1.1\r\n{host}")).starts_with("HTTP/1.1 404"), "{path}");
    }
}

/// Any account on the machine can open the port.
#[test]
fn nothing_without_the_secret() {
    let p = Preview::new("key", &[("m.mermarch", "a = app \"Hidden\"\n")]);
    let q = Preview::new("key2", &[("m.mermarch", "a = app \"Other\"\n")]);
    assert!(p.key().len() == 64 && p.key() != q.key());
    let host = format!("Host: 127.0.0.1:{}", p.port);
    let ask = |head: String| p.raw(format!("{head}\r\n\r\n").as_bytes());
    let no = ask(format!("GET / HTTP/1.1\r\n{host}"));
    assert!(no.starts_with("HTTP/1.1 403") && no.ends_with("\r\n\r\nForbidden\n") && !no.contains("Set-Cookie"), "{no}");
    let (last, name) = (&p.key()[..63], format!("Cookie: mermarch-{}", p.port));
    for head in [
        format!("GET /state HTTP/1.1\r\n{host}"),
        format!("GET /state?seen=0 HTTP/1.1\r\n{host}"),
        format!("GET /nowhere HTTP/1.1\r\n{host}"),
        format!("POST / HTTP/1.1\r\n{host}"),
        "GET / HTTP/1.1\r\nHost: evil.example".into(),
        "rubbish".into(),
        format!("GET /?key={last} HTTP/1.1\r\n{host}"),
        format!("GET /?key={last}! HTTP/1.1\r\n{host}"),
        format!("GET /?key={} HTTP/1.1\r\n{host}", q.key()),
        format!("GET / HTTP/1.1\r\n{host}\r\n{}", q.cookie()),
        format!("GET / HTTP/1.1\r\n{host}\r\n{name}={}", q.key()),
    ] {
        assert_eq!(ask(head.clone()), no, "{head}");
    }
    let yes = ask(format!("GET {} HTTP/1.1\r\n{host}", p.path));
    let cookie = format!("Set-Cookie: mermarch-{}={}; Path=/; HttpOnly; SameSite=Strict\r\n", p.port, p.key());
    assert!(yes.starts_with("HTTP/1.1 303") && yes.contains("\r\nLocation: /\r\n") && yes.contains(&cookie) && !yes.contains("Hidden"), "{yes}");
    let evil = ask(format!("GET {} HTTP/1.1\r\nHost: evil.example", p.path));
    assert!(evil.starts_with("HTTP/1.1 403") && !evil.contains("Set-Cookie"), "{evil}");
    let page = p.get("/");
    assert!(page.contains("Hidden") && !page.contains(p.key()) && !p.get("/state").contains(p.key()));
    for r in [no, yes] {
        assert!(r.contains("Referrer-Policy: no-referrer") && r.contains("Cache-Control: no-store"));
    }
}

#[test]
fn rubbish_and_floods_do_no_harm() {
    let p = Preview::new("flood", &[("m.mermarch", "a = app \"A\"\n")]);
    assert!(p.raw(b"\xff\xfe\x00\r\n\r\n").starts_with("HTTP/1.1 403"));
    assert!(p.raw(b"\r\n\r\n").starts_with("HTTP/1.1 403"));
    let long = format!("GET / HTTP/1.1\r\nX: {}", "x".repeat(5 << 20));
    let r = p.raw(long.as_bytes());
    assert!(r.is_empty() || r.starts_with("HTTP/1.1 403"), "{r}");
    // Clients that say nothing, more of them than get a thread.
    let idle: Vec<TcpStream> = (0..100).filter_map(|_| TcpStream::connect(("127.0.0.1", p.port)).ok()).collect();
    assert_eq!(idle.len(), 100);
    let end = Instant::now() + Duration::from_secs(12);
    let host = format!("GET / HTTP/1.1\r\nHost: localhost:{}\r\n{}\r\n\r\n", p.port, p.cookie());
    while !p.raw(host.as_bytes()).starts_with("HTTP/1.1 200") {
        assert!(Instant::now() < end, "idle clients should be dropped");
        std::thread::sleep(Duration::from_millis(200));
    }
}
