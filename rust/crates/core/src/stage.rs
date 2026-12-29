//! Runs a file in stages, so patterns and rules can work on the model without
//! ever setting each other off. This is the way in for any code that
//! reads or adds to a model while it's being compiled.
//!
//! 1. `Stage::start` reads the file and runs its modules. Every element,
//!    connection, column mapping and decision is there afterwards.
//! 2. `choose` finds what every pattern fits, then runs what a decision
//!    chooses. It collects every match before the first `run`, so no pattern
//!    sees what another made. Then `settle` joins up what's new.
//! 3. `resolve` looks up what can name anything at all: views, traces,
//!    waivers, evidence and moves. Inference then marks the model through
//!    `model_mut`, with `Origin::Inferred`.
//! 4. `govern` runs the rules, which read everything and make nothing.
//!
//! `matches`, `holds`, `text` and `report` are what stages 2 to 4 are built on.
//!
//! `finish` settles letters, seats and the last checks. `compile_with` in
//! `lib.rs` is where the stages are called in order.
//!
//! A fault in the source is noted, never returned as a panic, and the stages
//! share limits on how much work a file can ask for.

use crate::diag::{Diagnostic, Result, fail};
use crate::eval::{self, Eval};
use crate::expr::{Cx, Links, Val, elements, eval, text, truth, vet};
use crate::kinds::closest;
use crate::model::*;
use crate::syntax::{Expr, Stmt, Value};
use crate::{CompileOptions, Compiled, Loader};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Stage<'a> {
    pub(crate) ev: Eval<'a>,
    file: String,
    /// What `every kind` found, until the model changes.
    every: BTreeMap<String, Val>,
}

impl<'a> Stage<'a> {
    /// Stage 1.
    pub fn start(file: &str, source: &str, loader: &'a dyn Loader, options: &'a CompileOptions) -> Self {
        Self { ev: eval::begin(file, source, loader, options), file: file.into(), every: BTreeMap::new() }
    }

    pub fn model(&self) -> &Model {
        &self.ev.m
    }

    /// Lets inference mark elements, columns and connections. Add or remove
    /// elements with `run` only, because names are kept beside the model.
    pub fn model_mut(&mut self) -> &mut Model {
        self.every.clear();
        self.ev.links = None;
        &mut self.ev.m
    }

    pub fn report(&mut self, d: Diagnostic) {
        self.ev.bad.push(d);
    }

    /// Whether a rule or pattern makes sense as it's written. What doesn't is
    /// noted once, however many matches there are.
    pub fn sound(&mut self, each: &[Each], tests: &[&Expr], vars: &Vars) -> bool {
        self.ready();
        let (mut seen, mut bad) = (BTreeMap::new(), Vec::new());
        let cx = self.cx(vars);
        for e in each {
            vet(&e.list, &seen, cx, &mut bad);
            seen.insert(e.var.as_str(), if let Value::Every(kind) = &e.list.value { kind.as_str() } else { "" });
            e.cond.iter().for_each(|c| vet(c, &seen, cx, &mut bad));
        }
        tests.iter().for_each(|t| vet(t, &seen, cx, &mut bad));
        let fine = !bad.iter().any(|d| d.severity == crate::diag::Severity::Error);
        bad.into_iter().for_each(|d| self.report(d));
        fine
    }

    /// Every way to fill in the `for` lines of a rule or pattern, in the order
    /// of the drawing. A fault in a line is noted, and leaves that turn out.
    pub fn matches(&mut self, each: &[Each], vars: &Vars) -> Vec<Vars> {
        self.ready();
        let mut rows = vec![vars.clone()];
        for e in each {
            let mut next = Vec::new();
            for row in &rows {
                let list = match self.list(&e.list, row) {
                    Ok(l) => l,
                    Err(x) => {
                        self.ev.note(Err(x));
                        continue;
                    }
                };
                for v in list.iter() {
                    // Each match is kept, so it counts for more than a glance.
                    if !self.ev.spend(2 + row.0.len() / 16, &e.at) {
                        return Vec::new();
                    }
                    let mut new = row.clone();
                    Arc::make_mut(&mut new.0).insert(e.var.clone(), v.clone());
                    if e.cond.as_ref().is_none_or(|c| self.holds(c, &new) == Some(true)) {
                        next.push(new);
                    }
                }
            }
            rows = next;
        }
        rows
    }

    /// Whether a test holds, or None when it can't be worked out. That's noted.
    pub fn holds(&mut self, test: &Expr, vars: &Vars) -> Option<bool> {
        self.ready();
        let r = truth(test, self.cx(vars));
        self.keep(r)
    }

    /// Text with its holes filled in, such as what a rule `says`.
    pub fn text(&mut self, e: &Expr, vars: &Vars) -> Option<String> {
        self.ready();
        let r = text(e, self.cx(vars));
        self.keep(r)
    }

    /// Runs statements at the top level with these variables. Everything they
    /// make gets `origin`. Connections and checks wait for `settle`.
    pub fn run(&mut self, body: &[Stmt], vars: &Vars, origin: Origin) {
        self.every.clear();
        self.ev.maker = origin;
        self.ev.run(body, ROOT, &vars.0, "");
        self.ev.maker = Origin::Declared;
    }

    /// Joins up what `run` made: modules, connections, rows and defaults.
    pub fn settle(&mut self) {
        self.every.clear();
        self.ev.settle();
    }

    /// Stage 3 starts here. Resolves views, traces, waivers, evidence, moves
    /// and what the drawing asks for.
    pub fn resolve(&mut self) {
        self.ev.resolve_names();
    }

    pub fn finish(self) -> Compiled {
        self.ev.finish(&self.file)
    }

    fn ready(&mut self) {
        if self.ev.links.is_none() {
            self.ev.links = Some(Links::new(&self.ev.m));
        }
    }
    fn cx<'b>(&'b self, vars: &'b Vars) -> Cx<'b> {
        self.ev.cx(&vars.0)
    }
    fn keep<T>(&mut self, r: Result<T>) -> Option<T> {
        r.map_err(|e| self.ev.note(Err(e))).ok()
    }

    /// What a `for` line goes through. The same element comes only once.
    fn list(&mut self, e: &Expr, vars: &Vars) -> Result<Arc<Vec<Val>>> {
        let got = match &e.value {
            Value::Every(kind) => self.all(kind, e)?,
            _ => {
                let cx = self.cx(vars);
                elements(eval(e, cx)?, e, cx)
            }
        };
        match got {
            Val::L(l, _) => Ok(l),
            Val::Unset => Ok(Arc::default()),
            _ => fail("E210", &e.at, "`for` needs a list, such as `every dataset` or `r.applies_to`"),
        }
    }

    fn all(&mut self, kind: &str, e: &Expr) -> Result<Val> {
        if let Some(v) = self.every.get(kind) {
            return Ok(v.clone());
        }
        let m = &self.ev.m;
        self.ev.steps.part(m.elements.len(), &e.at)?;
        let mut out = Vec::new();
        if kind == "column" {
            m.walk(ROOT).into_iter().for_each(|i| out.extend((0..m[i].fields.len()).map(|k| Val::C(i, k))));
        } else if kind == "entity" && m.kinds.get(kind).is_none() {
            out.extend((0..m.entities.len()).map(Val::N));
        } else {
            if m.kinds.get(kind).is_none() {
                let near = closest(kind, m.kinds.names().chain(["column", "entity"]));
                return Err(Box::new(Diagnostic::error("E209", &e.at, format!("there's no kind called `{kind}`")).suggest(near)));
            }
            let mut is: BTreeMap<&str, bool> = BTreeMap::new();
            for i in m.walk(ROOT) {
                let k = m[i].kind.as_str();
                if *is.entry(k).or_insert_with(|| m.kinds.is(k, kind)) {
                    out.push(Val::E(i));
                }
            }
        }
        let v = Val::list(out);
        self.every.insert(kind.into(), v.clone());
        Ok(v)
    }
}
