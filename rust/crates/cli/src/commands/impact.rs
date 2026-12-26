use super::{Command, Outcome};
use crate::args::Options;
use crate::project::Project;
use crate::walk;
use mermarch_core::lineage;

pub const COMMAND: Command = Command { name: "impact", takes: "FILE ID", about: "list what a change could touch, and who to tell", run };

fn run(o: &Options) -> Outcome {
    let [file, id] = &o.files[..] else { return Err("`impact` takes a file and an id, such as `mermarch impact FILE lake`".into()) };
    walk::answer(&Project::open(file, o)?, o, id, &walk::impact, &|m, t| {
        let i = lineage::impact(m, t);
        if i.rests.is_empty() && i.found.is_empty() {
            return format!("nothing here depends on {}\n", t.path);
        }
        let mut out = String::new();
        for (head, list) in [("runs on or is stored in", &i.rests), ("gets data from", &i.found)] {
            if !list.is_empty() {
                out += &format!("what {head} {}\n{}", t.path, walk::told(m, list));
            }
        }
        if !i.owners.is_empty() {
            out += "who to tell\n";
        }
        for (who, owns) in &i.owners {
            out += &format!("     {who}: {}\n", owns.iter().map(|&i| m[i].path.as_str()).collect::<Vec<_>>().join(", "));
        }
        out
    })
}
