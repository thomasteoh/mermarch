use super::{Command, Outcome};
use crate::args::Options;
use crate::files::write;
use crate::names::element;
use crate::project::Project;
use crate::report::Report;
use mermarch_core::access::{Reader, readers};
use mermarch_core::{Id, Model};
use serde_json::{Value, json};

pub const COMMAND: Command = Command { name: "access", takes: "FILE ELEMENT", about: "say who can read an element, and through which role", run };

fn run(o: &Options) -> Outcome {
    let [file, name] = &o.files[..] else {
        return Err("`access` takes a file and an element, such as `mermarch access FILE gold.sales`".into());
    };
    let p = Project::open(file, o)?;
    let c = p.compile();
    let mut report = Report::default();
    report.add(c.problems.clone());
    if !report.tell(&p, o, "access") {
        return Ok(false);
    }
    let (m, id) = (&c.model, element(&c.model, name)?);
    let all = readers(m, id)?;
    let at = |r: &Reader| format!("{}:{}", p.show(&r.at.file), r.at.line);
    let text = match o.facts.then_some("json").or(o.format.as_deref()) {
        Some("json") => {
            let list: Vec<Value> = all
                .iter()
                .map(|r| {
                    let through: Vec<&str> = r.through.iter().map(|i| m[*i].path.as_str()).collect();
                    json!({ "who": m[r.who].path, "label": m[r.who].label.to_string(), "through": through, "on": m[r.on].path, "rights": r.label, "at": at(r) })
                })
                .collect();
            serde_json::to_string_pretty(&json!({ "id": m[id].path, "readers": list })).map_err(|e| e.to_string())? + "\n"
        }
        None | Some("text") => {
            let mut s = if all.is_empty() { format!("Nobody has been granted {}\n", m[id].path) } else { String::new() };
            all.iter().for_each(|r| s += &format!("{} ({})\n", line(m, id, r), at(r)));
            s
        }
        Some(f) => return Err(format!("`access` can write text or json, not `{f}`")),
    };
    write(o.out.as_deref(), text.as_bytes()).map(|_| true)
}

/// `alice, through analysts and readers, on lake: read only`
fn line(m: &Model, asked: Id, r: &Reader) -> String {
    let mut s = m[r.who].path.clone();
    if m.is(r.who, "role") {
        s += ", a role with nobody in it";
    }
    if !r.through.is_empty() {
        s += &format!(", through {}", r.through.iter().map(|i| m[*i].path.as_str()).collect::<Vec<_>>().join(", then "));
    }
    if r.on != asked {
        s += &if m.within(asked, r.on) { format!(", by a grant on {}", m[r.on].path) } else { format!(", but only {}", m[r.on].path) };
    }
    if !r.label.is_empty() {
        s += &format!(": {}", r.label);
    }
    s
}
