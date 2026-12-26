use super::{Command, Outcome};
use crate::args::Options;
use crate::files::write;
use crate::project::Project;
use crate::report::Report;
use mermarch_core::eject::eject;

pub const COMMAND: Command = Command { name: "eject", takes: "FILE PATTERN", about: "write what a pattern made as source, to change by hand", run };

fn run(o: &Options) -> Outcome {
    let [file, pattern] = &o.files[..] else {
        return Err("`eject` takes a file and a pattern, such as `mermarch eject FILE geo_sql`".into());
    };
    let p = Project::open(file, o)?;
    let c = p.compile();
    let mut report = Report::default();
    report.add(c.problems.clone());
    if !report.tell(&p, o, "eject") {
        return Ok(false);
    }
    write(o.out.as_deref(), eject(&c.model, pattern)?.as_bytes()).map(|_| true)
}
