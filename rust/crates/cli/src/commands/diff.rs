use super::{Command, Outcome};
use crate::args::Options;
use crate::files::write;
use crate::project::Project;
use crate::report::Report;
use mermarch_core::diff::{Diff, How, diff};
use serde_json::json;

pub const COMMAND: Command = Command { name: "diff", takes: "OLD NEW | FILE --env A B", about: "say what changed, and fail if it breaks something", run };

fn run(o: &Options) -> Outcome {
    let [old, new] = sides(o)?;
    let mut fine = true;
    let mut read = |(file, env): (String, Option<String>)| -> Result<_, String> {
        let p = Project::open(&file, &Options { env: env.clone(), ..o.clone() })?;
        let c = p.compile();
        let mut report = Report::default();
        report.add(c.problems.clone());
        // One side can have a fault that the other mends, so both are compared.
        let known = env.is_none() || c.model.env.is_some();
        fine &= report.tell(&p, &Options { env, ..o.clone() }, "diff");
        Ok((p, c.model, known))
    };
    let ((p, a, one), (q, b, two)) = (read(old)?, read(new)?);
    // Without its environment, a side is another design.
    if !(one && two) {
        return Ok(false);
    }
    let d = placed(diff(&a, &b), &p, &q);
    let out = if o.facts { json!(d).to_string() + "\n" } else { d.to_string() };
    write(o.out.as_deref(), out.as_bytes())?;
    Ok(fine && d.breaks.is_empty())
}

/// The same with files named as the reader would. What's gone is in the old one.
pub fn placed(mut d: Diff, old: &Project, new: &Project) -> Diff {
    for c in &mut d.changes {
        let p = if c.how == How::Removed { old } else { new };
        c.at.file = p.show(&c.at.file).into();
    }
    d.breaks.iter_mut().map(|b| &mut b.at).chain(d.reaches.iter_mut().map(|r| &mut r.at)).for_each(|at| at.file = new.show(&at.file).into());
    d
}

type Side = (String, Option<String>);

/// Two files, or two environments of one. Environments never have a dot in
/// their names, and files do.
fn sides(o: &Options) -> Result<[Side; 2], String> {
    let env = &o.env;
    let file = |s: &str| s == "-" || s.contains(['.', '/', '\\']);
    match (&o.files[..], env) {
        ([a, b], Some(e)) if file(a) != file(b) => {
            let (f, other) = if file(a) { (a, b) } else { (b, a) };
            stay(f)?;
            Ok([(f.clone(), Some(e.clone())), (f.clone(), Some(other.clone()))])
        }
        ([a, b], _) if !(a == "-" && b == "-") => Ok([(a.clone(), env.clone()), (b.clone(), env.clone())]),
        // One environment, against the design as it's written.
        ([f], Some(e)) => {
            stay(f)?;
            Ok([(f.clone(), None), (f.clone(), Some(e.clone()))])
        }
        _ => Err("`diff` takes two files, or one file and two environments, such as `mermarch diff FILE --env nprod prod`".into()),
    }
}

/// Standard input can only be read once.
fn stay(f: &str) -> Result<(), String> {
    if f == "-" { Err("`diff` needs a file to compare its environments, not standard input".into()) } else { Ok(()) }
}
