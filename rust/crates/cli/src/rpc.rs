//! Messages for the language server and the MCP server. Both use JSON-RPC, one
//! with a length before each message and one with a message on each line.

use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};

/// Larger than any request either server gets.
const MOST: usize = 32 << 20;
const MOST_HEADER: usize = 8 << 10;

pub const PARSE: i64 = -32700;
pub const INVALID: i64 = -32600;
pub const UNKNOWN: i64 = -32601;
pub const PARAMS: i64 = -32602;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Length,
    Line,
}

/// A message, or what was wrong with one that had to be skipped.
pub type Got = Result<Value, &'static str>;

/// A line without its end. Anything over `most` bytes is read and dropped, so
/// a huge message can't fill the memory.
fn line(from: &mut impl BufRead, most: usize) -> std::io::Result<Option<Result<Vec<u8>, ()>>> {
    let (mut out, mut long, mut any) = (Vec::new(), false, false);
    loop {
        let part = from.fill_buf()?;
        if part.is_empty() {
            return Ok(any.then_some(if long { Err(()) } else { Ok(out) }));
        }
        any = true;
        let end = part.iter().position(|b| *b == b'\n');
        let take = end.unwrap_or(part.len());
        long |= out.len() + take > most;
        if long {
            out = Vec::new();
        } else {
            out.extend_from_slice(&part[..take]);
        }
        let used = end.map_or(part.len(), |e| e + 1);
        from.consume(used);
        if end.is_some() {
            return Ok(Some(if long { Err(()) } else { Ok(out) }));
        }
    }
}

/// The next message, or nothing at the end of the input.
pub fn read(from: &mut impl BufRead, frame: Frame) -> std::io::Result<Option<Got>> {
    let parse = |b: &[u8]| serde_json::from_slice(b).map_err(|_| "this isn't JSON");
    if frame == Frame::Line {
        loop {
            return Ok(Some(match line(from, MOST)? {
                None => return Ok(None),
                Some(Ok(b)) if b.trim_ascii().is_empty() => continue,
                Some(Ok(b)) => parse(&b),
                Some(Err(())) => Err("this message is too long"),
            }));
        }
    }
    let mut size: Option<usize> = None;
    loop {
        let Some(l) = line(from, MOST_HEADER)? else { return Ok(None) };
        let l = l.unwrap_or_default();
        let l = String::from_utf8_lossy(&l);
        let l = l.trim();
        if let Some((name, v)) = l.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            size = Some(v.trim().parse().unwrap_or(usize::MAX));
        } else if let (true, Some(n)) = (l.is_empty(), size) {
            if n == usize::MAX {
                return Ok(Some(Err("the length of this message can't be read")));
            }
            if n > MOST {
                std::io::copy(&mut from.take(n as u64), &mut std::io::sink())?;
                return Ok(Some(Err("this message is too long")));
            }
            let mut b = Vec::new();
            from.take(n as u64).read_to_end(&mut b)?;
            return Ok(if b.len() < n { None } else { Some(parse(&b)) });
        }
        // Anything else isn't a message, so this looks for the next one.
    }
}

pub fn write(to: &mut impl Write, frame: Frame, v: &Value) -> std::io::Result<()> {
    let s = v.to_string();
    match frame {
        Frame::Length => write!(to, "Content-Length: {}\r\n\r\n{s}", s.len())?,
        Frame::Line => writeln!(to, "{s}")?,
    }
    to.flush()
}

pub type Answer = Result<Value, (i64, String)>;

/// Something that answers requests. A notification gets no answer.
pub trait Server {
    fn request(&mut self, method: &str, params: &Value) -> Answer;
    /// Returns messages of its own to send.
    fn notice(&mut self, method: &str, params: &Value) -> Vec<Value>;
    /// True once it should stop.
    fn over(&self) -> bool;
}

/// Runs until the input ends or the client says to stop.
pub fn serve(s: &mut dyn Server, frame: Frame) -> Result<bool, String> {
    let (mut from, mut to) = (std::io::stdin().lock(), std::io::stdout().lock());
    loop {
        let got = match read(&mut from, frame) {
            Ok(Some(g)) => g,
            // Whoever was talking has gone.
            Ok(None) | Err(_) => return Ok(true),
        };
        for v in answer(s, got) {
            if write(&mut to, frame, &v).is_err() {
                return Ok(true);
            }
        }
        if s.over() {
            return Ok(true);
        }
    }
}

pub fn answer(s: &mut dyn Server, got: Got) -> Vec<Value> {
    let fault = |id: Value, code: i64, message: &str| json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } });
    let v = match got {
        Ok(v) => v,
        Err(why) => return vec![fault(Value::Null, PARSE, why)],
    };
    let id = v.get("id").cloned();
    let Some(method) = v.get("method").and_then(Value::as_str) else {
        // An answer to something the server asked needs nothing.
        if v.get("result").is_some() || v.get("error").is_some() {
            return vec![];
        }
        return vec![fault(id.unwrap_or(Value::Null), INVALID, "this message has no method")];
    };
    let params = v.get("params").unwrap_or(&Value::Null);
    match id {
        None => s.notice(method, params),
        Some(id) => vec![match s.request(method, params) {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err((code, message)) => fault(id, code, &message),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_with_lengths() {
        let src =
            "Content-Length: 2\r\n\r\n{}rubbish\r\n\r\ncontent-length: 3\r\nX: y\r\n\r\n{x}Content-Length: nine\r\n\r\nContent-Length: 1\r\n\r\n7Content-Length: 50\r\n\r\n{}";
        let mut from = src.as_bytes();
        let mut next = || read(&mut from, Frame::Length).unwrap();
        assert_eq!(next(), Some(Ok(json!({}))));
        assert_eq!(next(), Some(Err("this isn't JSON")));
        assert_eq!(next(), Some(Err("the length of this message can't be read")));
        assert_eq!(next(), Some(Ok(json!(7))));
        assert_eq!(next(), None, "a message cut short");
    }

    #[test]
    fn huge_messages_are_skipped() {
        let long = "x".repeat(MOST + 1);
        let src = format!("Content-Length: {}\r\n\r\n{long}Content-Length: 1\r\n\r\n1", long.len());
        let mut from = src.as_bytes();
        assert!(read(&mut from, Frame::Length).unwrap().unwrap().is_err());
        assert_eq!(read(&mut from, Frame::Length).unwrap(), Some(Ok(json!(1))));
        let src = format!("{long}\n\n2\n");
        let mut from = src.as_bytes();
        assert!(read(&mut from, Frame::Line).unwrap().unwrap().is_err());
        assert_eq!(read(&mut from, Frame::Line).unwrap(), Some(Ok(json!(2))));
    }
}
