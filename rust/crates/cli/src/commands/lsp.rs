//! A language server. Editors start it and talk to it over standard input and
//! output.

use super::{Command, Outcome};
use crate::args::Options;
use crate::files::{Unsaved, real, text_in};
use crate::format::format;
use crate::names::by_name;
use crate::outline::{Declared, Outline, Place, Sort, end, made_by, outline, shown};
use crate::project::{Project, Setting};
use crate::rpc::{self, Answer, Frame, INVALID, PARAMS, Server, UNKNOWN};
use crate::tokens::{Kind, Token, tokens};
use crate::words::{SETTINGS, Where, about_kind, about_relation, built_on, props};
use mermarch_core::kinds::{KINDS, RELATIONS};
use mermarch_core::{Compiled, Diagnostic, Severity};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const COMMAND: Command = Command { name: "lsp", takes: "", about: "run a language server for an editor", run };

fn run(o: &Options) -> Outcome {
    let mut s = Lsp { o: o.clone(), ..Default::default() };
    rpc::serve(&mut s, Frame::Length)?;
    if s.stage == Stage::Gone { Err("the editor left without saying it was done".into()) } else { Ok(true) }
}

#[derive(Default, PartialEq)]
enum Stage {
    #[default]
    New,
    Ready,
    /// The client asked it to stop, and will say when.
    Closing,
    Done,
    Gone,
}

struct Doc {
    path: PathBuf,
    text: String,
}

/// The protocol's number for a class, which kinds use. Only those have dots.
const CLASS: u32 = 7;

/// Problems by the document they're in, ready to send.
type Found = BTreeMap<String, Vec<Value>>;

#[derive(Default)]
struct Lsp {
    o: Options,
    stage: Stage,
    root: Option<PathBuf>,
    /// By address, as the editor wrote it.
    docs: BTreeMap<String, Doc>,
    told: BTreeSet<String>,
}

/// Files read for one question. The first is the one asked about.
struct Files {
    list: Vec<(PathBuf, String)>,
}

fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = &rest[rest.find('/')?..];
    let mut out = Vec::new();
    let b = rest.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(x), Some(y)) => {
                out.push(x * 16 + y);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    let s = String::from_utf8(out).ok()?;
    // `/C:/work` on Windows.
    let drive = s.as_bytes().get(2) == Some(&b':');
    Some(PathBuf::from(if drive { &s[1..] } else { &s }))
}

fn uri_of(path: &Path) -> String {
    let mut out = String::from("file://");
    let s = path.to_string_lossy().replace('\\', "/");
    // How Windows writes a path it has looked up.
    let s = s.strip_prefix("//?/").unwrap_or(&s);
    if !s.starts_with('/') {
        out.push('/');
    }
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

/// Core counts characters from 1. The protocol counts UTF-16 units from 0.
fn position(line: &str, row: u32, col: u32) -> Value {
    let units: usize = line.chars().take(col.max(1) as usize - 1).map(char::len_utf16).sum();
    json!({ "line": row.max(1) - 1, "character": units })
}

fn range(text: &[&str], line: u32, col: u32, len: u32) -> Value {
    let row = text.get(line.max(1) as usize - 1).copied().unwrap_or("");
    json!({ "start": position(row, line, col), "end": position(row, line, col + len) })
}

/// A place in the text from one in the protocol, as a line, a column and a
/// position in bytes.
fn cursor(text: &str, p: &Value) -> Option<(u32, u32, usize)> {
    let (row, units) = (p["line"].as_u64()? as usize, p["character"].as_u64()? as usize);
    let mut from = 0;
    for _ in 0..row {
        from += text[from..].find('\n')? + 1;
    }
    let (mut seen, mut col, mut at) = (0, 1, from);
    for c in text[from..].chars().take_while(|c| *c != '\n') {
        if seen >= units {
            break;
        }
        (seen, col, at) = (seen + c.len_utf16(), col + 1, at + c.len_utf8());
    }
    Some((row as u32 + 1, col, at))
}

/// What a declared thing is, in a word.
fn sort_word(d: &Declared) -> &str {
    if d.kind.is_empty() { "element" } else { &d.kind }
}

/// The file, what sort of name it is, its path and where it's written.
type Renamed = (PathBuf, Sort, Vec<String>, Place);

impl Lsp {
    fn doc(&self, params: &Value) -> Result<&Doc, (i64, String)> {
        let uri = params["textDocument"]["uri"].as_str().ok_or((PARAMS, "this needs a document".to_string()))?;
        self.docs.get(uri).ok_or_else(|| (PARAMS, format!("`{uri}` isn't open")))
    }

    fn unsaved(&self) -> Unsaved {
        Arc::new(self.docs.values().map(|d| (real(&d.path), d.text.clone())).collect())
    }

    fn project(&self, path: &Path, unsaved: Unsaved) -> Result<Project, String> {
        Project::open_in(&path.to_string_lossy(), &self.o, Setting { within: None, unsaved })
    }

    /// What's in a file under this folder. An editor asks before anyone has
    /// looked at the file, so an include can't reach anything else.
    fn text(&self, folder: &Path, path: &Path) -> Option<String> {
        let path = real(path);
        let open = self.docs.values().find(|d| real(&d.path) == path).map(|d| d.text.clone());
        open.or_else(|| text_in(folder, &path))
    }

    /// A file and all it includes, with the names they declare and use.
    fn outline(&self, path: &Path) -> (Outline, Files) {
        let top = real(path);
        let folder = top.parent().map(PathBuf::from).unwrap_or_default();
        let text = self.text(&folder, &top).unwrap_or_default();
        let mut files = Files { list: vec![(top, text)] };
        // Files are read before their names, so nothing borrows from the list
        // while it grows.
        let mut at = 0;
        while at < files.list.len() && files.list.len() < 1000 {
            let (dir, t) = (files.list[at].0.parent().map(PathBuf::from).unwrap_or_default(), files.list[at].1.clone());
            for path in includes(&t) {
                let full = real(&dir.join(path));
                if !files.list.iter().any(|f| f.0 == full)
                    && let Some(text) = self.text(&folder, &full)
                {
                    files.list.push((full, text));
                }
            }
            at += 1;
        }
        let find = |from: usize, path: &str| {
            let full = real(&files.list.get(from)?.0.parent()?.join(path));
            files.list.iter().position(|f| f.0 == full).map(|n| (n, files.list[n].1.as_str()))
        };
        let out = outline(0, &files.list[0].1, &mut { find });
        (out, files)
    }

    /// Checks every open document, as one can include another.
    fn check(&mut self) -> Vec<Value> {
        let unsaved = self.unsaved();
        let mut done: Vec<(PathBuf, BTreeSet<PathBuf>, Found)> = Vec::new();
        for (uri, d) in &self.docs {
            let (mut found, mut read) = (Found::from([(uri.clone(), vec![])]), BTreeSet::new());
            match self.project(&d.path, unsaved.clone()) {
                Err(e) => found.entry(uri.clone()).or_default().push(json!({ "range": range(&[], 1, 1, 0), "severity": 1, "source": "mermarch", "message": e })),
                Ok(p) => {
                    let list = self.problems(&p);
                    read = p.read().iter().map(|f| real(f)).collect();
                    let mut texts: BTreeMap<PathBuf, (String, String)> = BTreeMap::from([(real(&d.path), (uri.clone(), d.text.clone()))]);
                    for x in p.told(list) {
                        let file = real(Path::new(&*x.at.file));
                        let (uri, text) = texts.entry(file.clone()).or_insert_with(|| {
                            let open = self.docs.iter().find(|o| real(&o.1.path) == file).map(|o| o.0.clone());
                            (open.unwrap_or_else(|| uri_of(&file)), self.text(file.parent().unwrap_or(&file), &file).unwrap_or_default())
                        });
                        found.entry(uri.clone()).or_default().push(told(&x, text));
                    }
                }
            }
            done.push((real(&d.path), read, found));
        }
        let mut all = Found::new();
        for (i, (path, _, found)) in done.iter().enumerate() {
            // A file that another one includes means nothing alone.
            let part = done.iter().enumerate().any(|(j, o)| j != i && o.1.contains(path) && !done[i].1.contains(&o.0));
            for (uri, list) in found {
                let to = all.entry(uri.clone()).or_default();
                to.extend(list.iter().filter(|_| !part).cloned());
                to.dedup();
            }
        }
        // A document whose problems have gone needs to hear so.
        for uri in std::mem::take(&mut self.told) {
            all.entry(uri).or_default();
        }
        self.told = all.iter().filter(|a| !a.1.is_empty()).map(|a| a.0.clone()).collect();
        all.into_iter().map(|(uri, list)| json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": uri, "diagnostics": list } })).collect()
    }

    fn problems(&self, p: &Project) -> Vec<Diagnostic> {
        let c = p.compile();
        let mut list = c.problems.clone();
        let errors = |l: &[Diagnostic]| l.iter().filter(|d| d.severity == Severity::Error).count();
        // A theme is a file of settings. Read as a drawing it's full of faults.
        if errors(&list) > 0 && c.model[mermarch_core::ROOT].is_leaf() {
            let theme = p.as_theme();
            if errors(&theme) < errors(&list) {
                return theme;
            }
        }
        if !c.failed() {
            list.extend(mermarch_core::meaning::review(&c.model));
            list.extend(p.theme(&c.model).err().unwrap_or_default());
            for x in p.others(&c) {
                if !list.contains(&x) {
                    list.push(x);
                }
            }
        }
        list
    }

    fn complete(&self, params: &Value) -> Answer {
        let d = self.doc(params)?;
        let Some((line, col, at)) = cursor(&d.text, &params["position"]) else { return Ok(json!([])) };
        let head = &d.text[..at];
        let all = tokens(head);
        let mut before = &all[..];
        // The word being typed isn't part of what comes before it.
        let mut from = col;
        if let Some(t) = before.last().filter(|t| t.line == line && t.col + t.len() == col) {
            match t.kind {
                Kind::Word => (before, from) = (&before[..before.len() - 1], t.col),
                Kind::Comment => return Ok(json!([])),
                Kind::Text if !t.closed() || head.ends_with('"') => return Ok(json!([])),
                _ => {}
            }
        } else if before.last().is_some_and(|t| t.line == line && (t.kind == Kind::Comment || !t.closed())) {
            return Ok(json!([]));
        }
        let start = before.iter().rposition(|t| matches!(t.kind, Kind::Line | Kind::End) || t.is("{") || t.is("}")).map_or(0, |i| i + 1);
        let q = &before[start..];
        let (scope, place) = end(&d.text[..start_of(&d.text, before.get(start), at)]);
        let (names, _) = self.outline(&d.path);

        let mut out: Vec<Value> = Vec::new();
        let mut add = |label: &str, kind: u32, detail: &str, from: u32| {
            let row = d.text.lines().nth(line as usize - 1).unwrap_or("");
            let range = json!({ "start": position(row, line, from), "end": position(row, line, col) });
            out.push(json!({ "label": label, "kind": kind, "detail": detail, "filterText": label, "textEdit": { "range": range, "newText": if kind == CLASS { label.into() } else { written(label) } } }));
        };
        let elements = |add: &mut dyn FnMut(&str, u32, &str, u32), to: &[String], out: bool| {
            let mut seen = BTreeSet::new();
            for n in (if out { 0 } else { to.len() }..=to.len()).rev() {
                for (name, d) in names.inside(&to[..n]) {
                    if seen.insert(name.clone()) {
                        let about = if d.label.is_empty() { sort_word(d).to_string() } else { format!("{}, {}", d.label, sort_word(d)) };
                        add(&name, 6, &about, from);
                    }
                }
            }
        };
        let of = |sort: Sort| names.declared.iter().filter(move |d| d.sort == sort);
        let first = q.first().filter(|t| t.kind == Kind::Word).map_or("", |t| t.text);
        let last = q.last();
        let sign = |t: Option<&Token>, s: &[&str]| t.is_some_and(|t| t.kind == Kind::Sign && s.contains(&t.text));
        let equals = q.iter().position(|t| t.is("="));

        let kinds = |add: &mut dyn FnMut(&str, u32, &str, u32), from: u32| {
            KINDS.iter().for_each(|k| add(k.name, CLASS, &about_kind(k.name).unwrap_or_default(), from));
            of(Sort::Kind).for_each(|k| add(&k.path[0], CLASS, &k.label, from));
        };
        let own = names.find(Sort::Element, &scope).next().map(|d| d.kind.clone()).unwrap_or_default();
        let draws = matches!(place, Where::Top | Where::Element | Where::View);
        // The names a word can be followed by.
        let takes = match (first, place) {
            ("only" | "focus" | "row" | "column" | "without" | "extend" | "why" | "trace", _) if draws => &[Sort::Element][..],
            ("moved", Where::Top) if q.iter().any(|t| t.text == "to") => &[Sort::Element],
            ("waive", Where::Top) if q.iter().any(|t| t.text == "on") => &[Sort::Element],
            ("waive", Where::Top) if q.len() == 1 => &[Sort::Rule],
            ("addresses", Where::Element) | ("from", Where::Column) => &[Sort::Element],
            ("evidence", Where::Control) => &[Sort::Rule, Sort::Element],
            ("choose" | "over", Where::Element) => &[Sort::Pattern],
            ("use", _) if draws => &[Sort::Environment],
            ("follow", _) if draws => &[Sort::Trace],
            ("class", Where::Element | Where::Column) | ("masks", Where::Column) => &[Sort::Class],
            ("ref", Where::Element) => &[Sort::Source],
            ("style", Where::Element) => &[Sort::Style],
            ("means", Where::Element | Where::Column) => &[Sort::Term],
            ("grain", Where::Element) => &[Sort::Column],
            _ => &[],
        };
        let next = q.len() == 1 || sign(last, &[",", "["]) || last.is_some_and(|t| t.kind == Kind::Word && matches!(t.text, "to" | "on"));
        // Where a kind is written, which can have dots in it.
        let kind_from = q.iter().rposition(|t| !(t.kind == Kind::Word || t.is("."))).map_or(0, |i| i + 1);
        let kind_from = q[kind_from..].iter().rposition(|t| t.kind == Kind::Word && matches!(t.text, "every" | "is")).map_or(kind_from, |i| kind_from + i + 1);
        let tests = matches!(first, "for" | "if" | "needs") && q[kind_from..].last().is_none_or(|t| t.is(".")) && kind_from > 0 && matches!(q[kind_from - 1].text, "every" | "is");
        let builds = first == "kind" && place == Where::Top && kind_from > 0 && q[kind_from - 1].is(":");

        if first == "entity" && place == Where::Top && sign(last, &[":"]) {
            of(Sort::Entity).for_each(|x| add(&x.path[0], 18, &x.label, from));
        } else if sign(last, &["-[", "<-["]) {
            RELATIONS.iter().filter(|r| !matches!(r.name, "" | "addresses")).for_each(|r| add(r.name, 14, &about_relation(r.name).unwrap_or_default(), from));
        } else if let (Some(e), true) = (equals, first != "let") {
            // `azure.key` replaces the whole of the kind so far.
            let kind = &q[e + 1..];
            if kind.iter().all(|t| t.kind == Kind::Word || t.is(".")) && kind.last().is_none_or(|t| t.is(".")) {
                let from = kind.first().map_or(from, |t| t.col);
                kinds(&mut add, from);
                of(Sort::Module).for_each(|k| add(&k.path[0], CLASS, &k.label, from));
            }
        } else if tests || builds {
            if q[kind_from..].last().is_none_or(|t| t.is(".")) {
                kinds(&mut add, q.get(kind_from).map_or(from, |t| t.col));
                if q.last().is_some_and(|t| t.text == "every") {
                    [("column", "Each column of every element"), ("entity", "Each thing the business counts")].iter().for_each(|w| add(w.0, 14, w.1, from));
                }
            }
        } else if matches!(first, "for" | "if" | "needs") && last.is_some_and(|t| t.text == "has") {
            of(Sort::Class).for_each(|x| add(&x.path[0], 18, &x.label, from));
        } else if q.get(1).is_some_and(|t| t.is(":")) && sign(last, &["->"]) {
            of(Sort::Entity).for_each(|x| add(&x.path[0], 18, &x.label, from));
        } else if sign(last, &["."]) {
            let word_from = from;
            let from = q.iter().rposition(|t| !(t.is(".") || t.is("[") || t.is("]") || t.name().is_some())).map_or(0, |i| i + 1);
            let mut deep = 0;
            let mut path: Vec<String> = vec![];
            for (i, t) in q[from..].iter().enumerate() {
                deep += i32::from(t.is("[")) - i32::from(t.is("]"));
                // A name with no dot before it starts another path.
                if let (0, Some(n)) = (deep, t.name()) {
                    if i > 0 && !q[from + i - 1].is(".") {
                        path.clear();
                    }
                    path.push(n);
                }
            }
            let columns = matches!((first, place), ("from", Where::Column) | ("waive", Where::Top));
            let whole = (0..=scope.len()).rev().map(|n| [&scope[..n], &path].concat()).find(|p| !names.inside(p).is_empty() || (columns && names.columns(p).next().is_some()));
            if let Some(p) = whole {
                elements(&mut add, &p, false);
                names.columns(&p).filter(|_| columns).for_each(|c| add(&c.path[p.len()], 5, &c.kind, word_from));
            }
        } else if sign(last, &["->", "<-", "<->", "--", "]->"]) {
            elements(&mut add, &scope, true);
            of(Sort::Entity).for_each(|x| add(&x.path[0], 18, &x.label, from));
        } else if !takes.is_empty() {
            // The one place a word follows a name, and not another name.
            if first == "trace" && q.len() > 1 {
                ["up", "down"].iter().for_each(|w| add(w, 12, "", from));
            } else if first == "waive" && q.len() == 2 {
                add("on", 14, "", from);
            } else if first == "moved" && q.len() == 2 {
                add("to", 14, "", from);
            } else if next || matches!(first, "only" | "without") {
                for sort in takes {
                    match sort {
                        Sort::Element => elements(&mut add, &scope, true),
                        Sort::Column => names.columns(&scope).for_each(|c| add(&c.path[scope.len()], 5, &c.kind, from)),
                        _ => of(*sort).for_each(|x| add(&x.path[0], 18, &x.label, from)),
                    }
                }
            }
        } else if q.is_empty() {
            for s in SETTINGS.iter().filter(|s| s.fits(place)) {
                add(s.name, 10, s.about, from);
            }
            if place == Where::Element {
                if built_on(&names, &own, "decision") {
                    SETTINGS.iter().filter(|s| s.place == Where::Decision).for_each(|s| add(s.name, 10, s.about, from));
                }
                if scope.len() == 1 && own.is_empty() && scope[0] == made_by(&shown(&scope))[0] {
                    add("given", 10, "Something the module needs from whoever uses it, such as `given days: number { default 30 }`", from);
                }
                props(&names, &own).iter().for_each(|p| add(&p.name, 10, &p.about, from));
            }
            if matches!(place, Where::Top | Where::Element | Where::Trace) {
                elements(&mut add, &scope, true);
            }
        } else if q.len() == 1 || sign(last, &[","]) || (q.len() > 1 && SETTINGS.iter().any(|s| s.name == first)) {
            let prop = props(&names, &own).into_iter().find(|p| place == Where::Element && p.name == first);
            if let Some(s) = SETTINGS.iter().find(|s| s.name == first && s.fits(place)) {
                s.takes.iter().for_each(|w| add(w, 12, "", from));
            } else if let Some(p) = prop {
                p.takes.iter().for_each(|w| add(w, 12, "", from));
                if p.about.starts_with("element") {
                    elements(&mut add, &scope[..scope.len() - 1], true);
                }
            }
        }
        Ok(json!(out))
    }

    fn hover(&self, params: &Value) -> Answer {
        let d = self.doc(params)?;
        let Some((line, col, _)) = cursor(&d.text, &params["position"]) else { return Ok(Value::Null) };
        let all = tokens(&d.text);
        let Some(i) = all.iter().position(|t| t.line == line && t.col <= col && col <= t.col + t.len() && matches!(t.kind, Kind::Word | Kind::Text)) else {
            return Ok(Value::Null);
        };
        let (names, _) = self.outline(&d.path);
        let about = match names.at(0, line, col) {
            Some((sort @ (Sort::Kind | Sort::Module), path, _)) => {
                let own = names.find(sort, &path).next().map(|k| {
                    let label = if k.label.is_empty() { String::new() } else { format!("\n\n{}", plain(&k.label)) };
                    let on = if matches!(k.kind.as_str(), "kind" | "module") { k.kind.clone() } else { format!("kind, built on `{}`", k.kind) };
                    format!("**{}**, {on}{label}", path[0])
                });
                own.or_else(|| about_kind(&path[0]).map(|a| format!("**{}**\n\n{a}", path[0]))).map(|mut a| {
                    let list = props(&names, &path[0]);
                    if !list.is_empty() {
                        a += "\n";
                    }
                    list.iter().for_each(|p| a += &format!("\n- `{}`: {}", p.name, plain(&p.about)));
                    a
                })
            }
            Some((Sort::Element, path, _)) => {
                let found = self.project(&d.path, self.unsaved()).ok().map(|p| p.compile());
                found.and_then(|c| describe(&c, &path)).or_else(|| names.find(Sort::Element, &path).next().map(|e| format!("**{}**\n\n{}", shown(&e.path), sort_word(e))))
            }
            Some((sort, path, _)) => names.find(sort, &path).next().map(|x| {
                let label = if x.label.is_empty() { String::new() } else { format!("\n\n{}", plain(&x.label)) };
                format!("**{}**, {}{label}", plain(&shown(&x.path)), x.kind)
            }),
            None => {
                let relation = i > 0 && (all[i - 1].is("-[") || all[i - 1].is("<-["));
                let word = all[i].text;
                let first = i == 0 || matches!(all[i - 1].kind, Kind::Line | Kind::End) || all[i - 1].is("{");
                if relation {
                    about_relation(word).map(|a| format!("**{word}**\n\n{a}"))
                } else if first {
                    let from = start_of(&d.text, Some(&all[i]), d.text.len());
                    let (scope, place) = end(&d.text[..from]);
                    let own = names.find(Sort::Element, &scope).next().map(|e| e.kind.clone()).unwrap_or_default();
                    let decides = place == Where::Element && built_on(&names, &own, "decision");
                    let s = SETTINGS.iter().find(|s| s.name == word && (s.fits(place) || (decides && s.place == Where::Decision)));
                    let one = |takes: &[&str]| if takes.is_empty() { String::new() } else { format!("\n\nOne of {}", takes.join(", ")) };
                    let prop = || {
                        props(&names, &own)
                            .into_iter()
                            .find(|p| place == Where::Element && p.name == word)
                            .map(|p| format!("**{word}**, property of `{own}`\n\n{}", plain(&p.about)))
                    };
                    s.map(|s| format!("**{word}**\n\n{}{}", s.about, one(s.takes))).or_else(prop)
                } else {
                    None
                }
            }
        };
        let text: Vec<&str> = d.text.lines().collect();
        Ok(about.map_or(Value::Null, |a| json!({ "contents": { "kind": "markdown", "value": a }, "range": range(&text, line, all[i].col, all[i].len()) })))
    }

    fn definition(&self, params: &Value) -> Answer {
        let d = self.doc(params)?;
        let Some((line, col, _)) = cursor(&d.text, &params["position"]) else { return Ok(Value::Null) };
        let (names, files) = self.outline(&d.path);
        if let Some((sort, path, _)) = names.at(0, line, col) {
            let mut places: Vec<Place> = names.find(sort, &path).map(|x| x.at).collect();
            if places.is_empty() && sort == Sort::Element {
                // An arrow made it, so the first use is all there is.
                places.extend(names.words(sort, &path).first());
            }
            return Ok(json!(places.iter().map(|p| self.location(&files, p)).collect::<Vec<_>>()));
        }
        // The name of an included file opens it.
        let all = tokens(&d.text);
        let i = all.iter().position(|t| t.kind == Kind::Text && t.line == line && t.col <= col && col <= t.col + t.len());
        if let Some(i) = i.filter(|&i| i > 0 && all[i - 1].text == "include") {
            let full = real(&d.path.parent().unwrap_or(Path::new("")).join(all[i].name().unwrap_or_default()));
            if files.list.iter().any(|f| f.0 == full) {
                return Ok(json!([{ "uri": self.uri(&full), "range": range(&[], 1, 1, 0) }]));
            }
        }
        Ok(json!([]))
    }

    fn uri(&self, path: &Path) -> String {
        self.docs.iter().find(|d| real(&d.1.path) == path).map_or_else(|| uri_of(path), |d| d.0.clone())
    }

    fn location(&self, files: &Files, p: &Place) -> Value {
        let (path, text) = &files.list[p.file];
        json!({ "uri": self.uri(path), "range": range(&text.lines().collect::<Vec<_>>(), p.line, p.col, p.len) })
    }

    /// The name under the cursor, when it's one that can change.
    fn renamed(&self, params: &Value) -> Result<Renamed, (i64, String)> {
        let d = self.doc(params)?;
        let at = cursor(&d.text, &params["position"]).ok_or((PARAMS, "there's nothing there to rename".to_string()))?;
        let (names, _) = self.outline(&d.path);
        let (sort, path, place) = names.at(0, at.0, at.1).ok_or((PARAMS, "there's no name there to rename".to_string()))?;
        match sort {
            Sort::Value => Err((PARAMS, "a `let` or `for` name can also be inside text, so change it by hand".into())),
            Sort::Column => Err((PARAMS, "a column can also be inside a formula, so change it by hand".into())),
            Sort::Kind if names.find(sort, &path).next().is_none() => Err((PARAMS, format!("`{}` is one of the language's own kinds", path[0]))),
            _ => Ok((d.path.clone(), sort, path, place)),
        }
    }

    fn rename(&self, params: &Value) -> Answer {
        let (file, sort, path, _) = self.renamed(params)?;
        let new = params["newName"].as_str().unwrap_or("").trim();
        if new.is_empty() || new.contains(['\n', '\r', '{', '}', '[', ']']) {
            return Err((PARAMS, "a name needs some text on one line, without brackets".into()));
        }
        let word = |s: &str| matches!(tokens(s)[..], [t] if t.kind == Kind::Word);
        let fits = match sort {
            Sort::Element | Sort::Term | Sort::Entity | Sort::Source | Sort::Style | Sort::Class | Sort::Control => true,
            Sort::Kind | Sort::Module => new.split('.').all(word),
            _ => word(new),
        };
        if !fits {
            return Err((PARAMS, format!("`{new}` can't be the name of this, use letters, numbers and `_`")));
        }
        // Whatever includes this file may use the name too.
        let mut roots = self.includers(&file);
        roots.insert(real(&file));
        let mut places: BTreeSet<(PathBuf, Place)> = BTreeSet::new();
        for root in &roots {
            let (names, files) = self.outline(root);
            let path = if *root == real(&file) {
                path.clone()
            } else {
                // It may sit deeper there, inside whatever includes it.
                let here = files.list.iter().position(|f| f.0 == real(&file));
                let at = cursor(&self.doc(params)?.text, &params["position"]).unwrap_or_default();
                match here.and_then(|h| names.at(h, at.0, at.1)) {
                    Some((s, p, _)) if s == sort => p,
                    _ => continue,
                }
            };
            let mut to = path.clone();
            to.pop();
            to.push(new.into());
            if to != path && (names.find(sort, &to).next().is_some() || !names.words(sort, &to).is_empty()) {
                return Err((PARAMS, format!("there's already something called `{}`", shown(&to))));
            }
            places.extend(names.words(sort, &path).into_iter().map(|p| (files.list[p.file].0.clone(), Place { file: 0, ..p })));
        }
        let mut edits: BTreeMap<PathBuf, Vec<Place>> = BTreeMap::new();
        places.into_iter().for_each(|(f, p)| edits.entry(f).or_default().push(p));

        // Tried first on a copy, so a rename never breaks a drawing.
        let mut after: BTreeMap<PathBuf, String> = (*self.unsaved()).clone();
        let mut out = serde_json::Map::new();
        for (path, list) in &edits {
            let text = self.text(path.parent().unwrap_or(path), path).unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            let mut changes = Vec::new();
            let mut done: Vec<String> = text.split('\n').map(String::from).collect();
            for p in list.iter().rev() {
                let row = &mut done[p.line as usize - 1];
                let byte = |n: u32| row.char_indices().nth(n as usize - 1).map_or(row.len(), |c| c.0);
                let (a, b) = (byte(p.col), byte(p.col + p.len));
                // A mark in a label is plain text already.
                let word = if row[..a].ends_with("[^") || matches!(sort, Sort::Kind | Sort::Module) { new.to_string() } else { written(new) };
                row.replace_range(a..b, &word);
                changes.push(json!({ "range": range(&lines, p.line, p.col, p.len), "newText": word }));
            }
            after.insert(path.clone(), done.join("\n"));
            out.insert(self.uri(path), json!(changes));
        }
        let after = Arc::new(after);
        for root in &roots {
            let shape = |u: Unsaved| {
                self.project(root, u).ok().map(|p| p.compile()).map(|c| {
                    let errors = c.problems.iter().filter(|p| p.severity == Severity::Error).count();
                    (c.model.elements.len(), c.model.edges.len(), errors)
                })
            };
            let (was, is) = (shape(self.unsaved()), shape(after.clone()));
            if was != is {
                return Err((PARAMS, format!("calling this `{new}` would change what the drawing means, so pick another name")));
            }
        }
        Ok(json!({ "changes": out }))
    }

    /// Files in the same project that include this one, however far away.
    fn includers(&self, file: &Path) -> BTreeSet<PathBuf> {
        let mut texts: BTreeMap<PathBuf, String> = self.docs.values().map(|d| (real(&d.path), d.text.clone())).collect();
        let root = self.root.clone().or_else(|| file.parent().map(PathBuf::from));
        let (mut todo, mut seen) = (root.into_iter().collect::<Vec<_>>(), 0);
        while let Some(dir) = todo.pop() {
            for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                seen += 1;
                if seen > 20_000 || texts.len() > 2000 {
                    break;
                }
                let (path, hidden) = (f.path(), f.file_name().to_string_lossy().starts_with('.'));
                if f.file_type().is_ok_and(|t| t.is_dir()) && !hidden && !["node_modules", "target"].contains(&&*f.file_name().to_string_lossy()) {
                    todo.push(path);
                } else if path.extension().is_some_and(|e| e == "mermarch")
                    && f.metadata().is_ok_and(|m| m.len() < 4 << 20)
                    && let Ok(t) = std::fs::read_to_string(&path)
                {
                    texts.entry(real(&path)).or_insert(t);
                }
            }
        }
        let mut by: BTreeMap<PathBuf, Vec<&PathBuf>> = BTreeMap::new();
        for (path, t) in &texts {
            for i in includes(t) {
                by.entry(real(&path.parent().unwrap_or(Path::new("")).join(i))).or_default().push(path);
            }
        }
        let (mut out, mut todo) = (BTreeSet::new(), vec![real(file)]);
        while let Some(f) = todo.pop() {
            for p in by.get(&f).into_iter().flatten() {
                if out.insert((*p).clone()) {
                    todo.push((*p).clone());
                }
            }
        }
        out
    }

    fn symbols(&self, params: &Value) -> Answer {
        let d = self.doc(params)?;
        let names = outline(0, &d.text, &mut |_, _| None);
        let text: Vec<&str> = d.text.lines().collect();
        let mut inside: BTreeMap<&[String], Vec<&Declared>> = BTreeMap::new();
        let modules: Vec<(&Declared, Vec<String>)> = names.declared.iter().filter(|d| d.sort == Sort::Module).map(|d| (d, made_by(&d.path[0]))).collect();
        let known: BTreeSet<&[String]> = names.declared.iter().filter(|d| d.sort == Sort::Element).map(|d| &d.path[..]).chain(modules.iter().map(|m| &m.1[..])).collect();
        for x in &names.declared {
            let mut to = &x.path[..x.path.len() - 1];
            if !matches!(x.sort, Sort::Element | Sort::Column) || !known.contains(to) {
                to = &[];
            }
            inside.entry(to).or_default().push(x);
        }
        fn tree(at: &[String], inside: &mut BTreeMap<&[String], Vec<&Declared>>, text: &[&str]) -> Vec<Value> {
            // Taken out, so two elements with one name can't show it twice.
            let list = inside.remove(at).unwrap_or_default();
            list.into_iter()
                .map(|x| {
                    let row = |n: u32| text.get(n as usize - 1).copied().unwrap_or("");
                    let end = x.end.max(x.at.line);
                    let whole = json!({ "start": position(row(x.at.line), x.at.line, x.at.col), "end": position(row(end), end, row(end).chars().count() as u32 + 1) });
                    let kids = match x.sort {
                        Sort::Element => tree(&x.path, inside, text),
                        Sort::Module => tree(&made_by(&x.path[0]), inside, text),
                        _ => vec![],
                    };
                    let kind = match x.sort {
                        Sort::Element if kids.is_empty() => 19, // object
                        Sort::Element => 3,                     // namespace
                        Sort::Kind | Sort::Module => 5,         // class
                        Sort::Column => 8,                      // field
                        Sort::Value => 13,                      // variable
                        _ => 14,                                // constant
                    };
                    let detail = if x.label.is_empty() { sort_word(x).to_string() } else { format!("{} ({})", x.label, sort_word(x)) };
                    json!({ "name": x.path.last(), "detail": detail, "kind": kind, "range": whole, "selectionRange": range(text, x.at.line, x.at.col, x.at.len), "children": kids })
                })
                .collect()
        }
        Ok(json!(tree(&[], &mut inside, &text)))
    }

    fn tidy(&self, params: &Value) -> Answer {
        let d = self.doc(params)?;
        let done = format(&d.text).map_err(|(line, why)| (PARAMS, format!("line {line}: {why}")))?;
        if done == d.text {
            return Ok(json!([]));
        }
        let lines = d.text.split('\n').count();
        Ok(json!([{ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": lines, "character": 0 } }, "newText": done }]))
    }
}

fn includes(text: &str) -> Vec<String> {
    let t = tokens(text);
    t.windows(2).filter(|w| w[0].text == "include" && w[1].kind == Kind::Text).filter_map(|w| w[1].name()).collect()
}

/// Where a token starts in the text, in bytes.
fn start_of(text: &str, t: Option<&Token>, or: usize) -> usize {
    // Tokens are slices of the text, so the distance between them is exact.
    t.map_or(or, |t| (t.text.as_ptr() as usize).saturating_sub(text.as_ptr() as usize).min(text.len()))
}

/// A name as source, with quotes when it isn't a plain word.
fn written(name: &str) -> String {
    let word = matches!(tokens(name)[..], [t] if t.kind == Kind::Word && t.text == name);
    if word { name.into() } else { format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")) }
}

/// Text from a file, kept from acting as Markdown.
fn plain(s: &str) -> String {
    s.chars().flat_map(|c| if "\\`*_[]<>!#".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

fn told(d: &Diagnostic, text: &str) -> Value {
    let lines: Vec<&str> = text.lines().collect();
    let message = d.suggest.as_ref().map_or(d.message.clone(), |s| format!("{}, did you mean `{s}`?", d.message));
    json!({
        "range": range(&lines, d.at.line, d.at.col, d.at.len.max(1)), "severity": if d.severity == Severity::Error { 1 } else { 2 },
        "code": d.code, "source": "mermarch", "message": message,
    })
}

fn describe(c: &Compiled, path: &[String]) -> Option<String> {
    let m = &c.model;
    let all = by_name(m);
    let ids = all.get(path)?;
    let e = &m[*ids.first()?];
    let mut out = format!("**{}**, {}\n", plain(&e.label), e.kind);
    let facts = [
        ("", e.under().to_string()),
        ("Name: ", e.meta.clone()),
        ("Layer: ", e.layer.clone()),
        ("Domain: ", e.domain.clone()),
        ("Owner: ", e.owner.clone()),
        ("Means: ", e.term.clone()),
    ];
    for (k, v) in facts.iter().filter(|f| !f.1.is_empty()) {
        out += &format!("\n{k}{}\n", plain(v));
    }
    if ids.len() > 1 {
        out += &format!("\nA loop makes {} of these\n", ids.len());
    }
    let (from, to) = m.edges.iter().fold((0, 0), |n, e| (n.0 + usize::from(ids.contains(&e.to)), n.1 + usize::from(ids.contains(&e.from))));
    out += &format!("\n{from} connections in, {to} out");
    Some(out)
}

impl Server for Lsp {
    fn request(&mut self, method: &str, params: &Value) -> Answer {
        if self.stage == Stage::New && method != "initialize" {
            return Err((-32002, "send `initialize` first".into()));
        }
        if self.stage == Stage::Closing {
            return Err((INVALID, "this server is shutting down".into()));
        }
        match method {
            "initialize" => {
                self.stage = Stage::Ready;
                let folder = params["workspaceFolders"][0]["uri"].as_str().or(params["rootUri"].as_str());
                self.root = folder.and_then(path_of);
                Ok(json!({
                    "serverInfo": { "name": "mermarch", "version": env!("CARGO_PKG_VERSION") },
                    "capabilities": {
                        "positionEncoding": "utf-16",
                        "textDocumentSync": { "openClose": true, "change": 1, "save": true },
                        "completionProvider": { "triggerCharacters": [".", "[", ">", "=", " "] },
                        "hoverProvider": true, "definitionProvider": true, "documentSymbolProvider": true, "documentFormattingProvider": true,
                        "renameProvider": { "prepareProvider": true },
                    },
                }))
            }
            "shutdown" => {
                self.stage = Stage::Closing;
                Ok(Value::Null)
            }
            "textDocument/completion" => self.complete(params),
            "textDocument/hover" => self.hover(params),
            "textDocument/definition" => self.definition(params),
            "textDocument/documentSymbol" => self.symbols(params),
            "textDocument/formatting" => self.tidy(params),
            "textDocument/rename" => self.rename(params),
            "textDocument/prepareRename" => {
                let (.., place) = self.renamed(params)?;
                let text: Vec<&str> = self.doc(params)?.text.lines().collect();
                Ok(range(&text, place.line, place.col, place.len))
            }
            _ => Err((UNKNOWN, format!("this server has no `{method}`"))),
        }
    }

    fn notice(&mut self, method: &str, params: &Value) -> Vec<Value> {
        if method == "exit" {
            self.stage = if self.stage == Stage::Closing { Stage::Done } else { Stage::Gone };
            return vec![];
        }
        let Some(uri) = params["textDocument"]["uri"].as_str().filter(|_| self.stage == Stage::Ready).map(String::from) else { return vec![] };
        match method {
            "textDocument/didOpen" | "textDocument/didChange" => {
                let text = if method.ends_with("Open") {
                    &params["textDocument"]["text"]
                } else {
                    &params["contentChanges"].as_array().and_then(|c| c.last()).unwrap_or(&Value::Null)["text"]
                };
                let Some(text) = text.as_str() else { return vec![] };
                // One with no file yet reads its includes from the project.
                let path = path_of(&uri).unwrap_or_else(|| self.root.clone().unwrap_or_default().join("untitled.mermarch"));
                self.docs.insert(uri, Doc { path, text: text.into() });
            }
            "textDocument/didClose" => {
                self.docs.remove(&uri);
                self.told.insert(uri);
            }
            "textDocument/didSave" => {}
            _ => return vec![],
        }
        self.check()
    }

    fn over(&self) -> bool {
        matches!(self.stage, Stage::Done | Stage::Gone)
    }
}
