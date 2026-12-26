use super::{Command, Outcome};
use crate::args::Options;
use crate::files::write;
use crate::project::Project;
use crate::report::Report;

pub const COMMAND: Command = Command { name: "model", takes: "FILE", about: "write the whole model as JSON, even with problems in it", run };

fn run(o: &Options) -> Outcome {
    let p = Project::open(o.file("model")?, o)?;
    let c = p.compile();
    let mut report = Report::default();
    report.add(c.problems.clone());
    let fine = report.tell(&p, o, "model");
    let json = serde_json::to_string_pretty(&c.model).map_err(|e| e.to_string())?;
    write(o.out.as_deref(), (json + "\n").as_bytes()).map(|_| fine)
}
