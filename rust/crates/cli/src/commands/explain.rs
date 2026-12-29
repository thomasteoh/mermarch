use super::{Command, Outcome};
use crate::args::Options;
use crate::files::write;
use crate::names::target;
use crate::project::Project;
use crate::report::Report;
use mermarch_core::explain::{Cause, Explained, explain};

pub const COMMAND: Command = Command { name: "explain", takes: "FILE ELEMENT", about: "say why an element is there, back to the requirement", run };

fn run(o: &Options) -> Outcome {
    let [file, name] = &o.files[..] else {
        return Err("`explain` takes a file and an element, such as `mermarch explain FILE gold.sales`".into());
    };
    let p = Project::open(file, o)?;
    let c = p.compile();
    let mut report = Report::default();
    report.add(c.problems.clone());
    if !report.tell(&p, o, "explain") {
        return Ok(false);
    }
    let t = target(&c.model, name)?;
    if t.column.is_some() {
        let of = &c.model[t.element].path;
        return Err(format!("`{name}` is a column. `mermarch explain {file} {of}` says why its table is there, and `mermarch trace {file} {name} up` where its data comes from"));
    }
    let e = explain(&c.model, t.element, &|f| p.show(f));
    let text = match o.facts.then_some("json").or(o.format.as_deref()) {
        Some("json") => serde_json::to_string_pretty(&e).map_err(|e| e.to_string())? + "\n",
        None | Some("text") => text(&e),
        Some(f) => return Err(format!("`explain` can write text or json, not `{f}`")),
    };
    write(o.out.as_deref(), text.as_bytes()).map(|_| true)
}

fn cause(c: &Cause) -> String {
    let mut s = format!("{} {}", c.what, c.id);
    for more in [&c.label, &c.why] {
        if !more.is_empty() && *more != c.id {
            s += &format!(", {}", more.replace('\n', " "));
        }
    }
    s + &format!(" ({})", c.at)
}

/// The chain first, one step a line, and then what else is known.
fn text(e: &Explained) -> String {
    let mut s = String::new();
    for (i, c) in e.chain.iter().enumerate() {
        s += &format!("{}{}\n", if i == 0 { "" } else { "  from " }, cause(c));
    }
    if e.chain.len() == 1 {
        s += "  written by a person\n";
    }
    for c in &e.classes {
        let on = if c.column.is_empty() { String::new() } else { format!(" on {}", c.column) };
        let why = if c.origin.why.is_empty() { String::new() } else { format!(", {}", c.origin.why) };
        s += &format!("  class {}{on}, by {}{why} ({})\n", c.class, c.origin.by, c.origin.at);
    }
    for c in &e.connections {
        let why = if c.origin.why.is_empty() { String::new() } else { format!(", {}", c.origin.why) };
        s += &format!("  {} {} {}, by {}{why} ({})\n", c.from, c.arrow, c.to, c.origin.by, c.origin.at);
    }
    s
}
