//! Runs patterns. A pattern says what it could make, and a decision says
//! whether it does, so nothing appears that nobody chose.

use crate::diag::{Diagnostic, Span};
use crate::kinds::{End, Line, Status, closest};
use crate::model::*;
use crate::{Rich, Stage};
use std::collections::{BTreeMap, BTreeSet};

/// The kinds a decision is usually about.
pub(crate) const WANTED: &[&str] = &["requirement", "goal", "constraint"];

/// What a decision settles, by position in `Model::decisions`.
struct Choices<'a> {
    all: &'a [Decision],
    /// Each decision about an element, and the column when it's only about one.
    about: BTreeMap<Id, Vec<(usize, Option<&'a str>)>>,
}

impl Choices<'_> {
    /// Decisions about anything in a match, in the order they're written. A
    /// match that holds no element, such as one for each name in a list,
    /// belongs to every decision.
    fn on(&self, m: &Model, things: &[(Id, Option<usize>)]) -> Vec<usize> {
        if things.is_empty() {
            return (0..self.all.len()).collect();
        }
        let mut out = BTreeSet::new();
        for (i, k) in things {
            let name = k.and_then(|k| m[*i].fields.get(k)).map(|f| f.name.as_str());
            let hit = self.about.get(i).into_iter().flatten().filter(|(_, c)| c.is_none() || *c == name);
            out.extend(hit.map(|x| x.0));
        }
        out.into_iter().collect()
    }
}

/// A question nobody has answered: what fits, and the decision that's about it.
#[derive(Default)]
struct Open {
    fits: BTreeSet<usize>,
    decision: Option<usize>,
}

/// An option in words isn't a pattern, such as "Accept the risk".
fn in_words(s: &str) -> bool {
    s.contains(char::is_whitespace)
}

fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

impl Stage<'_> {
    /// Stage 2. Makes what the decisions choose, and reports what's still open.
    /// Every match is found first, so patterns only see what people declared.
    pub fn choose(&mut self) {
        let m = self.model();
        if m.patterns.is_empty() && m.decisions.is_empty() {
            return;
        }
        let (patterns, decisions) = (m.patterns.clone(), m.decisions.clone());
        let mut about: BTreeMap<Id, Vec<_>> = BTreeMap::new();
        for (d, x) in decisions.iter().enumerate() {
            x.addresses.iter().for_each(|t| about.entry(t.element).or_default().push((d, t.column.as_deref())));
        }
        let choices = Choices { all: &decisions, about };
        let (mut picks, mut open) = (Vec::new(), BTreeMap::<Option<Id>, Open>::new());
        let (mut met, mut faulty) = (BTreeSet::new(), BTreeSet::new());
        for (p, pattern) in patterns.iter().enumerate() {
            let before = self.ev.bad.len();
            if !self.sound(&pattern.each, &[], &pattern.vars) {
                faulty.insert(p);
                continue;
            }
            for v in self.matches(&pattern.each, &pattern.vars) {
                let things = v.things(&pattern.each);
                let on = choices.on(self.model(), &things);
                if !self.ev.spend(1 + on.len() / 4, &pattern.at) {
                    return;
                }
                things.iter().for_each(|t| met.extend(on.iter().map(|d| (*d, p, t.0))));
                if things.is_empty() {
                    met.extend(on.iter().map(|d| (*d, p, ROOT)));
                }
                if let Some(&d) = on.iter().find(|d| decisions[**d].choose.contains(&pattern.name)) {
                    picks.push((p, d, v));
                    continue;
                }
                let about = |t: &&(Id, Option<usize>)| WANTED.iter().any(|k| self.model().is(t.0, k));
                let wanted = things.iter().find(about).map(|t| t.0);
                // A decision about a database's engine says nothing about how
                // a requirement on that database is met. It has to be about
                // the requirement, or weigh up a pattern.
                let settles = |d: &usize| {
                    let d = &decisions[*d];
                    let weighs = || d.choose.iter().chain(&d.over).any(|c| patterns.iter().any(|p| p.name == *c));
                    !d.choose.is_empty() && wanted.is_none_or(|w| d.addresses.iter().any(|t| t.element == w) || weighs())
                };
                if things.is_empty() || !on.iter().any(settles) {
                    let on: Vec<usize> = on.into_iter().filter(|d| decisions[*d].choose.is_empty()).collect();
                    let subject = wanted.or(things.first().map(|t| t.0));
                    let o = open.entry(subject).or_default();
                    o.fits.insert(p);
                    o.decision = o.decision.or(on.first().copied().filter(|_| !things.is_empty()));
                }
            }
            if self.ev.steps.over() {
                return;
            }
            if self.ev.bad.len() > before {
                faulty.insert(p);
            }
        }
        self.judge(&patterns, &decisions, &met, &faulty);
        for (p, d, v) in picks {
            let (p, d) = (&patterns[p], &decisions[d]);
            self.run(&p.make, &v, Origin::Generated { from: p.name.clone(), at: d.at.clone(), decision: Some(d.id.clone()) });
        }
        for (subject, o) in open {
            self.ask(subject, &o, &patterns, &decisions);
        }
        self.settle();
        // After what the patterns made, so ejected source has the same order.
        self.address(&decisions);
    }

    /// Finds decisions that no longer match the design. `met` holds each
    /// decision, a pattern that fits what it's about, and the element.
    fn judge(&mut self, patterns: &[PatternDef], decisions: &[Decision], met: &BTreeSet<(usize, usize, Id)>, faulty: &BTreeSet<usize>) {
        let known: BTreeMap<&str, usize> = patterns.iter().enumerate().map(|(i, p)| (p.name.as_str(), i)).collect();
        let mut bad = Vec::new();
        // Who turns each pattern down for each element.
        let mut against: BTreeMap<(Id, usize), usize> = BTreeMap::new();
        for (n, d) in decisions.iter().enumerate() {
            for name in d.over.iter().filter_map(|o| known.get(o.as_str())) {
                for t in &d.addresses {
                    against.entry((t.element, *name)).or_insert(n);
                }
            }
        }
        for (n, d) in decisions.iter().enumerate() {
            let mut unknown = false;
            for (word, name) in d.choose.iter().map(|c| ("chooses", c)).chain(d.over.iter().map(|c| ("turns down", c))) {
                if !known.contains_key(name.as_str()) && !in_words(name) && !self.ev.quoted.contains(name) {
                    unknown |= word == "chooses";
                    let near = closest(name, known.keys().copied());
                    let hint = if near.is_none() { ". An option that isn't a pattern goes in quotes" } else { "" };
                    bad.push(Diagnostic::error("E803", &d.at, format!("the decision `{}` {word} `{name}`, and there's no pattern called that{hint}", d.id)).suggest(near));
                }
            }
            let chosen: BTreeSet<usize> = d.choose.iter().filter_map(|c| known.get(c.as_str()).copied()).collect();
            for &p in &chosen {
                let name = &patterns[p].name;
                if let Some(o) = d.addresses.iter().find_map(|t| against.get(&(t.element, p))) {
                    let who = if *o == n { "also turns it down".into() } else { format!("`{}` turns it down", decisions[*o].id) };
                    bad.push(Diagnostic::error("E805", &d.at, format!("the decision `{}` chooses `{name}`, and {who}, so take one of them out", d.id)));
                }
                if faulty.contains(&p) || met.range((n, p, ROOT)..).next().is_some_and(|x| (x.0, x.1) == (n, p)) {
                    continue;
                }
                if !d.addresses.is_empty() {
                    let to: Vec<String> = d.addresses.iter().take(5).map(|t| format!("`{}`", t.path)).collect();
                    let to = if d.addresses.len() > 5 { format!("anything it addresses, such as {}", to[0]) } else { listed(&to) };
                    bad.push(Diagnostic::error(
                        "E802",
                        &d.at,
                        format!("the decision `{}` is out of date, because `{name}` doesn't apply to {to}. Choose again, or change what it addresses", d.id),
                    ));
                } else if d.lost == 0 {
                    bad.push(Diagnostic::error("E804", &d.at, format!("the decision `{}` chooses `{name}`, so it needs `addresses` and the names of what it's for", d.id)));
                }
            }
            // One requirement can change while the others still fit.
            if unknown || chosen.is_empty() || chosen.iter().any(|p| faulty.contains(p)) || d.choose.iter().any(|c| in_words(c) || !known.contains_key(c.as_str())) {
                continue;
            }
            let fits = |t: &Target| chosen.iter().any(|p| met.contains(&(n, *p, t.element)));
            if d.addresses.iter().any(fits) {
                for t in d.addresses.iter().filter(|t| WANTED.iter().any(|k| self.model().is(t.element, k)) && !fits(t)) {
                    bad.push(Diagnostic::error("E802", &d.at, format!("the decision `{}` is out of date, because nothing it chooses applies to `{}`", d.id, t.path)));
                }
            }
        }
        bad.into_iter().for_each(|b| self.report(b));
    }

    /// Joins each decision to what it addresses, settled or not.
    fn address(&mut self, decisions: &[Decision]) {
        let m = self.model();
        let mut all = Vec::new();
        for d in decisions {
            let e = &m[d.element];
            let to: BTreeSet<Id> = d.addresses.iter().map(|t| t.element).collect();
            let apart = to.into_iter().filter(|&t| t != d.element && !m.within(t, d.element) && !m.within(d.element, t));
            all.extend(apart.map(|t| addresses(d.element, t, e.status, e.origin.clone(), &d.at)));
        }
        self.model_mut().edges.append(&mut all);
    }

    /// Reports one open choice, and draws it as a planned decision.
    fn ask(&mut self, subject: Option<Id>, o: &Open, patterns: &[PatternDef], decisions: &[Decision]) {
        let fits: Vec<&PatternDef> = o.fits.iter().map(|p| &patterns[*p]).collect();
        let (path, at, label) = match subject {
            Some(i) => (self.model()[i].path.clone(), self.model()[i].at.clone(), self.model()[i].label.plain.replace('\n', " ")),
            None => (fits[0].name.clone(), fits[0].at.clone(), fits[0].label.clone()),
        };
        let say = |p: &&PatternDef| {
            let terms: Vec<String> = [("cost ", &p.cost), ("downside: ", &p.downside)].iter().filter(|t| !t.1.is_empty()).map(|(w, t)| format!("{w}{t}")).collect();
            if terms.is_empty() { format!("`{}`", p.name) } else { format!("`{}` ({})", p.name, terms.join(", ")) }
        };
        const MOST: usize = 5;
        let mut all: Vec<String> = fits.iter().take(MOST).map(say).collect();
        if fits.len() > MOST {
            all.push(format!("{} more", fits.len() - MOST));
        }
        let (one, all) = (if fits.len() == 1 { "fits" } else { "fit" }, listed(&all));
        let choose = format!("`choose {}`", fits[0].name);
        let message = match (o.decision, subject) {
            (Some(d), _) => format!("the decision `{}` hasn't chosen anything for `{path}` yet, and {all} {one}. Settle it with {choose}", decisions[d].id),
            (None, Some(_)) => format!("`{path}` has no decision yet, and {all} {one}. Add a `decision` with `addresses {path}` and {choose}"),
            (None, None) => format!("nobody has chosen the pattern {all} yet. Add a `decision` with {choose}"),
        };
        if !self.ev.spend(20 + message.len() / 100, &at) {
            return;
        }
        self.report(Diagnostic::error("E801", &at, message));
        if let Some(d) = o.decision {
            let e = &mut self.model_mut()[decisions[d].element];
            e.status = e.status.or(Some(Status::Planned));
            return;
        }
        let names: Vec<&str> = fits.iter().take(MOST).map(|p| p.label.as_str()).collect();
        let origin = Origin::Inferred { why: format!("nobody has decided on `{path}` yet") };
        self.ev.maker = origin.clone();
        // A person may have used the name, and then there's nothing to add.
        let new = if self.ev.taken(&format!("open_decision[{path}]")) { None } else { self.ev.add(ROOT, &format!("open_decision[{path}]"), "decision", &at).ok() };
        self.ev.maker = Origin::Declared;
        let Some(id) = new else { return };
        let e = &mut self.model_mut()[id];
        (e.label, e.detail, e.status) = (format!("Decide: {label}").into(), names.join(" or ").into(), Some(Status::Planned));
        if let Some(to) = subject {
            self.model_mut().edges.push(addresses(id, to, Some(Status::Planned), origin, &at));
        }
    }
}

/// The line from a decision to what it's for.
fn addresses(from: Id, to: Id, status: Option<Status>, origin: Origin, at: &Span) -> Edge {
    let line = Line::Operations;
    Edge {
        from,
        to,
        relation: "addresses".into(),
        line,
        label: Rich::default(),
        head: line.head(),
        tail: End::None,
        both: false,
        tip: Rich::default(),
        status,
        origin,
        weight: 0,
        volume: 0.0,
        unit: String::new(),
        count: 1,
        rows: (None, None),
        at: at.clone(),
    }
}
