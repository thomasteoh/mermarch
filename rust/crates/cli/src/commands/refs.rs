use super::{Command, Outcome};
use crate::args::Options;
use crate::draw::shown;
use crate::files::write;
use crate::project::Project;
use crate::report::Report;
use mermarch_core::theme::dress;

pub const COMMAND: Command = Command { name: "refs", takes: "FILE", about: "list a drawing's references as JSON", run };

fn run(o: &Options) -> Outcome {
    let p = Project::open(o.file("refs")?, o)?;
    let c = p.compile();
    let mut report = Report::default();
    // The document draws the same block too, and that gives the warnings.
    report.add(c.problems.iter().filter(|p| p.blocks()).cloned());
    let mut m = shown(&c.model);
    // A style can hide the words a reference is on.
    match p.theme(&c.model) {
        Ok(t) => drop(dress(&mut m, &t)),
        Err(bad) => report.add(bad),
    }
    if !report.tell(&p, o, "refs") {
        return Ok(false);
    }
    let list: Vec<_> = m
        .cited()
        .iter()
        .map(|r| {
            let mut one = serde_json::json!({"mark": r.letter, "text": r.raw});
            if !r.link.is_empty() {
                one["url"] = r.link.as_str().into();
            }
            one
        })
        .collect();
    write(o.out.as_deref(), serde_json::Value::from(list).to_string().as_bytes()).map(|_| true)
}
