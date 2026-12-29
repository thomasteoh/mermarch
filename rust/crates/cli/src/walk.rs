//! Answers to "what feeds this?", "what does it touch?" and "why is it here?",
//! as JSON or as lines to read.

use crate::args::Options;
use crate::files::write;
use crate::names::target;
use crate::project::Project;
use crate::report::Report;
use mermarch_core::lineage::{self, Found};
use mermarch_core::{Id, Model, Target};
use serde_json::{Value, json};

type Said<'a, T> = &'a dyn Fn(&Model, &Target) -> T;

/// Answers a question about one element or column, as JSON or in words.
pub fn answer(p: &Project, o: &Options, id: &str, data: Said<Value>, words: Said<String>) -> Result<bool, String> {
    let c = p.compile();
    let mut report = Report::default();
    report.add(c.problems.clone());
    if !report.tell(p, o, "") {
        return Ok(false);
    }
    let t = target(&c.model, id)?;
    let out = if o.facts { format!("{}\n", data(&c.model, &t)) } else { words(&c.model, &t) };
    write(o.out.as_deref(), out.as_bytes()).map(|_| true)
}

/// What was asked about, by its id.
fn subject(m: &Model, t: &Target) -> Value {
    json!({ "id": t.path, "label": m[t.element].label.to_string(), "kind": m[t.element].kind })
}

/// What a walk found, as data.
fn found(m: &Model, list: &[Found]) -> Vec<Value> {
    list.iter()
        .map(|f| {
            let e = &m[f.element];
            let mut v = json!({ "id": e.path, "label": e.label.to_string(), "kind": e.kind, "steps": f.steps, "by": f.by, "next_to": f.next_to.path });
            if !f.columns.is_empty() {
                v["columns"] = f.columns.clone().into();
            }
            if !f.maybe.is_empty() {
                v["maybe"] = f.maybe.clone().into();
            }
            if f.coarse {
                v["coarse"] = true.into();
            }
            if !e.owner.is_empty() {
                v["owner"] = e.owner.clone().into();
            }
            if let Some(d) = because(m, f.element) {
                v["because"] = d.into();
            }
            v
        })
        .collect()
}

fn because(m: &Model, i: Id) -> Option<&str> {
    m.decisions.iter().find(|d| d.element == i).map(|d| d.because.as_str()).filter(|b| !b.is_empty())
}

/// The same for a reader, one line each.
pub fn told(m: &Model, list: &[Found]) -> String {
    let mut out = String::new();
    for f in list {
        let e = &m[f.element];
        let mut columns = if f.columns.is_empty() { String::new() } else { format!(" ({})", f.columns.join(", ")) };
        if !f.maybe.is_empty() {
            columns += &format!(", perhaps {}", f.maybe.join(", "));
        }
        let coarse = if f.coarse { ", coarse" } else { "" };
        let label = if *e.label == *e.path { String::new() } else { format!(" \"{}\"", e.label.split_whitespace().collect::<Vec<_>>().join(" ")) };
        out += &format!("{:>3}  {}{columns}  {}{label}, {} {}{coarse}\n", f.steps, e.path, e.kind, how(f.by), f.next_to.path);
        if let Some(b) = because(m, f.element) {
            out += &format!("     because {b}\n");
        }
    }
    out
}

/// How a step reads between two names.
fn how(by: &str) -> String {
    match by {
        "from" => "by `from`, next to".into(),
        "inside" => "inside".into(),
        _ => format!("by `{by}`, next to"),
    }
}

/// Everything that feeds an element or column, or that it feeds, nearest first.
pub fn trace(m: &Model, of: &Target, up: bool) -> Value {
    let t = lineage::trace(m, of, up);
    let mut v = subject(m, of);
    v["direction"] = if up { "up" } else { "down" }.into();
    v["found"] = found(m, &t.found).into();
    v["through"] = t.through.iter().map(|&i| m[i].path.as_str()).collect::<Vec<_>>().into();
    v
}

/// What a change to something could touch, and who to tell.
pub fn impact(m: &Model, of: &Target) -> Value {
    let i = lineage::impact(m, of);
    let mut v = subject(m, of);
    v["rests_on_it"] = found(m, &i.rests).into();
    v["found"] = found(m, &i.found).into();
    let owners = i.owners.iter().map(|(o, l)| json!({ "owner": o, "owns": l.iter().map(|&i| m[i].path.as_str()).collect::<Vec<_>>() }));
    v["owners"] = owners.collect::<Vec<_>>().into();
    v
}

/// The requirements, capabilities and decisions behind an element.
pub fn why(m: &Model, of: &Target) -> Value {
    let mut v = subject(m, of);
    v["found"] = found(m, &lineage::why(m, of.element).found).into();
    v
}
