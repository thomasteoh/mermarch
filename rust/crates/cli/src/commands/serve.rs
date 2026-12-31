//! A live preview in the browser. It only listens on this machine, and draws
//! again when a file the drawing uses changes.

use super::{Command, Outcome};
use crate::args::Options;
use crate::draw::{Format, How, picture};
use crate::http::{Key, Reply, Request, listen};
use crate::project::Project;
use crate::report::{NOTE, Report};
use mermarch_core::{Compiled, ROOT, Severity, meaning};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

pub const COMMAND: Command = Command { name: "serve", takes: "FILE [--port N]", about: "show a live preview that redraws when you save", run };

/// How often files are looked at.
const EVERY: Duration = Duration::from_millis(250);

fn run(o: &Options) -> Outcome {
    let file = o.file("serve")?;
    if file == "-" {
        return Err("`serve` needs a file it can watch, not standard input".into());
    }
    Project::open(file, o)?; // a wrong name is worth stopping for, but only at the start
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, o.port)).map_err(|e| format!("port {}: {e}", o.port))?;
    let port = door.local_addr().map_err(|e| e.to_string())?.port();
    let key = Key::new(port)?;
    let shown = Arc::new(Mutex::new(Shown::default()));
    let mut watch = Watch::default();
    draw(file, o, &shown, &mut watch);
    let _ = writeln!(std::io::stdout(), "http://127.0.0.1:{port}{} shows {file}, press Ctrl+C to stop", key.path());
    let ours = shown.clone();
    std::thread::spawn(move || listen(&door, port, key, move |r| reply(r, &ours)));
    loop {
        std::thread::sleep(EVERY);
        if watch.changed() {
            // Some editors save by replacing the file, which takes a moment.
            std::thread::sleep(Duration::from_millis(40));
            draw(file, o, &shown, &mut watch);
        }
    }
}

/// What a browser sees. The page is the last one that could be drawn.
#[derive(Default)]
struct Shown {
    /// Goes up with every change, to the page or to its problems.
    version: u64,
    /// The version the page was drawn at.
    drawn: u64,
    page: Arc<str>,
    problems: Value,
    places: Value,
}

fn reply(r: &Request, shown: &Mutex<Shown>) -> Reply {
    let s = shown.lock().unwrap_or_else(PoisonError::into_inner);
    match r.path.as_str() {
        "/" => Reply::html(s.page.clone()),
        "/state" if r.query == format!("seen={}", s.version) => Reply::json("{}".into()),
        "/state" => Reply::json(json!({ "version": s.version, "drawn": s.drawn, "problems": s.problems, "places": s.places }).to_string()),
        _ => Reply::error(404, "there's only one page here, at /"),
    }
}

fn draw(file: &str, o: &Options, shown: &Mutex<Shown>, watch: &mut Watch) {
    let started = SystemTime::now();
    let mut files = nearby(file);
    let (page, problems, places) = match Project::open(file, o) {
        Err(e) => (None, json!([{ "severity": "error", "text": e }]), None),
        Ok(p) => {
            let c = p.compile();
            let (page, bad) = picture(&p, &c, p.whole(), How { format: Format::Html, hops: o.hops, no_refs: o.no_refs, strict: false, output: None });
            let mut report = Report::default();
            report.add(c.problems.iter().cloned().chain(bad));
            if !c.failed() {
                report.add(meaning::review(&c.model));
            }
            files.extend(p.read());
            (page.and_then(|b| String::from_utf8(b).ok()), problems(report, &p), Some(places(&p, &c)))
        }
    };
    watch.set(files, started);
    let mut s = shown.lock().unwrap_or_else(PoisonError::into_inner);
    s.version += 1;
    s.problems = problems;
    if let (Some(page), Some(places)) = (page, places) {
        s.places = places;
        // A new comment moves lines but not the drawing, so nothing reloads.
        if s.drawn == 0 || *s.page != *dress(&page, s.drawn) {
            s.drawn = s.version;
            s.page = dress(&page, s.version).into();
        }
    } else if s.drawn == 0 {
        s.page = dress(EMPTY, 0).into();
    }
}

/// A page for a file that has never been drawn.
const EMPTY: &str = "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Mermarch</title>\n<style>html{color-scheme:light dark}body{margin:0;min-height:100vh;display:flex;flex-direction:column;justify-content:flex-end}</style>\n</head>\n<body>\n</body>\n</html>\n";

/// Adds the bar that shows problems and places. The page alone may not ask for
/// anything, so this lets it ask this server.
fn dress(page: &str, version: u64) -> String {
    let page = page.replacen("content=\"default-src 'none';", "content=\"default-src 'none'; connect-src 'self';", 1);
    let bar = include_str!("../preview.html").replace("%DRAWN%", &version.to_string());
    match page.rfind("</body>") {
        Some(i) => format!("{}{bar}{}", &page[..i], &page[i..]),
        None => page + &bar,
    }
}

fn problems(report: Report, p: &Project) -> Value {
    report
        .list(p)
        .iter()
        .map(|d| {
            let word = match d.severity {
                _ if d.code == NOTE => "note",
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            let text = d.suggest.as_ref().map_or(d.message.clone(), |s| format!("{}, did you mean `{s}`?", d.message));
            let mut v = json!({ "severity": word, "code": d.code, "text": text });
            if d.at.line > 0 {
                v["at"] = json!(place(&d.at.file, d.at.line));
            }
            v
        })
        .collect()
}

/// The way people write a place, the full path for an editor, and the line.
fn place(shown: &str, line: u32) -> (String, String, u32) {
    let full = Path::new(shown).canonicalize().unwrap_or_default();
    (shown.to_string(), crate::files::show(&full), line)
}

/// Where each element is written. Files are listed once.
fn places(p: &Project, c: &Compiled) -> Value {
    let mut files: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut names, mut at) = (vec![], BTreeMap::new());
    for i in c.model.walk(ROOT) {
        let e = &c.model[i];
        let n = *files.entry(&e.at.file).or_insert_with(|| {
            let (shown, full, _) = place(&p.show(&e.at.file), 0);
            names.push((shown, full));
            names.len() - 1
        });
        at.insert(&e.path, (n, e.at.line));
    }
    json!({ "files": names, "at": at })
}

/// The file, and each place its `mermarch.json` could be.
fn nearby(file: &str) -> Vec<PathBuf> {
    let path = std::path::absolute(file).unwrap_or_else(|_| file.into());
    let configs = path.ancestors().skip(1).map(|d| d.join("mermarch.json")).collect::<Vec<_>>();
    std::iter::once(path).chain(configs).collect()
}

/// When a file was last written, and how long it is.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(p: &Path) -> Stamp {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

#[derive(Default)]
struct Watch {
    seen: BTreeMap<PathBuf, Stamp>,
    /// Something was written while it was being drawn.
    late: bool,
}

impl Watch {
    fn changed(&self) -> bool {
        self.late || self.seen.iter().any(|(p, s)| stamp(p) != *s)
    }
    fn set(&mut self, files: Vec<PathBuf>, started: SystemTime) {
        // A drawing that failed may not have reached all its files, so the ones
        // it used before are still worth watching.
        let old = std::mem::take(&mut self.seen);
        self.seen = files.into_iter().chain(old.into_keys()).map(|p| (stamp(&p), p)).map(|(s, p)| (p, s)).collect();
        self.late = self.seen.values().flatten().any(|s| s.0 >= started && s.0 <= SystemTime::now());
    }
}
