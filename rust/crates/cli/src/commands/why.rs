use super::{Command, Outcome};
use crate::args::Options;
use crate::project::Project;
use crate::walk;
use mermarch_core::lineage;

pub const COMMAND: Command = Command { name: "why", takes: "FILE ID", about: "list the requirements, capabilities and decisions behind an element", run };

fn run(o: &Options) -> Outcome {
    let [file, id] = &o.files[..] else { return Err("`why` takes a file and an id, such as `mermarch why FILE hub.firewall`".into()) };
    walk::answer(&Project::open(file, o)?, o, id, &walk::why, &|m, t| {
        let found = lineage::why(m, t.element).found;
        if found.is_empty() {
            return format!("nothing here says why {} is needed\n", t.path);
        }
        format!("why {} is here\n{}", t.path, walk::told(m, &found))
    })
}
