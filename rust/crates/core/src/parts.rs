//! Checks the parts of a file that its own drawing doesn't use: named views,
//! and environments nobody asked for.

use crate::diag::Diagnostic;
use crate::{CompileOptions, Compiled, Loader, Model, NamedView, compile_with};
use std::collections::BTreeSet;

/// The most elements that environments have between them. Each one is a
/// compile of its own, which counts as some more.
const MOST: usize = 50_000;
const EACH: usize = 500;

/// What's wrong in the other parts, after `done` was compiled with `options`.
/// `look` finds what's wrong with how a model is drawn, and gets it once for
/// each view. Rules aren't judged here, because an environment may break one
/// that only matters elsewhere.
pub fn parts(name: &str, source: &str, loader: &dyn Loader, options: &CompileOptions, done: &Compiled, look: &dyn Fn(&Model) -> Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if options.view.is_some() || done.failed() {
        return out;
    }
    let forced = options.env.is_some();
    let own = |v: &NamedView| v.env == done.model.env;
    // One without a `use` is drawn in the environment the file has.
    views(done.model.clone(), &|v| forced || v.env.is_none() || own(v), look, &mut out);
    if forced {
        return out;
    }
    let mut seen: BTreeSet<_> = done.problems.iter().map(|p| (p.at.clone(), p.message.clone())).collect();
    let mut count = 0;
    for e in done.model.environments.iter().filter(|e| done.model.env.as_ref() != Some(&e.name)) {
        if count > MOST {
            out.push(Diagnostic::warning(
                "W407",
                &e.at,
                format!("the environments come to over {MOST} elements, so this one and those after it aren't checked. Check one with `--env {}`", e.name),
            ));
            break;
        }
        let c = compile_with(name, source, loader, &CompileOptions { env: Some(e.name.clone()), today: options.today, ..Default::default() });
        count += EACH + c.model.elements.len();
        let failed = c.failed();
        // The file's own drawing may have nothing to do with this environment.
        let left = format!("the environment `{}` leaves out", e.name);
        for mut p in c.problems {
            let about = p.blocks() || p.code == "W201";
            if about && !p.message.starts_with(&left) && seen.insert((p.at.clone(), p.message.clone())) {
                if !p.message.contains("environment") {
                    p.message += &format!(", in the environment `{}`", e.name);
                }
                out.push(p);
            }
        }
        if !failed {
            views(c.model, &|v| v.env.as_ref() == Some(&e.name), look, &mut out);
        }
    }
    out
}

/// Looks at the views that this model has the right environment for.
fn views(mut m: Model, fits: &dyn Fn(&NamedView) -> bool, look: &dyn Fn(&Model) -> Vec<Diagnostic>, out: &mut Vec<Diagnostic>) {
    for v in std::mem::take(&mut m.views).iter().filter(|v| fits(v)) {
        m.turn(v);
        for mut p in look(&m) {
            if p.at.line == 0 {
                p.at = v.at.clone();
            }
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
}
