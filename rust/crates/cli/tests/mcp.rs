//! Drives the MCP server as an agent's client does.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

struct Agent {
    child: Child,
    from: BufReader<ChildStdout>,
    dir: PathBuf,
}

impl Agent {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mermarch-mcp-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("in/icons")).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_mermarch")).arg("mcp").current_dir(dir.join("in")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let from = BufReader::new(child.stdout.take().unwrap());
        Agent { child, from, dir }
    }
    fn put(&self, f: &str, text: &str) {
        std::fs::write(self.dir.join(f), text).unwrap();
    }
    fn raw(&mut self, b: &[u8]) -> Value {
        let to = self.child.stdin.as_mut().unwrap();
        to.write_all(b).unwrap();
        to.write_all(b"\n").unwrap();
        let mut l = String::new();
        self.from.read_line(&mut l).unwrap();
        serde_json::from_str(&l).unwrap()
    }
    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.raw(json!({ "jsonrpc": "2.0", "id": "x", "method": method, "params": params }).to_string().as_bytes())
    }
    /// The words of a tool's answer, and whether it's an error.
    fn call(&mut self, tool: &str, args: Value) -> (String, bool) {
        let r = self.ask("tools/call", json!({ "name": tool, "arguments": args }));
        (r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).into(), r["result"]["isError"].as_bool().unwrap())
    }
    fn json(&mut self, tool: &str, args: Value) -> Value {
        let (text, wrong) = self.call(tool, args);
        assert!(!wrong, "{text}");
        serde_json::from_str(&text).unwrap()
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const SRC: &str = "term money \"Money\" { means \"Cash\" }\na = group \"A\" {\n  x = app \"X\" { owner \"Ops\"; tag \"core\" }\n  y = database \"Y\"\n  x -[writes]-> y\n}\nz = dataset \"Z\"\na.y -[data]-> z \"Nightly\"\nq = app \"Q\"\nfor f in [\"one\", \"two\"] { l[f] = dataset \"L {f}\" }\n";

#[test]
fn tools_answer() {
    let mut s = Agent::new("tools");
    s.put("in/m.mermarch", SRC);
    let r = s.ask("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } }));
    assert_eq!((r["id"].as_str(), r["result"]["protocolVersion"].as_str()), (Some("x"), Some("2025-06-18")));
    let r = s.ask("tools/list", json!({}));
    let names: Vec<_> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["guide", "check", "query", "trace", "impact", "why", "diff", "explain", "render", "table"]);
    let f = |more: Value| {
        let mut v = json!({ "file": "m.mermarch" });
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v
    };
    assert!(s.call("guide", json!({})).0.starts_with("# Mermarch in one page"));
    assert_eq!(s.json("check", f(json!({})))["ok"], true);
    let q = s.json("query", f(json!({ "owner": "ops", "tag": "core" })));
    assert_eq!((&q["count"], &q["elements"][0]["id"], &q["elements"][0]["at"]), (&json!(1), &json!("a.x"), &json!("m.mermarch:3")));
    assert_eq!(s.json("query", f(json!({ "kind": "dataset" })))["count"], 3);
    let t = s.json("trace", f(json!({ "id": "z", "direction": "up" })));
    let ids: Vec<_> = t["found"].as_array().unwrap().iter().map(|x| (x["id"].as_str().unwrap(), x["steps"].as_u64().unwrap())).collect();
    assert_eq!(ids, [("a.y", 1), ("a.x", 2)]);
    assert!(s.json("trace", f(json!({ "id": "z", "direction": "down" })))["found"].as_array().unwrap().is_empty());
    s.put("in/c.mermarch", "a = dataset { x: int }\nb = dataset { y: int { from a.x } }\n");
    let t = s.json("trace", json!({ "file": "c.mermarch", "id": "b.y", "direction": "up" }));
    assert_eq!((&t["found"][0]["id"], &t["found"][0]["columns"][0]), (&json!("a"), &json!("x")));
    let i = s.json("impact", json!({ "file": "c.mermarch", "id": "a.x" }));
    assert_eq!((&i["found"][0]["id"], &i["found"][0]["columns"][0]), (&json!("b"), &json!("y")));
    assert!(s.json("why", f(json!({ "id": "a.y" })))["found"].as_array().unwrap().is_empty());
    s.put("in/d.mermarch", "a = dataset { z: int }\nb = dataset { y: int { from a.x } }\nenvironment e { without b }\n");
    let d = s.json("diff", json!({ "file": "d.mermarch", "old": "c.mermarch", "env": "e" }));
    assert!(d["changes"].as_array().unwrap().iter().any(|c| c["id"] == "b" && c["how"] == "removed" && c["at"]["file"] == "c.mermarch"), "{d}");
    let d = s.json("diff", json!({ "file": "d.mermarch", "old": "c.mermarch" }));
    assert_eq!((&d["breaks"][0]["id"], &d["problems"][0]["code"], &d["problems"][0]["at"]["file"]), (&json!("b.y"), &json!("E701"), &json!("d.mermarch")));
    assert!(s.call("diff", json!({ "file": "../out.mermarch", "old": "c.mermarch" })).1 && s.call("diff", json!({ "file": "c.mermarch" })).0.contains("needs `old`"));
    let e = s.json("explain", f(json!({ "id": "a.y" })));
    assert_eq!((&e["origin"]["at"], &e["inside"][0]["id"], e["connections"].as_array().unwrap().len()), (&json!("m.mermarch:4"), &json!("a"), 2));
    assert!(s.call("render", f(json!({}))).0.contains("flowchart LR"));
    assert!(s.call("render", f(json!({ "format": "svg", "theme": "dark" }))).0.starts_with("<svg"));
    assert!(s.call("table", f(json!({ "name": "glossary" }))).0.contains("| Money |"));
    for (tool, args, why) in [
        ("explain", json!({ "id": "a.yy" }), "did you mean `a.y`?"),
        ("explain", json!({ "id": "l" }), "could be `l[one]`, `l[two]`"),
        ("trace", json!({ "id": "z" }), "up or down"),
        ("render", json!({ "format": "png" }), "svg or mermaid"),
        ("render", json!({ "view": "nope" }), "no view called"),
        ("table", json!({ "name": "x" }), "`x`"),
    ] {
        let (text, wrong) = s.call(tool, f(args));
        assert!(wrong && text.contains(why), "{text}");
    }
    let files: Vec<_> = std::fs::read_dir(s.dir.join("in")).unwrap().flatten().map(|f| f.file_name()).collect();
    assert_eq!(files.len(), 4, "nothing was written: {files:?}");
}

#[test]
fn nothing_outside_the_folder_is_read() {
    let mut s = Agent::new("outside");
    s.put("secret.mermarch", "a = app \"Secret\"\n");
    s.put("theme.mermarch", "ink \"#000000\"\n");
    s.put("in/keys.env", "KEY=1\n");
    s.put("in/m.mermarch", "a = app \"A\"\ninclude \"../secret.mermarch\"\n");
    s.put("in/ok.mermarch", "a = app \"A\"\n");
    // A configuration above the folder isn't used, broken or not.
    s.put("mermarch.json", "{ broken");
    #[cfg(unix)]
    std::os::unix::fs::symlink("../secret.mermarch", s.dir.join("in/link.mermarch")).unwrap();
    let full = s.dir.join("secret.mermarch").display().to_string();
    for f in ["../secret.mermarch", "link.mermarch", "keys.env", "icons", &full, "", "../../etc/passwd", "\0"] {
        let (text, wrong) = s.call("query", json!({ "file": f }));
        assert!(wrong && !text.contains("Secret"), "{f}: {text}");
    }
    let r = s.json("check", json!({ "file": "m.mermarch" }));
    assert_eq!((&r["ok"], &r["problems"][0]["code"]), (&json!(false), &json!("E211")));
    assert!(!s.call("query", json!({ "file": "ok.mermarch" })).1);
    let (text, wrong) = s.call("render", json!({ "file": "ok.mermarch", "theme": "../theme.mermarch" }));
    assert!(wrong && text.contains("outside the folder"), "{text}");
    s.put("in/mermarch.json", "{ \"icons\": { \"acme\": \"..\" } }");
    let (text, wrong) = s.call("render", json!({ "file": "ok.mermarch" }));
    assert!(wrong && text.contains("outside the folder"), "{text}");
    assert!(Path::new(&full).exists());
}

#[test]
fn bad_messages_do_no_harm() {
    let mut s = Agent::new("bad");
    let code = |v: Value| v["error"]["code"].as_i64().unwrap();
    assert_eq!(code(s.raw(b"{nope")), -32700);
    assert_eq!(code(s.raw(b"[]")), -32600);
    assert_eq!(code(s.raw(b"\xff\xfe")), -32700);
    assert_eq!(code(s.raw("[".repeat(100_000).as_bytes())), -32700);
    let huge = vec![b'x'; 33 << 20];
    assert_eq!(code(s.raw(&huge)), -32700);
    assert_eq!(code(s.ask("files/write", json!({}))), -32601);
    assert_eq!(code(s.ask("tools/call", json!({ "name": "write" }))), -32602);
    assert_eq!(code(s.ask("tools/call", json!([]))), -32602);
    assert!(s.call("check", json!([1])).1);
    assert!(s.call("check", json!({ "file": 7 })).1);
    // A notification gets no answer, so the next line is for the ping.
    let to = s.child.stdin.as_mut().unwrap();
    to.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n").unwrap();
    assert_eq!(s.ask("ping", json!({}))["result"], json!({}));
}
