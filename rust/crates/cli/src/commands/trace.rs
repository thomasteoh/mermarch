use super::{Command, Outcome};
use crate::args::Options;
use crate::project::Project;
use crate::walk;
use mermarch_core::lineage;

pub const COMMAND: Command = Command { name: "trace", takes: "FILE ID up|down", about: "follow data to where it comes from, or to where it goes", run };

fn run(o: &Options) -> Outcome {
    let how = "`trace` takes a file, an id and up or down, such as `mermarch trace FILE gold.sales up`";
    let [file, id, way] = &o.files[..] else { return Err(how.into()) };
    let up = match way.as_str() {
        "up" => true,
        "down" => false,
        _ => return Err(how.into()),
    };
    walk::answer(&Project::open(file, o)?, o, id, &|m, t| walk::trace(m, t, up), &|m, t| {
        let r = lineage::trace(m, t, up);
        if r.found.is_empty() {
            return format!("nothing {} {}\n", if up { "feeds" } else { "is fed by" }, t.path);
        }
        let through: Vec<&str> = r.through.iter().map(|&i| m[i].path.as_str()).collect();
        let through = if through.is_empty() { String::new() } else { format!("through {}\n", through.join(", ")) };
        format!("{} {}\n{}{through}", if up { "what feeds" } else { "what is fed by" }, t.path, walk::told(m, &r.found))
    })
}
