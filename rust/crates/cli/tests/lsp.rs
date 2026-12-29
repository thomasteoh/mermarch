//! Drives the language server as an editor does.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Editor {
    child: Child,
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
    dir: PathBuf,
    next: u64,
    /// The latest problems for each document.
    problems: std::collections::BTreeMap<String, Vec<Value>>,
}

impl Editor {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("mermarch-lsp-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        for (f, text) in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_mermarch")).arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (to, from) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
        let mut e = Editor { child, to, from, dir, next: 0, problems: Default::default() };
        assert_eq!(e.ask("textDocument/hover", json!({}))["error"]["code"], -32002);
        let root = e.uri("");
        let r = e.ask("initialize", json!({ "rootUri": root, "capabilities": {} }));
        assert_eq!(r["result"]["capabilities"]["renameProvider"]["prepareProvider"], true);
        e.tell("initialized", json!({}));
        e
    }
    fn uri(&self, f: &str) -> String {
        let dir = self.dir.to_string_lossy().replace('\\', "/").replace("//?/", "/").replace(':', "%3A");
        format!("file://{dir}/{f}")
    }
    fn raw(&mut self, b: &[u8]) {
        let to = self.to.as_mut().unwrap();
        to.write_all(b).unwrap();
        to.flush().unwrap();
    }
    fn send(&mut self, v: Value) {
        let s = v.to_string();
        self.raw(format!("Content-Length: {}\r\n\r\n{s}", s.len()).as_bytes());
    }
    fn read(&mut self) -> Value {
        let mut size = 0;
        loop {
            let mut l = String::new();
            assert!(self.from.read_line(&mut l).unwrap() > 0, "the server stopped");
            if l == "\r\n" {
                break;
            }
            size = l.trim().strip_prefix("Content-Length: ").unwrap().parse().unwrap();
        }
        let mut b = vec![0; size];
        self.from.read_exact(&mut b).unwrap();
        serde_json::from_slice(&b).unwrap()
    }
    fn answer(&mut self) -> Value {
        loop {
            let v = self.read();
            if v["method"] == "textDocument/publishDiagnostics" {
                self.problems.insert(v["params"]["uri"].as_str().unwrap().into(), v["params"]["diagnostics"].as_array().unwrap().clone());
            } else {
                return v;
            }
        }
    }
    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let v = self.answer();
        assert_eq!(v["id"], id);
        v
    }
    fn tell(&mut self, method: &str, params: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }
    fn open(&mut self, f: &str, text: &str) {
        let uri = self.uri(f);
        self.tell("textDocument/didOpen", json!({ "textDocument": { "uri": uri, "languageId": "mermarch", "version": 1, "text": text } }));
    }
    /// The problems with a file, once the server has caught up.
    fn faults(&mut self, f: &str) -> Vec<Value> {
        self.ask("nothing/here", json!({}));
        self.problems.get(&self.uri(f)).cloned().unwrap_or_default()
    }
    /// Asks about the `|` in a text, which is taken out.
    fn at(&mut self, method: &str, f: &str, text: &str, more: Value) -> Value {
        let i = text.find('|').unwrap();
        self.open(f, &text.replacen('|', "", 1));
        let line = text[..i].matches('\n').count();
        let units: usize = text[..i].rsplit('\n').next().unwrap().chars().map(char::len_utf16).sum();
        let mut p = json!({ "textDocument": { "uri": self.uri(f) }, "position": { "line": line, "character": units } });
        p.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
        self.ask(method, p)
    }
    fn labels(&mut self, text: &str) -> Vec<String> {
        let r = self.at("textDocument/completion", "c.mermarch", text, json!({}));
        r["result"].as_array().unwrap_or_else(|| panic!("{r}")).iter().map(|i| i["label"].as_str().unwrap().into()).collect()
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        drop(self.to.take());
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The server reads what a file includes before anyone has looked at it.
#[cfg(unix)]
#[test]
fn an_include_reaches_only_the_folder() {
    let mut e = Editor::new("reach", &[("secret.mermarch", "topsecret = app \"Payroll\"\n"), ("in/part.mermarch", "shared = app\n")]);
    std::os::unix::fs::symlink("../secret.mermarch", e.dir.join("in/link.mermarch")).unwrap();
    for (path, want) in [("part.mermarch", true), ("/dev/zero", false), ("../secret.mermarch", false), ("link.mermarch", false)] {
        let r = e.at("textDocument/completion", "in/a.mermarch", &format!("include \"{path}\"\na = app\na -> |"), json!({}));
        let r = r["result"].to_string();
        assert!(!r.contains("topsecret") && r.contains("shared") == want, "{path}: {r}");
    }
}

/// Makes the changes an editor would.
fn apply(text: &str, edits: &Value) -> String {
    let mut lines: Vec<Vec<u16>> = text.split('\n').map(|l| l.encode_utf16().collect()).collect();
    let mut list = edits.as_array().unwrap().clone();
    list.sort_by_key(|e| (e["range"]["start"]["line"].as_u64(), e["range"]["start"]["character"].as_u64()));
    for e in list.iter().rev() {
        let (a, b) = (&e["range"]["start"], &e["range"]["end"]);
        let n = |v: &Value| v.as_u64().unwrap() as usize;
        assert_eq!(a["line"], b["line"]);
        lines[n(&a["line"])].splice(n(&a["character"])..n(&b["character"]), e["newText"].as_str().unwrap().encode_utf16());
    }
    lines.iter().map(|l| String::from_utf16(l).unwrap()).collect::<Vec<_>>().join("\n")
}

const SRC: &str = "\
title \"Shop\"
ref policy \"Policy 4\"
term revenue \"Revenue\" { means \"Money in\" }
shop = group \"Shop 🛒\" {
  api = service \"API\" { owner \"Web team\"; ref policy }
  db = database \"Orders [^policy]\"
  api -[writes]-> db
}
\"back office\" = app \"Back office\"
shop.api -> \"back office\" \"🛒 orders\"
only shop, \"back office\"
";

#[test]
fn problems_follow_the_text() {
    let mut e = Editor::new("problems", &[("part.mermarch", "x = app \"X\"\nx -> nowhere.y\n"), ("part2.mermarch", "outer.y -> outer\n")]);
    e.open("a.mermarch", "a = app \"🛒 A\" { tone goldd }\n");
    let f = e.faults("a.mermarch");
    assert_eq!((f.len(), f[0]["code"].as_str(), f[0]["severity"].as_u64()), (1, Some("E205"), Some(1)), "{f:?}");
    assert!(f[0]["message"].as_str().unwrap().contains("did you mean `gold`?"));
    assert_eq!(f[0]["range"]["start"], json!({ "line": 0, "character": 17 }), "UTF-16 units, and the cart is two");
    let uri = e.uri("a.mermarch");
    e.tell("textDocument/didChange", json!({ "textDocument": { "uri": uri, "version": 2 }, "contentChanges": [{ "text": "a = app \"A\"\ninclude \"part.mermarch\"\n" }] }));
    assert!(e.faults("a.mermarch").is_empty());
    assert_eq!(e.faults("part.mermarch").len(), 1, "a fault in an included file is reported there");
    e.tell("textDocument/didClose", json!({ "textDocument": { "uri": uri } }));
    assert!(e.faults("part.mermarch").is_empty());
    // A file that only makes sense inside another isn't judged alone.
    e.open("part2.mermarch", "outer.y -> outer\n");
    assert_eq!(e.faults("part2.mermarch").len(), 1);
    e.open("b.mermarch", "outer = group \"O\" { y = app \"Y\" }\nz = app \"Z\"\ninclude \"part2.mermarch\"\n");
    assert!(e.faults("part2.mermarch").iter().all(|f| f["code"] != "E217"));
    // A theme isn't a drawing.
    e.open("t.mermarch", "ink \"#202828\"\nradius 3\nstyle dataset { shape cylinder }\n");
    assert!(e.faults("t.mermarch").is_empty(), "{:?}", e.problems);
}

#[test]
fn completion() {
    let mut e = Editor::new("complete", &[]);
    let has = |l: &[String], yes: &[&str], no: &[&str]| {
        assert!(yes.iter().all(|y| l.iter().any(|x| x == y)) && !no.iter().any(|n| l.iter().any(|x| x == n)), "{l:?}");
    };
    has(&e.labels("a = |"), &["app", "azure.key_vault"], &["a", "title"]);
    let r = e.at("textDocument/completion", "c.mermarch", "a = azure.ke|", json!({}));
    assert_eq!(r["result"][0]["textEdit"]["range"]["start"]["character"], 4);
    has(&e.labels("a = app\nb = app\na -[|"), &["writes", "reads"], &["", "a"]);
    has(&e.labels("a = group { x = app\n y = app\n x -> | }\nb = app"), &["x", "y", "a", "b"], &["tone"]);
    has(&e.labels("a = group { x = app }\nb = app\nb -> a.|"), &["x"], &["a", "b"]);
    has(&e.labels("a = app { | }"), &["tone", "owner", "a"], &["title", "head"]);
    has(&e.labels("|"), &["title", "direction"], &["tone"]);
    has(&e.labels("a = app { tone |"), &["gold", "bronze"], &["tone"]);
    has(&e.labels("a -> b { |"), &["head", "weight"], &["title", "owner"]);
    has(&e.labels("ref policy \"P\"\nstyle quiet { look plain }\na = app { ref |"), &["policy"], &["quiet"]);
    has(&e.labels("style quiet { look plain }\na = app { style |"), &["quiet"], &["policy"]);
    has(&e.labels("entity customer \"C\"\nd = dataset { id: string key -> |"), &["customer"], &["d"]);
    has(&e.labels("entity customer \"C\"\nentity buyer : |"), &["customer"], &["app"]);
    has(&e.labels("entity customer \"C\"\na = app\ncustomer -> |"), &["customer", "a"], &["tone"]);
    has(&e.labels("entity customer \"C\"\ncustomer -[places \"one to many\"]-> |"), &["customer"], &["tone"]);
    has(&e.labels("rule r { for e in every |"), &["entity", "column", "app"], &[]);
    has(&e.labels("only a|\nalpha = app"), &["alpha"], &["title"]);
    has(&e.labels("kind acme.lake : storage { replication: text }\nc = acme.lake { |"), &["replication", "tone"], &[]);
    has(&e.labels("c = |\nkind acme.lake : storage { }"), &["acme.lake"], &[]);
    for quiet in ["a = app \"x|", "# a|", "a = app \"|\""] {
        assert!(e.labels(quiet).is_empty(), "{quiet}");
    }
    let r = e.at("textDocument/completion", "c.mermarch", "\"back office\" = app\nx -> ba|", json!({}));
    assert_eq!(r["result"][0]["textEdit"]["newText"], "\"back office\"");
}

#[test]
fn hovers_and_definitions() {
    let mut e = Editor::new("hover", &[("inc.mermarch", "deep = app \"Deep\"\n")]);
    let say = |v: Value| v["result"]["contents"]["value"].as_str().unwrap_or("").to_string();
    let with = |a: &str, b: &str| SRC.replacen(a, b, 1);
    let h = say(e.at("textDocument/hover", "a.mermarch", &with("shop.api", "shop.a|pi"), json!({})));
    assert!(h.contains("**API**, service") && h.contains("Owner: Web team") && h.contains("0 connections in, 2 out"), "{h}");
    assert!(say(e.at("textDocument/hover", "a.mermarch", &with("writes", "wri|tes"), json!({}))).contains("Line style: data"));
    assert!(say(e.at("textDocument/hover", "a.mermarch", &with("database", "data|base"), json!({}))).contains("data layer"));
    assert!(say(e.at("textDocument/hover", "a.mermarch", &with("owner", "ow|ner"), json!({}))).contains("Who answers"));
    assert_eq!(e.at("textDocument/hover", "a.mermarch", &with("Shop\"", "Sh|op\""), json!({}))["result"], Value::Null);
    let r = e.at("textDocument/definition", "a.mermarch", &with("-> \"back", "-> \"ba|ck"), json!({}));
    assert_eq!(r["result"][0]["range"], json!({ "start": { "line": 8, "character": 0 }, "end": { "line": 8, "character": 13 } }));
    let r = e.at("textDocument/definition", "a.mermarch", &with("[^policy]", "[^pol|icy]"), json!({}));
    assert_eq!(r["result"][0]["range"]["start"], json!({ "line": 1, "character": 4 }));
    let r = e.at("textDocument/definition", "b.mermarch", "include \"inc.mermarch\"\nx = app\nx -> de|ep\n", json!({}));
    assert_eq!(r["result"][0]["uri"], e.uri("inc.mermarch"));
    let r = e.at("textDocument/definition", "b.mermarch", "include \"inc|.mermarch\"\n", json!({}));
    assert_eq!(r["result"][0]["uri"], e.uri("inc.mermarch"));
}

#[test]
fn renames_change_every_use_and_nothing_else() {
    let main = "include \"parts/a.mermarch\"\nx = app \"db\"\nx -> shop.db\n";
    let mut e = Editor::new("rename", &[("main.mermarch", main), ("parts/a.mermarch", SRC)]);
    let go = |e: &mut Editor, a: &str, b: &str, new: &str| e.at("textDocument/rename", "parts/a.mermarch", &SRC.replacen(a, b, 1), json!({ "newName": new }));
    let r = go(&mut e, "  db =", "  d|b =", "orders");
    let (a, m) = (e.uri("parts/a.mermarch"), e.uri("main.mermarch"));
    let done = apply(SRC, &r["result"]["changes"][&a]);
    assert_eq!(done, SRC.replace("  db =", "  orders =").replace("-> db\n", "-> orders\n"), "{r}");
    assert_eq!(apply(main, &r["result"]["changes"][&m]), "include \"parts/a.mermarch\"\nx = app \"db\"\nx -> shop.orders\n");
    let r = go(&mut e, "only shop", "only sh|op", "the shop");
    let done = apply(SRC, &r["result"]["changes"][&a]);
    assert!(done.contains("\"the shop\" = group \"Shop 🛒\"") && done.contains("\n\"the shop\".api -> ") && done.contains("only \"the shop\","), "{done}");
    let r = go(&mut e, "\"back office\" \"", "\"back| office\" \"", "office");
    assert_eq!(apply(SRC, &r["result"]["changes"][&a]), SRC.replace("\"back office\"", "office"));
    let r = go(&mut e, "ref policy \"", "ref pol|icy \"", "rule4");
    assert_eq!(apply(SRC, &r["result"]["changes"][&a]), SRC.replace("ref policy", "ref rule4").replace("[^policy]", "[^rule4]"));
    for (a, b, new, why) in [
        ("  db =", "  d|b =", "api", "already something"),
        ("  db =", "  d|b =", "", "needs some text"),
        ("  db =", "  d|b =", "a[b]", "without brackets"),
        ("service", "serv|ice", "x", "own kinds"),
        ("\"Money", "\"Mon|ey", "x", "no name there"),
    ] {
        let r = go(&mut e, a, b, new);
        assert!(r["error"]["message"].as_str().unwrap_or("").contains(why), "{r}");
    }
    let r = e.at("textDocument/prepareRename", "parts/a.mermarch", &SRC.replacen("🛒 orders", "🛒 or|ders", 1), json!({}));
    assert!(r["error"].is_object());
}

#[test]
fn entities_are_renamed_wherever_they_are() {
    const SRC: &str = "entity customer \"Customer\" { key customer_id }\nentity buyer : customer\nentity order \"Order\"\ncustomer -[places \"one to many\"]-> order\norder -[\"is billed to\"]-> customer { means \"x\" }\nd = dataset { customer_id: string -> customer }\nrule r { for e in every entity\nneeds e.owner }\nwaive r on customer { because \"x\" }\n";
    let mut e = Editor::new("entities", &[("a.mermarch", SRC)]);
    let r = e.at("textDocument/rename", "a.mermarch", &SRC.replacen("-> customer {", "-> cust|omer {", 1), json!({ "newName": "client" }));
    let uri = e.uri("a.mermarch");
    let want = SRC.replace("customer", "client").replace("client_id", "customer_id");
    assert_eq!(apply(SRC, &r["result"]["changes"][&uri]), want, "{r}");
    let r = e.at("textDocument/definition", "a.mermarch", &SRC.replacen("buyer : customer", "buyer : cust|omer", 1), json!({}));
    assert_eq!(r["result"][0]["range"]["start"], json!({ "line": 0, "character": 7 }));
}

const DESIGN: &str = "\
kind acme.lake : azure.storage_account { replication: one_of(LRS, GRS) { default LRS }; public: yes_no }
kind acme.big : acme.lake { shards: number }
kind choice : decision { cost: text }
class pii \"Personal data\" { }
module medallion { given lake: element; given days: number { default 30 }
  raw = dataset \"Raw\"
  raw -> lake
}
core = acme.big \"Core\" { replication GRS }
house = medallion \"House\" { lake core }
erp = source \"ERP\" { invoices = dataset \"Invoices\" { id: string key; email: string { class pii } } }
silver = dataset \"Silver\" { hash: string { from erp.invoices.email; masks pii } }
silver -> core
environment prod \"Production\" { extend core { replication LRS } }
trace daily \"Daily\" { erp -> silver \"Pulled\" -> core }
rule hidden \"Hidden\" { for c in every column where c has pii
  needs c.dataset governed_by policy }
waive hidden on erp.invoices.email { because \"Known\" }
control iso \"ISO\" { evidence hidden, core }
nfr = requirement \"Fast\"
pattern geo \"Geo\" { for r in every requirement; make { geo_copy[r] = app } }
adr = choice \"Use geo\" { addresses nfr; choose geo }
view net \"Network\" { only erp; use prod; follow daily }
use prod
";

#[test]
fn the_whole_grammar() {
    let mut e = Editor::new("grammar", &[]);
    let add = |e: &mut Editor, line: &str, yes: &[&str], no: &[&str]| {
        let l = e.labels(&format!("{DESIGN}{line}"));
        assert!(yes.iter().all(|y| l.iter().any(|x| x == y)) && !no.iter().any(|n| l.iter().any(|x| x == n)), "{line}: {l:?}");
    };
    for (line, yes, no) in [
        ("x = |", &["acme.big", "medallion", "app", "choice"][..], &["core", "pii"][..]),
        ("kind n : |", &["acme.lake", "storage"], &["core"]),
        ("x = acme.big { |", &["shards", "replication", "public", "tone"], &["title", "addresses"]),
        ("x = acme.big { replication |", &["LRS", "GRS"], &["tone"]),
        ("x = acme.big { public |", &["yes", "no"], &["LRS"]),
        ("x = medallion { |", &["lake", "days"], &["replication"]),
        ("x = medallion { lake |", &["core", "silver"], &["pii"]),
        ("x = choice { |", &["cost", "addresses", "choose", "because"], &["replication"]),
        ("x = app { |", &["tone"], &["addresses"]),
        ("x = choice { choose |", &["geo"], &["core"]),
        ("x = choice { addresses |", &["nfr"], &["geo"]),
        ("x = dataset { a: string { |", &["from", "masks", "class"], &["title", "tone"]),
        ("x = dataset { a: string { masks |", &["pii"], &["core"]),
        ("x = dataset { a: string { from erp.invoices.|", &["email", "id"], &["erp"]),
        ("x = dataset { a: string; grain |", &["a"], &["email"]),
        ("rule z { for c in every |", &["dataset", "acme.lake"], &["core"]),
        ("rule z { for c in every column where c has |", &["pii"], &["core"]),
        ("waive |", &["hidden"], &["core"]),
        ("waive hidden on erp.invoices.|", &["email"], &["core"]),
        ("control z { evidence |", &["hidden", "core"], &["pii"]),
        ("view z { |", &["only", "use", "as"], &["tone"]),
        ("view z { use |", &["prod"], &["daily"]),
        ("view z { follow |", &["daily"], &["prod"]),
        ("trace z { erp -> |", &["silver", "core"], &["prod"]),
        ("|", &["view", "trace", "rule", "module", "kind", "core"], &["tone"]),
    ] {
        add(&mut e, line, yes, no);
    }

    let say = |v: Value| v["result"]["contents"]["value"].as_str().unwrap_or("").to_string();
    for (at, to, want) in [
        ("core = acme.big", "core = acme.b|ig", &["**acme.big**", "`acme.lake`", "`shards`", "`replication`: one_of(LRS, GRS)"][..]),
        ("medallion \"House", "medal|lion \"House", &["module", "`days`"]),
        ("{ replication GRS", "{ replic|ation GRS", &["property of `acme.big`", "one_of(LRS, GRS)"]),
        ("; use prod", "; use pr|od", &["**prod**", "Production"]),
        ("invoices.email;", "invoices.em|ail;", &["email", "string"]),
        ("; choose geo", "; cho|ose geo", &["**choose**"]),
    ] {
        let h = say(e.at("textDocument/hover", "a.mermarch", &DESIGN.replacen(at, to, 1), json!({}))).replace('\\', "");
        assert!(want.iter().all(|w| h.contains(w)), "{to}: {h}");
    }

    let line = |word: &str| DESIGN.lines().position(|l| l.starts_with(word)).unwrap() as u64;
    for (at, to, want) in [
        ("core = acme.big", "core = ac|me.big", "kind acme.big"),
        ("= medallion", "= me|dallion", "module"),
        ("; use prod", "; use p|rod", "environment"),
        ("follow daily", "follow d|aily", "trace"),
        ("evidence hidden", "evidence h|idden", "rule"),
        ("choose geo", "choose g|eo", "pattern"),
        ("masks pii", "masks p|ii", "class"),
        ("invoices.email;", "invoices.em|ail;", "erp"),
        ("raw -> lake", "r|aw -> lake", "  raw = "),
    ] {
        let d = e.at("textDocument/definition", "a.mermarch", &DESIGN.replacen(at, to, 1), json!({}));
        assert_eq!(d["result"][0]["range"]["start"]["line"], line(want), "{to}: {d}");
    }

    for (at, to, new, count) in [
        ("core = acme.big", "core = acme.b|ig", "acme.huge", 2),
        ("kind acme.lake", "kind acme.la|ke", "house_lake", 2),
        ("module medallion", "module med|allion", "layers", 2),
        ("view net", "view n|et", "network", 1),
        ("; use prod", "; use p|rod", "live", 3),
        ("trace daily", "trace da|ily", "nightly", 2),
        ("rule hidden", "rule hid|den", "masked", 3),
        ("class pii", "class p|ii", "private", 4),
        ("pattern geo", "pattern g|eo", "two_sites", 2),
    ] {
        let uri = e.uri("a.mermarch");
        let r = e.at("textDocument/rename", "a.mermarch", &DESIGN.replacen(at, to, 1), json!({ "newName": new }));
        let edits = &r["result"]["changes"][&uri];
        assert_eq!(edits.as_array().map(Vec::len), Some(count), "{to}: {r}");
        e.open("a.mermarch", &apply(DESIGN, edits));
        assert!(e.faults("a.mermarch").iter().all(|f| f["severity"] != 1 || f["code"].as_str().is_some_and(|c| c.starts_with("E8"))), "{to}: {:?}", e.faults("a.mermarch"));
    }
    for (at, to, new) in [
        ("email: string", "em|ail: string", "mail"),
        ("view net", "view n|et", "two words"),
        ("kind acme.big", "kind acme.b|ig", "acme.lake"),
        ("= dataset \"Raw", "= data|set \"Raw", "table"),
    ] {
        let r = e.at("textDocument/rename", "a.mermarch", &DESIGN.replacen(at, to, 1), json!({ "newName": new }));
        assert!(r["error"]["message"].is_string(), "{to}: {r}");
    }
    let s = e.at("textDocument/documentSymbol", "a.mermarch", &format!("{DESIGN}|"), json!({}));
    let list = s["result"].as_array().unwrap();
    let of = |n: &str| list.iter().find(|x| x["name"] == n).unwrap_or_else(|| panic!("{n}: {s}"));
    assert_eq!((of("medallion")["children"][0]["name"].as_str(), of("silver")["children"][0]["name"].as_str()), (Some("raw"), Some("hash")));
}

#[test]
fn symbols_and_formatting() {
    let mut e = Editor::new("symbols", &[]);
    e.open("a.mermarch", SRC);
    let uri = e.uri("a.mermarch");
    let r = e.ask("textDocument/documentSymbol", json!({ "textDocument": { "uri": uri } }));
    let names: Vec<_> = r["result"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["policy", "revenue", "shop", "back office"]);
    assert_eq!((&r["result"][2]["children"][1]["name"], &r["result"][2]["range"]["end"]["line"]), (&json!("db"), &json!(7)));
    e.open("a.mermarch", "a=app\n  b=app");
    let r = e.ask("textDocument/formatting", json!({ "textDocument": { "uri": uri }, "options": {} }));
    assert_eq!(r["result"][0]["newText"], "a = app\nb = app\n");
    e.open("a.mermarch", "a = app \"open");
    let r = e.ask("textDocument/formatting", json!({ "textDocument": { "uri": uri }, "options": {} }));
    assert!(r["error"]["message"].as_str().unwrap().contains("missing its closing quote"));
}

#[test]
fn bad_messages_do_no_harm() {
    let mut e = Editor::new("bad", &[]);
    e.raw(b"Content-Length: 5\r\n\r\n{nope");
    assert_eq!(e.answer()["error"]["code"], -32700);
    e.raw(b"garbage\r\nmore: garbage\r\n\r\n");
    e.send(json!([1, 2]));
    assert_eq!(e.answer()["error"]["code"], -32600);
    e.send(json!({ "id": 7, "method": 5 }));
    assert_eq!(e.answer()["error"]["code"], -32600);
    let deep = "[".repeat(200_000);
    e.raw(format!("Content-Length: {}\r\n\r\n{deep}", deep.len()).as_bytes());
    assert_eq!(e.answer()["error"]["code"], -32700);
    let long = 33 << 20;
    e.raw(format!("Content-Length: {long}\r\n\r\n").as_bytes());
    let part = vec![b' '; 1 << 20];
    (0..33).for_each(|_| e.raw(&part));
    assert_eq!(e.answer()["error"]["message"], "this message is too long");
    let uri = e.uri("a.mermarch");
    for p in [json!(null), json!({}), json!({ "textDocument": { "uri": uri } }), json!({ "textDocument": { "uri": 3 }, "position": 4 })] {
        for m in ["completion", "hover", "definition", "rename", "documentSymbol", "formatting", "prepareRename"] {
            assert!(e.ask(&format!("textDocument/{m}"), p.clone())["error"].is_object(), "{m} {p}");
        }
        e.tell("textDocument/didChange", p);
    }
    // Every place in odd text, including past its ends.
    let odd = "a = group \"🛒\" {\n b[\"x\"] -[\nc.d.\"e\\\"\n for x in [1,{ a:\n}}}\nstyle\nref ,\nkind : \nx: y ->\n\u{FEFF}\r\n";
    e.open("a.mermarch", odd);
    for line in 0..12 {
        for character in [0, 1, 2, 3, 5, 8, 13, 14, 15, 400] {
            for m in ["completion", "hover", "definition", "prepareRename"] {
                e.ask(&format!("textDocument/{m}"), json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } }));
            }
        }
    }
    e.ask("textDocument/documentSymbol", json!({ "textDocument": { "uri": uri } }));
    assert_eq!(e.ask("shutdown", Value::Null)["result"], Value::Null);
    assert_eq!(e.ask("textDocument/hover", json!({}))["error"]["code"], -32600);
    e.tell("exit", Value::Null);
    assert!(e.child.wait().unwrap().success());
}
