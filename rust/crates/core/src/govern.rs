//! Runs the rules, and judges waivers and controls. Nothing here makes
//! anything, so the order of the rules never matters.

use crate::diag::{Diagnostic, Severity};
use crate::eval::path_part;
use crate::model::*;
use crate::{Stage, access, values};
use std::collections::BTreeMap;

/// Waivers of one rule by what they're on. A column is named in small letters.
type Waived = BTreeMap<(Id, Option<String>), Vec<usize>>;

/// Waivers that cover something: its own, then those of its dataset. With
/// `around`, those of the containers that hold it as well.
fn covering(m: &Model, waived: &Waived, (i, k): (Id, Option<usize>), around: bool) -> Vec<usize> {
    if let (ROOT, Some(n)) = (i, k) {
        return waived.get(&(ROOT, m.entities.get(n).map(|e| e.name.clone()))).cloned().unwrap_or_default();
    }
    let column = k.and_then(|k| m[i].fields.get(k)).map(|f| (i, Some(f.name.to_ascii_lowercase())));
    let holders = std::iter::successors(Some(i), |i| m[*i].parent).take(if around { usize::MAX } else { 1 }).map(|i| (i, None));
    column.into_iter().chain(holders).filter_map(|key| waived.get(&key)).flatten().copied().collect()
}

/// What a waiver has done.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Nothing,
    /// It's on a container of something matched, but not of what the problem
    /// is about.
    Beside,
    Excuses,
}

fn missing(w: &Waiver) -> Vec<&'static str> {
    [("`because`, a reason", &w.because), ("`by`, who approved it", &w.by), ("`until`, an end date", &w.until)].into_iter().filter(|x| x.1.trim().is_empty()).map(|x| x.0).collect()
}

fn target(m: &Model, (element, k): (Id, Option<usize>)) -> Target {
    if let (ROOT, Some(n)) = (element, k.and_then(|k| m.entities.get(k))) {
        return Target::entity(&n.name);
    }
    match k.and_then(|k| m[element].fields.get(k)) {
        Some(f) => Target { element, column: Some(f.name.clone()), path: format!("{}.{}", m[element].path, path_part(&f.name)) },
        None => Target { element, column: None, path: m[element].path.clone() },
    }
}

impl Stage<'_> {
    /// Stage 4. Runs every rule, then judges waivers, controls and access.
    pub fn govern(&mut self, file: &str) {
        self.ev.steps.renew();
        // A line that couldn't be read may be part of a rule, or of what it's
        // about, so whatever the rules said could be wrong.
        if self.ev.bad.iter().any(|d| d.code.starts_with("E1")) {
            return;
        }
        let m = self.model();
        let (rules, waivers) = (m.checks.clone(), m.waivers.clone());
        let mut waived: BTreeMap<&str, Waived> = BTreeMap::new();
        for (n, w) in waivers.iter().enumerate() {
            if let Some(on) = &w.on {
                let key = (on.element, on.column.as_ref().map(|c| if on.element == ROOT { c.clone() } else { c.to_ascii_lowercase() }));
                waived.entry(&w.rule).or_default().entry(key).or_default().push(n);
            }
        }
        let mut used = vec![Use::Nothing; waivers.len()];
        // A file that others include has rules for things one drawing lacks,
        // and an environment can add what a rule is for.
        let whole = m.environments.is_empty() && m.elements.len() > 1;
        let mut faulty = Vec::new();
        for r in &rules {
            let before = self.ev.bad.len();
            let own = waived.get(r.name.as_str());
            if !self.rule(r, own, &waivers, &mut used) || self.ev.bad[before..].iter().any(|b| !b.code.ends_with("810") && b.code != "W811") {
                faulty.push(r.name.as_str());
            } else if whole && *r.at.file == *file && self.ev.bad.len() == before && self.idle(r) {
                let say = format!("the rule `{}` checks nothing, because its first `for` line matches nothing here", r.name);
                self.report(Diagnostic::warning("W814", &r.at, say));
            }
        }
        for (w, used) in waivers.iter().zip(used) {
            self.waiver(w, if faulty.contains(&w.rule.as_str()) { Use::Excuses } else { used });
        }
        let mut more = Vec::new();
        for c in self.model().controls.iter().filter(|c| c.evidence.is_empty()) {
            more.push(Diagnostic::warning("W820", &c.at, format!("the control `{}` has no evidence. Name a rule or an element with `evidence`", c.name)));
        }
        more.extend(access::review(self.model()));
        more.into_iter().for_each(|d| self.report(d));
    }

    /// Whether a rule has nothing to look at. Without `needs`, `where` is the
    /// test itself, and matching nothing is what the rule is after.
    fn idle(&mut self, r: &RuleDef) -> bool {
        // A list such as `p.grants` can be empty and right.
        let Some(first) = r.each.first().filter(|e| matches!(e.list.value, crate::syntax::Value::Every(_))) else { return false };
        let cond = if r.needs.is_empty() { None } else { first.cond.clone() };
        self.matches(&[Each { cond, ..first.clone() }], &r.vars).is_empty() && !self.ev.steps.over()
    }

    /// Runs one rule. False when it couldn't be worked out.
    fn rule(&mut self, r: &RuleDef, waived: Option<&Waived>, waivers: &[Waiver], used: &mut [Use]) -> bool {
        let tests: Vec<&crate::syntax::Expr> = r.needs.iter().chain(&r.says).collect();
        if !self.sound(&r.each, &tests, &r.vars) {
            return false;
        }
        for v in self.matches(&r.each, &r.vars) {
            let mut fine = !r.needs.is_empty();
            for n in &r.needs {
                match self.holds(n, &v) {
                    Some(yes) => fine &= yes,
                    // The same fault would come back for every other match.
                    None => return false,
                }
            }
            if fine {
                continue;
            }
            let things = v.things(&r.each);
            let on = things.first().map(|t| target(self.model(), *t));
            let says = match &r.says {
                Some(e) => match self.text(e, &v) {
                    Some(s) => s.trim_end().trim_end_matches('.').to_string(),
                    None => return false,
                },
                None => on.as_ref().map_or("this design".into(), |t| format!("`{}`", t.path)),
            };
            let at = match things.first() {
                Some(&(ROOT, Some(n))) => self.model().entities.get(n).map_or(&r.at, |e| &e.at).clone(),
                Some(&(i, k)) => k.and_then(|k| self.model()[i].fields.get(k)).map_or(&self.model()[i].at, |f| &f.at).clone(),
                None => r.at.clone(),
            };
            if !self.ev.spend(4 + says.len() / 100, &r.at) {
                return false;
            }
            let mut waiver = None;
            // A waiver on a container excuses what the problem is about, and
            // not whatever else was matched with it.
            let all = |w| things.iter().enumerate().flat_map(|(n, t)| covering(self.model(), w, *t, n == 0)).collect::<Vec<_>>();
            for n in waived.into_iter().flat_map(all) {
                used[n] = Use::Excuses;
                if waiver.is_none() && !self.ended(&waivers[n]) {
                    waiver = Some(n);
                }
            }
            for n in waived.into_iter().flat_map(|w| things.iter().skip(1).flat_map(|t| covering(self.model(), w, *t, true)).collect::<Vec<_>>()) {
                if used[n] == Use::Nothing {
                    used[n] = Use::Beside;
                }
            }
            if waiver.is_none() {
                let label = if r.label == r.name { String::new() } else { format!(", {}", r.label) };
                let message = if r.says.is_some() { format!("{says}, which breaks the rule `{}`", r.name) } else { format!("{says} breaks the rule `{}`{label}", r.name) };
                let d = if r.severity == Severity::Error { Diagnostic::error("E810", &at, message) } else { Diagnostic::warning("W810", &at, message) };
                self.report(d);
            }
            self.ev.m.findings.push(Finding { rule: r.name.clone(), on, says, waiver });
        }
        !self.ev.steps.over()
    }

    /// Whether a waiver's last day has passed.
    fn ended(&self, w: &Waiver) -> bool {
        self.ev.options.today.is_some_and(|t| values::Date::read(&w.until).is_some_and(|u| u < t))
    }

    /// `done` is `Excuses` when it allows something, or when that can't be known.
    fn waiver(&mut self, w: &Waiver, done: Use) {
        let used = done == Use::Excuses;
        let lacks = missing(w);
        if !lacks.is_empty() {
            self.report(Diagnostic::error("E811", &w.at, format!("the waiver of `{}` on `{}` needs {}", w.rule, w.path, lacks.join(" and "))));
        }
        if !used && !w.left_out && w.on.is_none() {
            // It can be for something that only another environment has.
            if self.ev.elsewhere(w.path.rsplit('.').next().unwrap_or_default()) {
                return;
            }
            let near = self.ev.links.as_ref().and_then(|l| l.near(&self.ev.m, &w.path));
            self.report(Diagnostic::warning("W813", &w.at, format!("nothing here is called `{}`, so this waiver of `{}` allows nothing", w.path, w.rule)).suggest(near));
        } else if done == Use::Beside && !w.left_out {
            let say = format!(
                "the rule `{}` is about what its first `for` line matches, and `{}` holds something else that it looks at, so this waiver allows nothing. Name that thing itself, or a container of what breaks the rule",
                w.rule, w.path
            );
            self.report(Diagnostic::warning("W813", &w.at, say));
        } else if !used && !w.left_out {
            self.report(Diagnostic::warning("W813", &w.at, format!("nothing on `{}` breaks the rule `{}`, so take this waiver out", w.path, w.rule)));
        } else if used && self.ended(w) {
            self.report(Diagnostic::error("E812", &w.at, format!("the waiver of `{}` on `{}` ended on {}. Fix what it allowed, or agree a new date", w.rule, w.path, w.until)));
        }
    }
}
