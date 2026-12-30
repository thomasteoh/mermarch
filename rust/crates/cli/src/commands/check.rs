use super::{Command, Outcome};
use crate::args::Options;
use crate::draw::{Format, How, picture};
use crate::files::write;
use crate::project::Project;
use crate::report::Report;
use mermarch_core::{ROOT, Severity, meaning};
use serde_json::json;

pub const COMMAND: Command = Command { name: "check", takes: "FILE", about: "fail if metrics clash, or titles would print too small on A4", run };

fn run(o: &Options) -> Outcome {
    let p = Project::open(o.file("check")?, o)?;
    let c = p.compile();
    let mut report = Report::default();
    // A theme file is all settings, so it's judged as one.
    if c.failed() && c.model[ROOT].is_leaf() && c.model.entities.is_empty() && o.files != ["-"] {
        let theme = p.as_theme();
        if theme.len() < c.problems.len() && p.source.lines().any(|l| THEME.iter().any(|w| l.trim_start().starts_with(w))) {
            report.add(theme);
            return if o.facts { facts(report, &p, o) } else { Ok(report.finish(&p, o.json)) };
        }
    }
    report.add(c.problems.clone());
    report.add(meaning::review(&c.model));
    // A file that only defines terms has no drawing to judge.
    if !c.model[ROOT].is_leaf() {
        report.add(picture(&p, &c, p.whole(), How { format: Format::Svg, hops: 0, no_refs: false, strict: true, output: None }).1);
    }
    report.add(p.others(&c));
    if !o.facts {
        return Ok(report.finish(&p, o.json));
    }
    facts(report, &p, o)
}

/// What a theme file starts lines with, and a drawing never does.
const THEME: &[&str] = &["extends ", "paper ", "ink ", "muted ", "border ", "card ", "glyph ", "badge ", "surfaces ", "regions ", "radius ", "density ", "font ", "line "];

fn facts(report: Report, p: &Project, o: &Options) -> Outcome {
    let list = report.list(p);
    let ok = list.iter().all(|d| d.severity == Severity::Warning);
    write(o.out.as_deref(), (json!({ "ok": ok, "problems": list }).to_string() + "\n").as_bytes()).map(|_| ok)
}
