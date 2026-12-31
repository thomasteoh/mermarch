//! The program as people run it: arguments, files, exit codes and output.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// An empty folder that goes away afterwards.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("mermarch-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn put(&self, path: &str, text: &str) -> PathBuf {
        let p = self.0.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    }
    fn get(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    }
    fn list(&self) -> Vec<String> {
        let mut v: Vec<_> = std::fs::read_dir(&self.0).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn finish(o: Output) -> Ran {
    Ran { code: o.status.code().unwrap_or(-1), out: String::from_utf8_lossy(&o.stdout).into(), err: String::from_utf8_lossy(&o.stderr).into() }
}

fn run(dir: &Path, args: &[&str]) -> Ran {
    finish(Command::new(env!("CARGO_BIN_EXE_mermarch")).current_dir(dir).args(args).stdin(Stdio::null()).output().unwrap())
}

fn pipe(dir: &Path, args: &[&str], text: &str) -> Ran {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mermarch")).current_dir(dir).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    finish(c.wait_with_output().unwrap())
}

const GOOD: &str = "a = app \"Shop\"\nb = database \"Orders\"\na -[writes]-> b \"Saves\"\n";

#[test]
fn exit_codes() {
    let d = Dir::new("codes");
    d.put("good.mermarch", GOOD);
    d.put("bad.mermarch", "a = databse \"x\"\n");
    for (args, code, says) in [
        (&["check", "good.mermarch"][..], 0, ""),
        (&["check", "bad.mermarch"], 1, "bad.mermarch:1: "),
        (&["render", "bad.mermarch", "-o", "x.svg"], 1, "did you mean `database`?"),
        (&["render", "none.mermarch"], 2, "there's no file or folder called `none.mermarch`"),
        (&["render", "good.mermarch", "-o", "x.gif"], 2, "can't write `gif`"),
        (&["render"], 2, "needs a file"),
        (&["render", "good.mermarch", "bad.mermarch"], 2, "takes one file"),
        (&["rendr", "good.mermarch"], 2, "did you mean `render`?"),
        (&["render", "good.mermarch", "--them", "dark"], 2, "did you mean `--theme`?"),
        (&["table", "glosary", "good.mermarch"], 2, "there's no table called"),
        (&["table", "glossary"], 2, "takes a name and a file"),
        (&[], 2, "mermarch render FILE"),
        (&["help"], 0, ""),
        (&["render", "--help"], 0, ""),
    ] {
        let r = run(&d.0, args);
        assert_eq!(r.code, code, "{args:?}: {}", r.err);
        assert!(r.err.contains(says), "{args:?}: {}", r.err);
        assert!(code != 0 || r.err.is_empty(), "{args:?}: {}", r.err);
    }
    assert_eq!(d.list(), ["bad.mermarch", "good.mermarch"], "a failed run leaves nothing behind");
}

#[test]
fn formats() {
    let d = Dir::new("formats");
    d.put("a.mermarch", GOOD);
    for (ending, start) in [("svg", &b"<svg"[..]), ("png", b"\x89PNG"), ("pdf", b"%PDF"), ("html", b"<!DOCTYPE html>"), ("mmd", b"")] {
        let r = run(&d.0, &["render", "a.mermarch", "-o", &format!("a.{ending}")]);
        assert_eq!(r.code, 0, "{ending}: {}", r.err);
        assert!(std::fs::read(d.0.join(format!("a.{ending}"))).unwrap().starts_with(start), "{ending}");
    }
    assert!(run(&d.0, &["render", "a.mermarch"]).out.starts_with("<svg"));
    assert!(run(&d.0, &["render", "a.mermarch", "--format", "mermaid"]).out.contains("flowchart"));
    assert_eq!(d.list().len(), 6, "no temporary files are left");
}

#[test]
fn problems_as_json() {
    let d = Dir::new("json");
    let r = pipe(&d.0, &["check", "-", "--name", "block #x", "--line", "41", "--problems", "json"], "a = app \"A\"\na = databse \"x\"\nb = nothng\n");
    assert_eq!(r.code, 1);
    let list: serde_json::Value = serde_json::from_str(&r.err).expect("one JSON value");
    assert!(list.as_array().unwrap().len() >= 2, "{list}");
    assert_eq!((&list[0]["at"]["file"], &list[0]["at"]["line"]), (&"block #x".into(), &42.into()), "{list}");
    let fine = pipe(&d.0, &["check", "-", "--problems=json"], GOOD);
    assert_eq!((fine.code, fine.err.trim()), (0, "[]"));
}

#[test]
fn small_text_fails_a_check() {
    let d = Dir::new("small");
    let long = String::from("direction right\n") + &(0..14).map(|i| format!("n{i} -> n{}\n", i + 1)).collect::<String>();
    d.put("a.mermarch", &long);
    d.put("b.mermarch", &format!("min_text 1\n{long}"));
    let r = run(&d.0, &["check", "a.mermarch"]);
    assert!(r.code == 1 && r.err.contains("min_text") && r.err.starts_with("a.mermarch: "), "{}", r.err);
    assert_eq!(run(&d.0, &["check", "b.mermarch"]).code, 0);
    let r = run(&d.0, &["render", "a.mermarch", "-o", "a.svg"]);
    assert!(r.code == 0 && r.err.contains("warning: titles will print at"), "{}", r.err);
}

#[test]
fn includes_name_their_own_file() {
    let d = Dir::new("include");
    d.put("sub/part.mermarch", "a = app \"A\"\nb = databse \"B\"\n");
    d.put("sub/main.mermarch", "include \"part.mermarch\"\n");
    let r = run(&d.0, &["check", "sub/main.mermarch"]);
    assert!(r.err.starts_with("sub/part.mermarch:2: "), "{}", r.err);
    d.put("other/main.mermarch", "include \"part.mermarch\"\n");
    assert!(run(&d.0, &["check", "other/main.mermarch", "--dir", "sub"]).err.starts_with("sub/part.mermarch:2: "));
}

#[cfg(unix)]
#[test]
fn nothing_outside_the_folder_is_read() {
    use std::os::unix::fs::symlink;
    let d = Dir::new("outside");
    d.put("secret.mermarch", "s = app \"Secret words\"\n");
    d.put("in/x.mermarch", "");
    symlink(d.0.join("secret.mermarch"), d.0.join("in/link.mermarch")).unwrap();
    symlink(&d.0, d.0.join("in/up")).unwrap();
    for path in ["../secret.mermarch", "link.mermarch", "up/secret.mermarch", "/etc/hostname", "@config/../secret.mermarch"] {
        d.put("in/main.mermarch", &format!("include \"{path}\"\n"));
        let r = run(&d.0, &["render", "in/main.mermarch"]);
        assert!(r.code == 1 && !r.out.contains("Secret"), "{path}: {}", r.err);
    }
}

#[test]
fn whole_files_are_written() {
    let d = Dir::new("write");
    d.put("a.mermarch", GOOD);
    d.put("a.svg", "old");
    assert_eq!(run(&d.0, &["render", "a.mermarch", "-o", "a.svg"]).code, 0);
    assert!(d.get("a.svg").ends_with("</svg>\n"));
    let r = run(&d.0, &["render", "a.mermarch", "-o", "nowhere/a.svg"]);
    assert!(r.code == 2 && r.err.contains("nowhere"), "{}", r.err);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("a.svg", d.0.join("l.svg")).unwrap();
        assert_eq!(run(&d.0, &["render", "a.mermarch", "-o", "l.svg"]).code, 0);
        assert!(d.0.join("l.svg").is_symlink(), "a link stays a link");
        assert_eq!(run(&d.0, &["render", "a.mermarch", "-o", "/dev/null", "--format", "svg"]).code, 0);
    }
}

#[test]
fn configuration() {
    let d = Dir::new("config");
    d.put("docs/deep/a.mermarch", GOOD);
    d.put("mermarch.json", "{ \"theme\": \"dark\" }");
    let dark = run(&d.0, &["render", "docs/deep/a.mermarch"]).out;
    let plain = run(&d.0, &["render", "docs/deep/a.mermarch", "--theme", "clean"]).out;
    assert!(dark != plain && !dark.contains("height=\"100%\" fill=\"#FFFFFF\"") && plain.contains("height=\"100%\" fill=\"#FFFFFF\""));
    for (text, want) in [("{", "mermarch.json"), ("[]", "this should be"), ("{\"theme\": 3}", "should be text"), ("{\"icons\": {\"azure\": \"nope\"}}", "icon pack `azure`")] {
        d.put("mermarch.json", text);
        let r = run(&d.0, &["render", "docs/deep/a.mermarch"]);
        assert!(r.code == 2 && r.err.contains(want), "{text}: {}", r.err);
    }
    d.put("mermarch.json", "{ \"theme\": \"brand.mermarch\" }");
    let r = run(&d.0, &["render", "docs/deep/a.mermarch"]);
    assert!(r.code == 1 && r.err.contains("brand.mermarch") && !r.err.contains("@config"), "{}", r.err);
}

#[test]
fn icon_packs() {
    let d = Dir::new("icons");
    d.put("a.mermarch", "v = azure.key_vault \"Vault\"\n");
    let icon = |c: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\"><path d=\"M0 0h1v1Z\" fill=\"{c}\"/></svg>");
    d.put("pack/b/10245-icon-service-Key-Vaults.svg", &icon("blue"));
    d.put("pack/a/00001-icon-service-Key-Vaults(classic).svg", &icon("red"));
    d.put("mermarch.json", "{ \"icons\": { \"azure\": \"pack\" } }");
    let r = run(&d.0, &["render", "a.mermarch"]);
    assert!(r.err.is_empty() && r.out.contains("data:image/svg+xml;base64,"), "{}", r.err);
    let page = run(&d.0, &["render", "a.mermarch", "--format", "html"]).out;
    assert_eq!(page.matches("data:image/svg+xml;base64,").count(), 1, "an icon is in the page once");
    d.put("b.mermarch", "a = app \"A\" { icon \"./own.svg\" }\nb = app \"B\" { icon \"./../own.svg\" }\n");
    d.put("own.svg", &icon("green"));
    let r = run(&d.0, &["render", "b.mermarch"]);
    assert_eq!(r.out.matches("data:image/svg+xml;base64,").count(), 1);
    assert!(r.err.contains("own.svg"), "nothing above the folder is read: {}", r.err);
}

const DOC: &str =
    "---\ntitle: T\n---\n\nBefore\n\n```mermarch {#fig:one caption=\"The [first].\" width=60%}\na = app \"A\"\na -> b\n```\n\n```mermarch\nx -> y\n```\n\n```python\nstill\n```\n";

#[test]
fn markdown() {
    let d = Dir::new("md");
    d.put("doc/in.md", DOC);
    let r = run(&d.0, &["md", "doc/in.md", "-o", "doc/out.md"]);
    assert_eq!(r.code, 0, "{}", r.err);
    let out = d.get("doc/out.md");
    assert!(out.contains("![The \\[first\\].](<diagrams/fig-one.svg>){#fig:one width=60%}\n"), "{out}");
    assert!(out.starts_with("---\ntitle: T\n---\n\nBefore\n") && out.ends_with("```python\nstill\n```\n"), "{out}");
    assert!(d.get("doc/diagrams/fig-one.svg").starts_with("<svg"));
    let again = run(&d.0, &["md", "doc/in.md", "-o", "doc/out.md"]);
    assert!(again.code == 0 && d.get("doc/out.md") == out);

    let r = run(&d.0, &["md", "doc/in.md", "-o", "out.md", "--format", "mermaid"]);
    assert!(r.code == 0 && d.get("out.md").contains("```mermaid\n") && d.get("out.md").contains("*The [first].*"));
    let r = run(&d.0, &["md", "doc/in.md", "-o", "./out.md", "--assets", "pics", "--format", "html"]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(d.get("out.md").contains("<iframe src=\"pics/fig-one.html\" title=\"The [first].\""), "{}", d.get("out.md"));
}

/// Nobody names the pictures a document makes, so a link that came with the
/// document can't send one somewhere else.
#[cfg(unix)]
#[test]
fn markdown_writes_nothing_through_a_link() {
    use std::os::unix::fs::symlink;
    let d = Dir::new("md-link");
    d.put("doc/in.md", DOC);
    d.put("doc/diagrams/x", "");
    d.put("mine", "keep");
    symlink(d.0.join("mine"), d.0.join("doc/diagrams/fig-one.svg")).unwrap();
    let r = run(&d.0, &["md", "doc/in.md", "-o", "doc/out.md"]);
    assert!(r.code == 0 && d.get("mine") == "keep" && d.get("doc/diagrams/fig-one.svg").starts_with("<svg"), "{}", r.err);
    std::fs::remove_dir_all(d.0.join("doc/diagrams")).unwrap();
    std::fs::create_dir(d.0.join("other")).unwrap();
    symlink(d.0.join("other"), d.0.join("doc/diagrams")).unwrap();
    let r = run(&d.0, &["md", "doc/in.md", "-o", "doc/out.md"]);
    assert!(r.code == 2 && r.err.contains("--assets") && !d.0.join("other/fig-one.svg").exists(), "{}", r.err);
    assert_eq!(run(&d.0, &["md", "doc/in.md", "-o", "doc/out.md", "--assets", "doc/diagrams"]).code, 0);
}

/// A few hundred bytes can ask for more memory than there is.
#[test]
fn pictures_that_cost_too_much_are_refused() {
    let d = Dir::new("costly");
    let svg = |inside: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">{inside}</svg>"#);
    let many = "<g opacity=\".5\"><path d=\"M0 0h10v10z\"/><path d=\"M0 0h9v9z\"/></g>".repeat(9000);
    for (name, inside) in [
        (
            "pattern",
            r##"<pattern id="p" width="1000000" height="1000000" patternUnits="userSpaceOnUse"><path d="M0 0h9v9z"/></pattern><path d="M0 0h10v10z" fill="url(#p)"/>"##.to_string(),
        ),
        ("path", format!(r#"<path d="M0 0{}"/>"#, "l9 9l-8 -9".repeat(40_000))),
        ("layers", many),
    ] {
        d.put("p.svg", &svg(&inside));
        d.put("a.mermarch", "a = app { picture \"./p.svg\"; alt \"P\" }\n");
        let from = std::time::Instant::now();
        let r = run(&d.0, &["render", "a.mermarch", "-o", "a.png"]);
        assert!(r.err.contains("too complicated") && from.elapsed().as_secs() < 30, "{name}: {} {:?}", r.err, from.elapsed());
    }
}

#[test]
fn a_page_has_room_for_so_many_views() {
    let d = Dir::new("many-views");
    let views: String = (0..300).map(|i| format!("view v{i} {{ depth 1 }}\n")).collect();
    d.put("a.mermarch", &format!("for i in range(1, 900) {{ g[i] = app }}\n{views}"));
    let r = run(&d.0, &["render", "a.mermarch", "-o", "a.html", "--view", "v299"]);
    assert!(r.code == 0 && r.err.contains("leaves out") && d.get("a.html").contains("v299"), "{}", r.err);
}

#[test]
fn markdown_follows_its_metadata() {
    let d = Dir::new("meta");
    d.put("in.md", &DOC.replace("title: T", "mermarch-format: png\nmermarch-interactive: true"));
    assert_eq!(run(&d.0, &["md", "in.md", "-o", "out.md"]).code, 0);
    let out = d.get("out.md");
    assert!(out.contains("(<diagrams/fig-one.png>)") && out.contains("[Open the interactive version](<diagrams/fig-one.html>)"), "{out}");
    assert!(d.get("diagrams/fig-one.html").starts_with("<!DOCTYPE html>"));
}

#[test]
fn markdown_tables() {
    let d = Dir::new("tables");
    let term = "```mermarch {table=NAME}\nterm revenue \"Revenue\" { means \"Sales\" }\n```\n";
    d.put("in.md", &term.replace("NAME", "glossary"));
    let r = run(&d.0, &["md", "in.md"]);
    assert!(r.code == 0 && r.out.starts_with("| Term |") && r.out.contains("| Revenue | Sales |"), "{}{}", r.out, r.err);
    d.put("in.md", &term.replace("NAME", "glosary"));
    let r = run(&d.0, &["md", "in.md"]);
    assert!(r.code == 1 && r.err.contains("in.md:1: ") && r.err.contains("no table called"), "{}", r.err);
}

#[test]
fn a_fault_in_markdown_gives_the_line_and_writes_nothing() {
    let d = Dir::new("faults");
    d.put("in.md", &DOC.replace("x -> y", "x = databse \"x\"").replace("a = app", "a = ap"));
    let r = run(&d.0, &["md", "in.md", "-o", "out.md"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("in.md:8: ") && r.err.contains("in.md:13: "), "every block is checked: {}", r.err);
    assert_eq!(d.list(), ["in.md"]);
    d.put("in.md", "one\n\n```mermarch\na -> b\n");
    let r = run(&d.0, &["md", "in.md"]);
    assert!(r.code == 1 && r.err.starts_with("in.md:3: ") && r.err.contains("never closed"), "{}", r.err);
}

#[test]
fn references_as_json() {
    let d = Dir::new("refs");
    assert_eq!(pipe(&d.0, &["refs", "-"], GOOD).out, "[]");
}

#[test]
fn fmt_works_in_place() {
    let d = Dir::new("fmt");
    let f = d.put("m.mermarch", "// Top\na=group \"A\"{\nx = app \"X\"   // Here\n\n\n}\n");
    let r = run(&d.0, &["fmt", "m.mermarch", "--check"]);
    assert_eq!(r.code, 1, "{}", r.err);
    assert!(r.err.contains("not formatted"));
    assert_eq!(run(&d.0, &["fmt", "m.mermarch"]).code, 0);
    let done = d.get("m.mermarch");
    assert!(done.contains("a = group \"A\" {") && done.contains("  x = app \"X\"") && done.contains("// Here"), "{done}");
    let time = |f: &Path| std::fs::metadata(f).unwrap().modified().unwrap();
    let before = time(&f);
    assert_eq!(run(&d.0, &["fmt", "m.mermarch", "--check"]).code, 0);
    assert_eq!(run(&d.0, &["fmt", "m.mermarch"]).code, 0);
    assert_eq!((time(&f), d.list()), (before, vec!["m.mermarch".to_string()]));
    assert_eq!(pipe(&d.0, &["fmt", "-"], "a=app \"A\"").out, "a = app \"A\"\n");
    let r = pipe(&d.0, &["fmt", "-", "--name", "doc.md", "--line", "5"], "a = app \"A");
    assert!(r.code == 1 && r.out.is_empty() && r.err.starts_with("doc.md:5: "), "{}", r.err);
}

#[test]
fn views_dates_and_strictness() {
    let d = Dir::new("views");
    d.put("m.mermarch", "a = app \"A\"\n");
    let r = run(&d.0, &["render", "m.mermarch", "--view", "small"]);
    assert!(r.code == 1 && r.out.is_empty() && r.err.contains("no view called `small`"), "{}", r.err);
    d.put("d.md", "Text\n\n```{.mermarch view=small}\na = app \"A\"\n```\n");
    let r = run(&d.0, &["md", "d.md"]);
    assert!(r.code == 1 && r.err.starts_with("d.md:3: ") && r.err.contains("no view called `small`"), "{}", r.err);
    assert_eq!(run(&d.0, &["render", "m.mermarch", "--today", "soon"]).code, 2);
    d.put("w.mermarch", "a = app \"A\" { icon \"./none.svg\" }\n");
    assert_eq!(run(&d.0, &["render", "w.mermarch"]).code, 0);
    let r = run(&d.0, &["render", "w.mermarch", "--strict"]);
    assert!(r.code == 1 && r.out.is_empty() && r.err.contains("W402") && !r.err.contains("warning"), "{}", r.err);
}

#[test]
fn icons_a_pack_lacks() {
    let d = Dir::new("lacks");
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\"/>";
    for f in ["Key-Vaults", "App-Services", "Storage-Accounts"] {
        d.put(&format!("packs/Az/sub/00123-icon-service-{f}.svg"), svg);
    }
    d.put("m.mermarch", "a = azure.key_vault \"K\"\nb = app \"B\" { icon \"azure/Storage-Acounts\" }\nc = app \"C\" { icon \"other/x\" }\n");
    let r = run(&d.0, &["icons", "packs/Az"]);
    assert_eq!((r.code, r.out.as_str()), (0, "app-services\nkey-vaults\nstorage-accounts\n"));
    let r = run(&d.0, &["icons", "packs/Az", "m.mermarch"]);
    assert!(r.code == 0 && r.out.contains("uses 0 icons from `Az`, use `--name`"), "{}{}", r.out, r.err);
    let lacking = |args: &[&str]| {
        let r = run(&d.0, args);
        assert_eq!(r.code, 1);
        assert!(r.out.contains("uses 2 icons from `azure` and 1 of them"), "{}", r.out);
        assert!(r.err.starts_with("m.mermarch:2:") && r.err.contains("did you mean `azure/storage-accounts`?"), "{}", r.err);
    };
    lacking(&["icons", "packs/Az", "m.mermarch", "--name", "azure"]);
    d.put("mermarch.json", "{ \"icons\": { \"azure\": \"packs/Az\" } }");
    lacking(&["icons", "packs/Az", "m.mermarch"]);
    assert_eq!(run(&d.0, &["icons", "nowhere"]).code, 2);
    assert_eq!(run(&d.0, &["icons", "m.mermarch"]).code, 2);
}

const GOVERNED: &str = "nfr = requirement \"Recover\" { rpo 1h }\nsales = database \"Sales\"\nnfr -[applies_to]-> sales\nalice = person\nreaders = role\nalice -[member_of]-> readers\nreaders -[grants]-> sales \"read only\"\n\
    pattern copy \"A copy\" { for r in every requirement; for d in r.applies_to; make { spare[d] = database \"Spare\"; d -> spare[d] } }\n";

#[test]
fn open_decisions_draw_but_fail_the_check() {
    let d = Dir::new("open");
    d.put("m.mermarch", GOVERNED);
    let r = run(&d.0, &["check", "m.mermarch"]);
    assert!(r.code == 1 && r.err.contains("`nfr` has no decision yet, and `copy` fits") && r.err.contains("[E801]"), "{}", r.err);
    let r = run(&d.0, &["render", "m.mermarch"]);
    assert!(r.code == 0 && r.out.contains("Decide: Recover"), "{}{}", r.out, r.err);
    let r = run(&d.0, &["render", "m.mermarch", "--strict"]);
    assert!(r.code == 1 && r.out.is_empty(), "{}", r.out);
    assert!(run(&d.0, &["eject", "m.mermarch", "copy"]).err.contains("hasn't made anything"));
    d.put("m.mermarch", &format!("{GOVERNED}adr = decision {{ addresses nfr; choose copy }}\n"));
    assert_eq!(run(&d.0, &["check", "m.mermarch"]).code, 0);
    let r = run(&d.0, &["explain", "m.mermarch", "spare[sales]"]);
    assert_eq!(
        r.out,
        "element spare[sales], Spare (m.mermarch:8)\n  from pattern copy, A copy (m.mermarch:8)\n  from decision adr (m.mermarch:9)\n  from requirement nfr, Recover, rpo 1h (m.mermarch:1)\n  sales -> spare[sales], by copy (m.mermarch:8)\n",
        "{}",
        r.err
    );
    let v: serde_json::Value = serde_json::from_str(&run(&d.0, &["explain", "m.mermarch", "spare[sales]", "--format", "json"]).out).unwrap();
    assert_eq!((&v["origin"]["by"], v["chain"].as_array().unwrap().len()), (&"copy".into(), 4));
    let r = run(&d.0, &["eject", "m.mermarch", "copy"]);
    assert!(r.code == 0 && r.out.contains("\nspare[\"sales\"] = database \"Spare\"\n") && r.out.ends_with("sales -> spare[\"sales\"]\n"), "{}{}", r.out, r.err);
    for args in [["explain", "m.mermarch", "sale"], ["eject", "m.mermarch", "copi"], ["access", "m.mermarch", "sale"]] {
        let r = run(&d.0, &args);
        assert!(r.code != 0 && r.err.contains("did you mean `"), "{}", r.err);
    }
}

#[test]
fn access_and_dates() {
    let d = Dir::new("govern");
    d.put(
        "m.mermarch",
        &GOVERNED
            .replace("pattern copy", "rule owned { for x in every database; needs x.owner }\nwaive owned on sales { because \"New\"; by ops; until \"2026-06-30\" }\npattern copy")
            .replace("for r in every requirement;", "for r in every goal;"),
    );
    let r = run(&d.0, &["access", "m.mermarch", "sales"]);
    assert_eq!(r.out, "alice, through readers: read only (m.mermarch:7)\n", "{}", r.err);
    let v: serde_json::Value = serde_json::from_str(&run(&d.0, &["access", "m.mermarch", "sales", "--format", "json"]).out).unwrap();
    assert_eq!(v["readers"][0]["through"][0], "readers");
    assert_eq!(run(&d.0, &["check", "m.mermarch", "--today", "2026-06-30"]).code, 0);
    let r = run(&d.0, &["check", "m.mermarch", "--today", "2026-07-01"]);
    assert!(r.code == 1 && r.err.contains("ended on 2026-06-30") && r.err.contains("E812") && r.err.contains("E810"), "{}", r.err);
    assert!(run(&d.0, &["table", "requirements", "m.mermarch"]).out.contains("| Recover | rpo 1h | Sales |"));
}

const DATA: &str = "erp = dataset \"ERP\" { mail: string }\nload = pipeline \"Load\" { owner \"Data team\" }\ngold = dataset \"Gold\" { who: string { from erp.mail } }\nlake = storage \"Lake\"\nneed = requirement \"Keep it\"\n\
    erp -[data]-> load -[writes]-> gold -[stored_in]-> lake\ngold -[satisfies]-> need\n";

#[test]
fn questions_are_answered_in_words_or_json() {
    let d = Dir::new("trace");
    d.put("m.mermarch", DATA);
    let json = |args: &[&str]| {
        let r = run(&d.0, &[args, &["--json"]].concat());
        assert_eq!(r.code, 0, "{}", r.err);
        serde_json::from_str::<serde_json::Value>(&r.out).unwrap()
    };
    let r = run(&d.0, &["trace", "m.mermarch", "gold.who", "up"]);
    assert_eq!((r.code, r.out.as_str()), (0, "what feeds gold.who\n  1  erp (mail)  dataset \"ERP\", by `from`, next to gold.who\nthrough load\n"), "{}", r.err);
    let v = json(&["trace", "m.mermarch", "erp", "down"]);
    assert_eq!((&v["direction"], &v["found"][0]["columns"][0], &v["found"][1]["coarse"]), (&"down".into(), &"who".into(), &true.into()));
    let r = run(&d.0, &["impact", "m.mermarch", "lake"]);
    assert!(r.out.starts_with("what runs on or is stored in lake\n  1  gold  dataset"), "{}", r.out);
    let v = json(&["impact", "m.mermarch", "erp"]);
    assert_eq!((&v["owners"][0]["owner"], &v["owners"][0]["owns"][0]), (&"Data team".into(), &"load".into()));
    let v = json(&["why", "m.mermarch", "lake"]);
    assert_eq!((&v["found"][0]["id"], &v["found"][1]["id"], &v["found"][1]["by"]), (&"gold".into(), &"need".into(), &"satisfies".into()));
    for (args, code, want) in [
        (&["trace", "m.mermarch", "gold", "sideways"][..], 2, "up or down"),
        (&["trace", "m.mermarch", "gold.whom", "up"], 2, "did you mean `who`?"),
        (&["why", "m.mermarch"], 2, "takes a file and an id"),
        (&["impact", "m.mermarch", "nope"], 2, "nothing here is called `nope`"),
    ] {
        let r = run(&d.0, args);
        assert!(r.code == code && r.err.contains(want), "{args:?} {}", r.err);
    }
    let r = run(&d.0, &["why", "m.mermarch", "erp"]);
    assert_eq!((r.code, r.out.as_str()), (0, "nothing here says why erp is needed\n"));
}

#[test]
fn differences() {
    let d = Dir::new("diff");
    d.put("old.mermarch", "s = dataset \"S\" { id: string }\nt = dataset \"T\" { id: string { from s.id } }\n");
    d.put("new.mermarch", "s = dataset \"S\" { key_id: string }\nt = dataset \"T\" { id: string { from s.id } }\n");
    assert_eq!(run(&d.0, &["diff", "old.mermarch", "old.mermarch"]).out, "Nothing changed\n");
    let r = run(&d.0, &["diff", "old.mermarch", "new.mermarch"]);
    assert!(r.code == 1 && r.out.contains("- column s.id") && r.out.contains("! `t.id` still comes from `s.id`, which is gone"), "{}{}", r.out, r.err);
    let r = run(&d.0, &["diff", "old.mermarch", "new.mermarch", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!((&v["breaks"][0]["id"], &v["changes"][0]["how"], &v["changes"][0]["at"]["file"]), (&"t.id".into(), &"removed".into(), &"old.mermarch".into()));
    d.put("env.mermarch", "c = azure.storage_account \"C\"\nenvironment nprod { extend c { replication LRS } }\nenvironment prod { extend c { replication GRS } }\n");
    for args in [["diff", "env.mermarch", "--env", "nprod", "prod"], ["diff", "--env", "nprod", "prod", "env.mermarch"]] {
        let r = run(&d.0, &args);
        assert!(r.code == 0 && r.out.starts_with("~ element c: replication from LRS to GRS\n"), "{}{}", r.out, r.err);
    }
    assert!(run(&d.0, &["diff", "env.mermarch", "--env", "prod"]).out.contains("replication set to GRS"));
    assert!(run(&d.0, &["diff", "env.mermarch", "--env", "nprod", "prdo"]).err.contains("did you mean `prod`?"));
    assert_eq!(run(&d.0, &["diff", "env.mermarch"]).code, 2);
    let r = pipe(&d.0, &["diff", "old.mermarch", "-"], "s = dataset \"S\" { id: string }\n");
    assert!(r.code == 0 && r.out.starts_with("- element t \"T\""), "{}{}", r.out, r.err);
}

#[test]
fn facts_as_json() {
    let d = Dir::new("facts");
    d.put("m.mermarch", "term t \"T | x\" { means \"M\" }\na = dataset \"A\" { id: string { means t } }\n");
    let json = |args: &[&str]| {
        let r = run(&d.0, args);
        serde_json::from_str::<serde_json::Value>(&r.out).unwrap_or_else(|e| panic!("{args:?} {e}: {}{}", r.out, r.err))
    };
    let v = json(&["check", "m.mermarch", "--json"]);
    assert_eq!((&v["ok"], &v["problems"][0]["code"]), (&true.into(), &"W301".into()));
    assert_eq!(json(&["table", "glossary", "m.mermarch", "--json"])[0]["Term"], "T | x");
    assert_eq!(json(&["table", "columns", "m.mermarch", "--json"])[0]["Column"], "id");
    assert_eq!(json(&["fmt", "m.mermarch", "--check", "--json"])[0]["formatted"], true);
    assert_eq!(json(&["refs", "m.mermarch", "--json"]), serde_json::json!([]));
    assert_eq!(json(&["model", "m.mermarch", "--json"])["format"], 1);
    assert!(json(&["bench", "m.mermarch", "--json"])["ms"]["compile"].as_f64().is_some());
    d.put("p/x.svg", "<svg/>");
    assert_eq!(json(&["icons", "p", "--json"]), serde_json::json!(["x"]));
    d.put("i.mermarch", "a = app \"A\" { icon \"p/y\" }\n");
    assert_eq!(json(&["icons", "p", "i.mermarch", "--json"])[0]["missing"], serde_json::json!(["y"]));
}

/// Only a check fails over a rule or an open decision.
#[test]
fn governance_takes_one_line() {
    let d = Dir::new("governed");
    let src =
        "a = dataset \"A\" { x: int }\nb = dataset \"B\" { x: int { from a.x } }\nn = requirement\nn -[applies_to]-> b\nrule owned { for d in every dataset; needs d.owner }\n";
    d.put("m.mermarch", src);
    d.put("n.mermarch", &src.replace("\"B\"", "\"Bee\""));
    d.put("doc.md", &format!("```mermarch\n{src}```\n"));
    let note = "2 governance problems, run `mermarch check m.mermarch` to see them\n";
    for args in [
        &["trace", "m.mermarch", "b", "up"][..],
        &["impact", "m.mermarch", "a"],
        &["why", "m.mermarch", "b"],
        &["bench", "m.mermarch"],
        &["model", "m.mermarch"],
        &["table", "columns", "m.mermarch"],
        &["scene", "m.mermarch"],
        &["explain", "m.mermarch", "a"],
        &["access", "m.mermarch", "a"],
        &["render", "m.mermarch"],
    ] {
        let r = run(&d.0, args);
        assert!(r.code == 0 && !r.out.is_empty() && r.err == note, "{args:?} {} {}", r.code, r.err);
    }
    let r = run(&d.0, &["refs", "m.mermarch"]);
    assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "[]", ""));
    let r = run(&d.0, &["md", "doc.md"]);
    assert!(r.code == 0 && r.err.ends_with("run `mermarch md doc.md --problems json` to see them\n"), "{}", r.err);
    let r = run(&d.0, &["diff", "m.mermarch", "n.mermarch"]);
    assert!(r.code == 0 && r.out.contains("0 broken") && r.err == format!("{note}{}", note.replace("m.m", "n.m")), "{}", r.err);
    let r = run(&d.0, &["trace", "m.mermarch", "b", "up", "--json"]);
    assert!(r.code == 0 && r.err.matches("E810").count() == 2, "{}", r.err);
    assert_eq!(run(&d.0, &["trace", "m.mermarch", "b", "up", "--strict"]).code, 1);
    let r = run(&d.0, &["check", "m.mermarch"]);
    assert!(r.code == 1 && r.err.matches("E810").count() == 2, "{}", r.err);
    let r = run(&d.0, &["explain", "m.mermarch", "b"]);
    assert!(r.out.contains("a -[data]-> b, by the compiler, `b.x` comes from `a.x`"), "{}", r.out);
}

#[test]
fn cards_show_classes() {
    let d = Dir::new("classes");
    d.put(
        "m.mermarch",
        "class pii \"Personal data\" { }\na = dataset \"A\" { mail: string { class pii } }\nb = dataset \"B\" { mail: string key { from a.mail } }\nshow columns\n",
    );
    let r = run(&d.0, &["render", "m.mermarch"]);
    assert!(r.out.contains(">string, pii<") && r.out.contains(">string, key, pii<"), "{}{}", r.out, r.err);
}

/// Its folder may be open to others, so a private file is never readable, even
/// while it's being replaced.
#[cfg(unix)]
#[test]
fn a_private_file_stays_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("mermarch-private-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.mermarch"), "a = app \"A\"\n").unwrap();
    std::fs::write(dir.join("m.svg"), "old").unwrap();
    std::fs::set_permissions(dir.join("m.svg"), PermissionsExt::from_mode(0o600)).unwrap();
    let done = std::process::Command::new(env!("CARGO_BIN_EXE_mermarch")).args(["render", "m.mermarch", "-o", "m.svg"]).current_dir(&dir).status().unwrap();
    let mode = std::fs::metadata(dir.join("m.svg")).unwrap().permissions().mode() & 0o777;
    let new = std::fs::read_to_string(dir.join("m.svg")).unwrap();
    let left = std::fs::read_dir(&dir).unwrap().count();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(done.success() && new.contains("<svg") && mode == 0o600 && left == 2, "{mode:o}");
}

#[test]
fn it_says_its_version() {
    for word in ["version", "--version", "-V"] {
        let out = Command::new(env!("CARGO_BIN_EXE_mermarch")).arg(word).output().unwrap();
        assert_eq!(String::from_utf8(out.stdout).unwrap(), format!("mermarch {}\n", env!("CARGO_PKG_VERSION")));
    }
}

#[test]
fn the_guide_is_right() {
    let d = Dir::new("guide");
    let guide = run(&d.0, &["guide"]).out;
    assert!(!guide.contains("@KINDS@") && guide.contains("`dataset`") && guide.contains("`governed_by`") && guide.contains(env!("CARGO_PKG_VERSION")));
    // It has to be cheap to read. Four letters is about one token.
    assert!(guide.len() < 20_000, "{} letters", guide.len());
    let blocks: Vec<&str> = guide.split("```mermarch\n").skip(1).map(|b| b.split("```").next().unwrap()).collect();
    assert!(blocks.len() >= 6);
    for b in blocks {
        let r = pipe(&d.0, &["check", "-", "--today", "2026-12-29", "--problems", "json"], b);
        assert_eq!((r.code, r.err.trim()), (0, "[]"), "{b}");
    }
}

/// What a newcomer copies has to work, and draw what the page shows.
#[test]
fn the_readme_is_right() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
    let readme = read("README.md");
    let source = readme.split("```mermarch\n").nth(1).unwrap().split("```").next().unwrap();
    assert_eq!(source, read("samples/readme.mermarch"));
    let d = Dir::new("readme");
    let r = pipe(&d.0, &["render", "-", "--format", "svg"], source);
    assert!(r.code == 0 && r.out == read("samples/readme.svg"), "draw samples/readme.svg again. {}", r.err);
}

#[test]
fn columns_that_might_be_touched_are_listed() {
    let d = Dir::new("perhaps");
    d.put("m.mermarch", "a = dataset { x: int }\nb = dataset { x: int { from a.x }; loose: int }\na -[data]-> b\n");
    for ask in [&["trace", "m.mermarch", "a.x", "down"][..], &["impact", "m.mermarch", "a.x"]] {
        let r = run(&d.0, ask);
        assert!(r.out.contains("b (x), perhaps loose  dataset"), "{}", r.out);
        let r = run(&d.0, &[ask, &["--json"]].concat());
        assert!(r.out.contains("\"maybe\":[\"loose\"]"), "{}", r.out);
    }
}

#[test]
fn check_reads_every_view_and_environment() {
    let d = Dir::new("others");
    for (more, says) in [
        ("view v { theme nope }", "x.mermarch:4: there's no theme called `nope`"),
        ("environment e { extend a { ownr \"x\" } }", "in the environment `e`, did you mean `owner`?"),
        ("environment e { without b }\nview v { use e; focus b }", "the view `v` can't be drawn"),
    ] {
        d.put("x.mermarch", &format!("{GOOD}{more}\n"));
        let r = run(&d.0, &["check", "x.mermarch"]);
        let all = format!("{}{}", r.out, r.err);
        assert_eq!(r.code, 1, "{more}: {all}");
        assert_eq!(all.matches(says).count(), 1, "{more}: {all}");
        // The file's own drawing is fine.
        assert_eq!(run(&d.0, &["render", "x.mermarch", "-o", "x.svg"]).code, 0, "{more}");
    }
}

#[test]
fn a_page_leaves_out_a_view_its_environment_cant_draw() {
    let d = Dir::new("lost");
    d.put("x.mermarch", &format!("{GOOD}environment e {{ without b }}\nview gone \"Without it\" {{ focus b }}\nview kept \"With it\" {{ only a }}\n"));
    let r = run(&d.0, &["render", "x.mermarch", "--env", "e", "-o", "x.html"]);
    assert_eq!(r.code, 0, "{}", r.err);
    let page = d.get("x.html");
    assert!(page.contains("With it") && !page.contains("Without it"));
    let r = run(&d.0, &["render", "x.mermarch", "--env", "e", "--view", "gone", "-o", "y.svg"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("the view `gone` can't be drawn"), "{}", r.err);
}

#[test]
fn drawing_says_what_went_missing() {
    let d = Dir::new("missing");
    let term = "term rev \"Revenue\" { means \"Money in\"; owner \"Finance\" }\n";
    let groups = "g = group \"G\" { x = dataset \"X\" { id: int key } }\nz = dataset \"Z\" { zid: int key; id: int }\nview entities\ndepth 1\n";
    for (src, code, says) in [
        (format!("{GOOD}c = app\nonly c\ntrace b up\n"), 0, "nothing is left to draw"),
        (format!("{GOOD}style app {{ icon foolder }}\n"), 0, "x.mermarch:4: warning: there's no built-in icon called `foolder`"),
        (groups.into(), 0, "depth"),
        (term.into(), 1, "add `view meaning`"),
        (format!("{term}view meaning\n"), 0, ""),
    ] {
        d.put("x.mermarch", &src);
        let r = run(&d.0, &["render", "x.mermarch", "-o", "x.svg"]);
        assert_eq!(r.code, code, "{src}: {}", r.err);
        if says.is_empty() { assert_eq!(r.err, "", "{src}") } else { assert!(r.err.contains(says), "{src}: {}", r.err) }
    }
}

#[test]
fn fmt_leaves_other_files_alone() {
    let d = Dir::new("fmt-others");
    let (notes, ugly) = ("# Notes\n\na = b\n", "a   = app\n");
    d.put("notes.md", notes);
    d.put("a.mermarch", ugly);
    d.put("b.mermarch", ugly);
    // Nothing is written when one of the files is wrong.
    let r = run(&d.0, &["fmt", "a.mermarch", "notes.md"]);
    assert!(r.code == 2 && r.err.contains("`notes.md` isn't one"), "{}", r.err);
    let r = run(&d.0, &["fmt", "a.mermarch", "b.mermarch", "-o", "c.mermarch"]);
    assert!(r.code == 2 && r.err.contains("takes one file"), "{}", r.err);
    assert_eq!((d.get("notes.md"), d.get("a.mermarch"), d.list().len()), (notes.into(), ugly.into(), 3));

    assert_eq!(run(&d.0, &["fmt", "a.mermarch", "-o", "c.mermarch"]).code, 0);
    assert_eq!((d.get("a.mermarch"), d.get("c.mermarch")), (ugly.into(), "a = app\n".into()));

    for text in ["a --> b\nc -.-> d\n", "a ==> b\n"] {
        d.put("a.mermarch", text);
        run(&d.0, &["fmt", "a.mermarch"]);
        assert_eq!(d.get("a.mermarch"), text);
    }
    assert_eq!(pipe(&d.0, &["fmt", "-"], "a = app\r# x\rb = app\r").out, "a = app\n# x\nb = app\n");
}

#[test]
fn a_file_in_another_encoding_says_so() {
    let d = Dir::new("encoding");
    let wide: Vec<u8> = "\u{feff}a = app\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
    std::fs::write(d.0.join("a.mermarch"), wide).unwrap();
    let r = run(&d.0, &["check", "a.mermarch"]);
    assert!(r.code == 2 && r.err.contains("`a.mermarch` isn't UTF-8 text"), "{}", r.err);
}

#[test]
fn explain_takes_a_name_as_its_written() {
    let d = Dir::new("explain-names");
    d.put("a.mermarch", "d = dataset { x: int }\ns[\"a b\"] = app\nd -- s[\"a b\"]\nenvironment test { without d }\n");
    for (args, code, says) in [
        (&["s[\"a b\"]"][..], 0, "d -- s[a b], by a person"),
        (&["d.x"], 2, "`d.x` is a column. `mermarch explain a.mermarch d` says why its table is there"),
        (&["d.y"], 2, "`d` has no column called `y`"),
        (&["d", "--env", "test"], 2, "the environment `test` leaves out `d`"),
    ] {
        let r = run(&d.0, &[&["explain", "a.mermarch"], args].concat());
        assert!(r.code == code && (r.out + &r.err).contains(says), "{args:?}: {}", r.err);
    }
}

#[test]
fn a_name_nobody_has_is_said_where_it_was_asked_for() {
    let d = Dir::new("asked");
    d.put("a.mermarch", GOOD);
    let r = run(&d.0, &["render", "a.mermarch", "--theme", "drak"]);
    assert!(r.code == 1 && r.err.starts_with("--theme: there's no theme called `drak`, did you mean `dark`?"), "{}", r.err);
    let r = run(&d.0, &["diff", "a.mermarch", "a.mermarch", "--env", "zz"]);
    assert!(r.code == 1 && r.err.contains("there's no environment called `zz`"), "{}", r.err);
    d.put("mermarch.json", "{ \"theme\": \"drak\" }");
    let r = run(&d.0, &["check", "a.mermarch"]);
    assert!(r.code == 1 && r.err.contains("mermarch.json: there's no theme called `drak`"), "{}", r.err);
}

#[test]
fn a_theme_file_is_checked_as_a_theme() {
    let d = Dir::new("theme-file");
    d.put("brand.mermarch", "extends dark\npaper \"#101820\"\n");
    assert_eq!(run(&d.0, &["check", "brand.mermarch"]).code, 0);
    d.put("brand.mermarch", "extends dark\npapr \"#101820\"\n");
    let r = run(&d.0, &["check", "brand.mermarch"]);
    assert!(r.code == 1 && r.err.contains("brand.mermarch:2: a theme can't set `papr`, did you mean `paper`?"), "{}", r.err);
}

#[test]
fn a_misspelt_attribute_on_a_block_is_pointed_out() {
    let d = Dir::new("attributes");
    d.put("a.md", "# Hi\n\n```mermarch {captoin=\"x\" lang=en}\na -> b\n```\n");
    let r = run(&d.0, &["md", "a.md", "-o", "b.md"]);
    assert_eq!((r.code, r.err.trim()), (0, "a.md:3: warning: a block has no `captoin` attribute, did you mean `caption`? [W102]"));
}

const PAGE: &str = "title \"Loans\"\ncaption \"How a book is lent.\"\nfooter \"Desk team\"\na = app \"A\" { status planned }\na -> b\na -[data]-> c\n";

/// Width, height, colour type and pixels per metre of a PNG.
fn png_facts(b: &[u8]) -> (u32, u32, u8, u32) {
    let n = |at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
    let phys = b.windows(4).position(|w| w == b"pHYs").unwrap();
    (n(16), n(20), b[25], n(phys + 4))
}

#[test]
fn a_standalone_picture_comes_out_as_asked() {
    let d = Dir::new("page");
    d.put("a.mermarch", PAGE);
    let render = |more: &[&str]| {
        let r = run(&d.0, &[&["render", "a.mermarch"], more].concat());
        assert_eq!(r.code, 0, "{more:?} {}", r.err);
        std::fs::read(d.0.join(more[more.len() - 1])).unwrap()
    };
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    let plain = text(render(&["-o", "p.svg"]));
    assert!(!plain.contains("How a book is lent") && !plain.contains("Desk team"));
    let svg = text(render(&["--standalone", "--size", "800x600", "-o", "s.svg"]));
    assert!(svg.contains("How a book is lent.") && svg.contains("Desk team") && svg.contains(r#"width="800" height="600""#));
    let bare = text(render(&["--standalone", "--border=off", "--legend", "none", "--background", "none", "-o", "b.svg"]));
    assert!(!bare.contains("Planned</text>") && !bare.contains(r#"<rect width="100%""#) && svg.contains("Planned</text>"));
    // The command line has the last word.
    assert!(text(render(&["--theme", "dark", "--background", "#101820", "-o", "c.svg"])).contains(r##"height="100%" fill="#101820""##));

    assert_eq!(png_facts(&render(&["--size", "1600x900", "-o", "a.png"])).0, 1600);
    assert_eq!(png_facts(&render(&["--size", "a4", "-o", "a.png"])), (3508, 2480, 2, 11811));
    assert_eq!(png_facts(&render(&["--size", "a4-landscape", "--density", "150", "--background", "none", "-o", "a.png"])), (1754, 1240, 6, 5906));
    assert_eq!(png_facts(&render(&["--size", "100mm", "--density", "254", "-o", "a.png"])).0, 1000);
    let (one, two) = (png_facts(&render(&["--density", "100", "-o", "a.png"])), png_facts(&render(&["--density", "200", "-o", "a.png"])));
    assert!(two.0.abs_diff(2 * one.0) < 2 && two.3 == 7874);

    let has = |b: &[u8], w: &str| b.windows(w.len()).any(|x| x == w.as_bytes());
    let pdf = render(&["--size", "a5-portrait", "-o", "a.pdf"]);
    assert!(has(&pdf, "Loans") && has(&pdf, "/ToUnicode"), "a title, and letters to select");
    assert!(!has(&render(&["--text", "outlines", "-o", "a.pdf"]), "/ToUnicode"));
}

#[test]
fn an_option_with_nothing_to_do_is_refused() {
    let d = Dir::new("refused");
    d.put("a.mermarch", PAGE);
    for (args, want) in [
        ("render a.mermarch --size a4 -o a.html", "`--size` does nothing for html"),
        ("render a.mermarch --standalone -o a.html", "already stands on its own"),
        ("render a.mermarch --legend top -o a.mmd", "`--legend` does nothing for mermaid"),
        ("render a.mermarch --density 300 -o a.pdf", "no pixels"),
        ("render a.mermarch --text outlines -o a.png", "for text in a PDF"),
        ("render a.mermarch --border off -o a.svg", "goes with `--standalone`"),
        ("check a.mermarch --standalone", "`--standalone` is for `render`"),
        ("render a.mermarch --background #FFFFFE --theme dark -o a.svg", "--background: this theme is hard to read"),
        ("render a.mermarch --size 30000x30000 -o a.png", "too large for a PNG"),
    ] {
        let r = run(&d.0, &args.split(' ').collect::<Vec<_>>());
        assert!(r.code != 0 && r.err.contains(want), "{args}: {} {}", r.code, r.err);
        assert_eq!(d.list(), ["a.mermarch"], "{args}");
    }
}

/// `-` is standard output, and never a file with that name.
#[test]
fn a_dash_is_standard_output() {
    let d = Dir::new("dash");
    d.put("a.mermarch", GOOD);
    let (plain, dash) = (run(&d.0, &["render", "a.mermarch"]), run(&d.0, &["render", "a.mermarch", "-o", "-"]));
    assert!(dash.code == 0 && dash.out == plain.out && d.list() == ["a.mermarch"], "{:?}", d.list());
}

#[test]
fn a_columns_note_is_in_the_table_the_diff_and_the_rules() {
    let d = Dir::new("notes");
    d.put(
        "a.mermarch",
        "a = dataset \"A\" { x: int { note \"Rounded to cents\" } }\nrule r \"R\" {\n  for c in every column\n  needs c.note\n  says \"{c.path} has no note\"\n}\n",
    );
    d.put("b.mermarch", "a = dataset \"A\" { x: int }\n");
    let r = run(&d.0, &["table", "columns", "a.mermarch"]);
    assert!(r.out.contains("Rounded to cents"), "{}{}", r.out, r.err);
    let r = run(&d.0, &["check", "a.mermarch"]);
    assert_eq!(r.code, 0, "{}", r.err);
    let r = run(&d.0, &["diff", "a.mermarch", "b.mermarch"]);
    assert!(r.out.contains("note"), "{}{}", r.out, r.err);
}
