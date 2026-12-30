use super::{Command, Outcome};
use crate::args::Options;
use crate::draw::{Format, How, picture};
use crate::files::write;
use crate::project::Project;
use crate::report::Report;

pub const COMMAND: Command = Command { name: "render", takes: "FILE [-o OUT]", about: "write svg, png, pdf, html or mermaid", run };

fn run(o: &Options) -> Outcome {
    let p = Project::open(o.file("render")?, o)?;
    let ending = || o.out.as_ref()?.extension()?.to_str().map(String::from);
    let format = Format::read(&o.format.clone().or_else(ending).unwrap_or("svg".into()))?;
    o.output.fits(format)?;
    let c = p.compile();
    let mut report = Report::default();
    report.add(c.problems.clone());
    let (bytes, bad) = picture(&p, &c, p.whole(), How { format, hops: o.hops, no_refs: o.no_refs, strict: false, output: Some(&o.output) });
    report.add(bad);
    let fine = report.tell(&p, o, "render");
    match bytes {
        Some(b) if fine => write(o.out.as_deref(), &b).map(|_| true),
        _ => Ok(false),
    }
}
