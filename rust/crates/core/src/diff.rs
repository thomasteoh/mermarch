//! What changed between two models, and which of the changes break something
//! that relied on the old one. The order things are written in isn't a
//! difference, and neither is how a drawing is laid out.

use crate::diag::{Severity, Span};
use crate::expr::Val;
use crate::meaning;
use crate::model::*;
use crate::rich::Rich;
use crate::syntax::{Expr, Op, Part, Seg, Value};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Diff {
    pub changes: Vec<Change>,
    pub breaks: Vec<Break>,
    pub reaches: Vec<Reach>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Element,
    Column,
    Connection,
    Term,
    Entity,
    Relationship,
    Class,
    Rule,
    Waiver,
    Control,
    Pattern,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    Added,
    Removed,
    /// Only its name. Its settings may have changed as well.
    Renamed,
    Changed,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Change {
    pub what: What,
    pub how: How,
    /// Its name in the new model, or in the old one when it's gone.
    pub id: String,
    /// Its old name, when `moved` says it has a new one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// What people call it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<Setting>,
    /// In the new source, or in the old one when it's gone.
    pub at: Span,
}

/// A setting with nothing in `old` is new, and one with nothing in `new` has
/// been taken out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Setting {
    pub name: String,
    pub old: String,
    pub new: String,
}

/// Something in the new model still relies on what changed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Break {
    pub id: String,
    pub why: String,
    pub at: Span,
}

/// A class that an element didn't have before, or no longer has. It may have
/// got there by lineage, from a change somewhere else.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Reach {
    pub class: String,
    pub label: String,
    pub id: String,
    /// False when it has stopped.
    pub now: bool,
    pub at: Span,
}

/// Settings by name, as text to compare and to show.
type Facts = BTreeMap<String, String>;

pub fn diff(old: &Model, new: &Model) -> Diff {
    let mut d = Differ { old, new, to: vec![None; old.elements.len()], from: vec![None; new.elements.len()], out: Diff::default() };
    d.pair();
    d.elements();
    d.connections();
    d.named();
    d.lost();
    d.unfollowed();
    d.formulas();
    d.classes();
    d.out.breaks.sort();
    d.out.breaks.dedup();
    d.out
}

struct Differ<'a> {
    old: &'a Model,
    new: &'a Model,
    /// The same element in the other model, by position.
    to: Vec<Option<Id>>,
    from: Vec<Option<Id>>,
    out: Diff,
}

/// The ends of each part of a path, longest first: `a.b[x.y].c`, `a.b[x.y]`,
/// `a.b` and `a`. Dots inside keys and quotes don't count.
fn cuts(path: &str) -> Vec<usize> {
    let (mut out, mut deep, mut quoted, mut skip) = (vec![], 0, false, false);
    for (i, c) in path.char_indices() {
        match c {
            _ if skip => skip = false,
            '\\' if quoted => skip = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '.' if deep == 0 => out.push(i),
            '[' => {
                if deep == 0 {
                    out.push(i);
                }
                deep += 1;
            }
            ']' => deep -= 1,
            _ => {}
        }
    }
    out.push(path.len());
    out.reverse();
    out
}

impl<'a> Differ<'a> {
    /// Joins each element to itself, by its path or by `moved`.
    fn pair(&mut self) {
        let now: BTreeMap<&str, Id> = self.new.walk(ROOT).into_iter().map(|i| (self.new[i].path.as_str(), i)).collect();
        let moves: BTreeMap<&str, &str> = self.new.moves.iter().map(|m| (m.from.as_str(), m.to.as_str())).collect();
        (self.to[0], self.from[0]) = (Some(ROOT), Some(ROOT));
        let walk = self.old.walk(ROOT);
        for &i in &walk {
            if let Some(&n) = now.get(self.old[i].path.as_str()) {
                self.join(i, n);
            }
        }
        for &i in &walk {
            let mut path = self.old[i].path.clone();
            for _ in 0..moves.len().min(100) {
                if self.to[i.0 as usize].is_some() {
                    break;
                }
                // Whatever is inside something moves with it.
                let Some((n, to)) = cuts(&path).into_iter().find_map(|n| Some((n, moves.get(&path[..n])?))) else { break };
                path = format!("{to}{}", &path[n..]);
                if let Some(&n) = now.get(path.as_str()).filter(|n| self.from[n.0 as usize].is_none()) {
                    self.join(i, n);
                }
            }
        }
    }
    fn join(&mut self, a: Id, b: Id) {
        (self.to[a.0 as usize], self.from[b.0 as usize]) = (Some(b), Some(a));
    }
    fn after(&self, i: Id) -> Option<Id> {
        self.to[i.0 as usize]
    }

    /// Whether an element has a new name of its own, and not only because
    /// what it's in has one.
    fn renamed(&self, i: Id, n: Id) -> bool {
        let (a, b) = (&self.old[i], &self.new[n]);
        let up = |m: &'a Model, e: &Element| e.parent.map_or("", |p| m[p].path.as_str());
        let (from, to) = (up(self.old, a), up(self.new, b));
        let kept = a.parent.and_then(|p| self.after(p)) == b.parent;
        a.path != b.path && !(kept && a.path.strip_prefix(from) == b.path.strip_prefix(to))
    }

    /// An old path as the new model has it, so a rename alone changes nothing.
    fn carried(&self, t: &Target) -> String {
        let Some(n) = self.after(t.element) else { return t.path.clone() };
        let column = t.column.as_ref().map_or(String::new(), |_| t.path[self.old[t.element].path.len().min(t.path.len())..].to_string());
        format!("{}{column}", self.new[n].path)
    }

    fn elements(&mut self) {
        for i in self.old.walk(ROOT) {
            let a = &self.old[i];
            let Some(n) = self.after(i) else {
                self.say(What::Element, How::Removed, &a.path, &a.label, &a.at);
                continue;
            };
            let b = &self.new[n];
            let settings = compare(element(self.old, i, &|t| self.carried(t)), element(self.new, n, &|t| t.path.clone()));
            let named = self.renamed(i, n);
            if named || !settings.is_empty() {
                let how = if named { How::Renamed } else { How::Changed };
                self.out.changes.push(Change {
                    what: What::Element,
                    how,
                    id: b.path.clone(),
                    was: named.then(|| a.path.clone()),
                    label: words(&b.label),
                    settings,
                    at: b.at.clone(),
                });
            }
            if a.kind != "box" && b.kind == "box" {
                let why = format!("`{}` was `{}` and nothing declares it now, but something still points at it", b.path, a.kind);
                self.out.breaks.push(Break { id: b.path.clone(), why, at: b.at.clone() });
            }
            self.columns(i, n);
        }
        for n in self.new.walk(ROOT) {
            if self.from[n.0 as usize].is_none() {
                let b = &self.new[n];
                self.say(What::Element, How::Added, &b.path, &b.label, &b.at);
            }
        }
    }

    fn say(&mut self, what: What, how: How, id: &str, label: &Rich, at: &Span) {
        self.out.changes.push(Change { what, how, id: id.into(), was: None, label: words(label), settings: vec![], at: at.clone() });
    }

    fn columns(&mut self, i: Id, n: Id) {
        let (a, b) = (&self.old[i], &self.new[n]);
        let now: BTreeMap<String, &Field> = b.fields.iter().rev().map(|f| (f.name.to_lowercase(), f)).collect();
        let mut left: BTreeSet<&str> = now.keys().map(String::as_str).collect();
        let name = |f: &Field| Rich::from(f.name.as_str());
        for f in &a.fields {
            let low = f.name.to_lowercase();
            let id = format!("{}.{}", b.path, f.name);
            let Some(g) = now.get(&low) else {
                self.say(What::Column, How::Removed, &id, &name(f), &f.at);
                continue;
            };
            left.remove(low.as_str());
            let settings = compare(column(f, &|t| self.carried(t)), column(g, &|t| t.path.clone()));
            if !settings.is_empty() {
                self.out.changes.push(Change { what: What::Column, how: How::Changed, id, was: None, label: g.name.clone(), settings, at: g.at.clone() });
            }
        }
        for g in b.fields.iter().filter(|g| left.contains(g.name.to_lowercase().as_str())) {
            self.say(What::Column, How::Added, &format!("{}.{}", b.path, g.name), &name(g), &g.at);
        }
    }

    /// Two elements can have several connections, and nothing names one. So
    /// those that match exactly go first, then those of one relation, and then
    /// whatever is left between the same two.
    fn connections(&mut self) {
        type Ends = (Option<Id>, Option<Id>);
        let mut sets: BTreeMap<Ends, [Vec<&Edge>; 2]> = BTreeMap::new();
        let mut gone = vec![];
        // What a decision addresses and where a column comes from are settings,
        // which have been compared already.
        let said = |e: &&Edge| e.relation != "addresses" && !e.origin.is_inferred();
        for e in self.old.edges.iter().filter(said) {
            match (self.after(e.from), self.after(e.to)) {
                (Some(a), Some(b)) => sets.entry(ends(a, b, e)).or_default()[0].push(e),
                _ => gone.push(e),
            }
        }
        for e in self.new.edges.iter().filter(said) {
            sets.entry(ends(e.from, e.to, e)).or_default()[1].push(e);
        }
        let mut out = vec![];
        for e in gone {
            out.push(join(self.old, e, How::Removed, vec![]));
        }
        for [was, now] in sets.into_values() {
            // By place in the lists, so a long list of twins stays quick.
            let mut was: Vec<Option<(&Edge, Facts)>> = was.into_iter().map(|e| Some((e, line(e)))).collect();
            let mut now: Vec<Option<(&Edge, Facts)>> = now.into_iter().map(|e| Some((e, line(e)))).collect();
            let whole = |f: &Facts| f.clone();
            let relation = |f: &Facts| Facts::from([("relation".into(), f["relation"].clone())]);
            for key in [&whole as &dyn Fn(&Facts) -> Facts, &relation, &|_| Facts::new()] {
                let mut by: BTreeMap<Facts, Vec<usize>> = BTreeMap::new();
                for (k, e) in now.iter().enumerate().rev() {
                    if let Some((_, f)) = e {
                        by.entry(key(f)).or_default().push(k);
                    }
                }
                for a in &mut was {
                    let Some(k) = a.as_ref().and_then(|(_, f)| by.get_mut(&key(f))?.pop()) else { continue };
                    if let (Some((_, f)), Some((e, g))) = (a.take(), now[k].take()) {
                        let settings = compare(f, g);
                        if !settings.is_empty() {
                            out.push(join(self.new, e, How::Changed, settings));
                        }
                    }
                }
            }
            out.extend(was.into_iter().flatten().map(|(e, _)| join(self.old, e, How::Removed, vec![])));
            out.extend(now.into_iter().flatten().map(|(e, _)| join(self.new, e, How::Added, vec![])));
        }
        self.out.changes.extend(out);
    }

    /// What isn't drawn has a name of its own.
    fn named(&mut self) {
        let list = |v: &[String]| sorted(v.iter().cloned());
        let facts = |all: Vec<(&str, String)>| all.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<Facts>();
        let terms = |m: &'a Model| {
            m.terms
                .iter()
                .map(|t| (t.name.as_str(), (&t.at, facts(vec![("label", t.label.clone()), ("means", t.means.clone()), ("owner", t.owner.clone()), ("also", list(&t.also))]))))
                .collect()
        };
        let entities = |m: &'a Model| {
            m.entities
                .iter()
                .map(|t| {
                    let parent = ("kind of", t.parent.clone());
                    let all = vec![("label", t.label.clone()), ("means", t.means.clone()), ("owner", t.owner.clone()), ("key", list(&t.key)), ("domain", t.domain.clone()), parent];
                    (t.name.as_str(), (&t.at, facts(all)))
                })
                .collect()
        };
        let classes = |m: &'a Model| {
            m.classes.iter().map(|t| (t.name.as_str(), (&t.at, facts(vec![("label", t.label.clone()), ("means", t.means.clone()), ("owner", t.owner.clone())])))).collect()
        };
        self.words(What::Term, terms(self.old), terms(self.new));
        self.words(What::Entity, entities(self.old), entities(self.new));
        // One name for what's said about two entities, whichever way round it's
        // written.
        let ids = |m: &Model| -> Vec<String> {
            let id = |r: &Relationship| format!("{} {} {}", r.from, r.verb, r.to);
            m.relationships.iter().map(id).collect()
        };
        let (was, now) = (ids(self.old), ids(self.new));
        fn told<'m>(m: &'m Model, ids: &'m [String]) -> BTreeMap<&'m str, (&'m Span, Facts)> {
            let facts = |r: &Relationship, id: &str| {
                [("label", id), ("how many", r.ratio.map_or("", |x| x.word())), ("means", &r.means)].map(|(k, v)| (k.to_string(), v.to_string())).into()
            };
            m.relationships.iter().zip(ids).map(|(r, id)| (id.as_str(), (&r.at, facts(r, id)))).collect()
        }
        self.words(What::Relationship, told(self.old, &was), told(self.new, &now));
        self.words(What::Class, classes(self.old), classes(self.new));
        self.checks();
    }

    /// What decides whether a design passes. Loosening one of these changes
    /// nothing in the drawing, so it has to be said.
    fn checks(&mut self) {
        type Named<'m> = BTreeMap<String, (&'m Span, Facts)>;
        let facts = |all: Vec<(&str, String)>| all.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<Facts>();
        let every = |each: &[Each], v: &Vars| {
            let one = |e: &Each| format!("{} in {}{}", e.var, written(&e.list, v), e.cond.as_ref().map_or(String::new(), |c| format!(" where {}", written(c, v))));
            each.iter().map(one).collect::<Vec<_>>().join(", then ")
        };
        let rules = |m: &'a Model| -> Named<'a> {
            let one = |r: &'a RuleDef| {
                let needs = r.needs.iter().map(|n| written(n, &r.vars)).collect::<Vec<_>>().join(", and ");
                let severity = if r.severity == Severity::Error { "error" } else { "warning" };
                (r.name.clone(), (&r.at, facts(vec![("label", r.label.clone()), ("for", every(&r.each, &r.vars)), ("needs", needs), ("severity", severity.into())])))
            };
            m.checks.iter().map(one).collect()
        };
        let waivers = |m: &'a Model| -> Named<'a> {
            let one = |w: &'a Waiver| {
                let path = w.on.as_ref().map_or(&w.path, |t| &t.path);
                (format!("{} on {path}", w.rule), (&w.at, facts(vec![("label", String::new()), ("because", w.because.clone()), ("by", w.by.clone()), ("until", w.until.clone())])))
            };
            m.waivers.iter().map(one).collect()
        };
        let controls = |m: &'a Model| -> Named<'a> {
            let one = |c: &'a Control| {
                let evidence = sorted(c.evidence.iter().map(|e| match e {
                    Evidence::Rule(r) => r.clone(),
                    Evidence::On(t) => t.path.clone(),
                }));
                let all = vec![("label", c.label.clone()), ("framework", c.framework.clone()), ("clause", c.clause.clone()), ("owner", c.owner.clone()), ("evidence", evidence)];
                (c.name.clone(), (&c.at, facts(all)))
            };
            m.controls.iter().map(one).collect()
        };
        let patterns = |m: &'a Model| -> Named<'a> {
            let one = |p: &'a PatternDef| {
                let all = vec![("label", p.label.clone()), ("for", every(&p.each, &p.vars)), ("cost", p.cost.clone()), ("downside", p.downside.clone())];
                (p.name.clone(), (&p.at, facts(all)))
            };
            m.patterns.iter().map(one).collect()
        };
        for (what, old, new) in [
            (What::Rule, rules(self.old), rules(self.new)),
            (What::Waiver, waivers(self.old), waivers(self.new)),
            (What::Control, controls(self.old), controls(self.new)),
            (What::Pattern, patterns(self.old), patterns(self.new)),
        ] {
            self.words(what, borrowed(&old), borrowed(&new));
        }
    }

    fn words(&mut self, what: What, old: BTreeMap<&str, (&Span, Facts)>, mut new: BTreeMap<&str, (&Span, Facts)>) {
        let mut put =
            |how, id: &str, label: &str, settings, at: &Span| self.out.changes.push(Change { what, how, id: id.into(), was: None, label: label.into(), settings, at: at.clone() });
        for (id, (at, f)) in old {
            match new.remove(id) {
                None => put(How::Removed, id, &f["label"], vec![], at),
                Some((at, g)) => {
                    let label = g["label"].clone();
                    let settings = compare(f, g);
                    if !settings.is_empty() {
                        put(How::Changed, id, &label, settings, at);
                    }
                }
            }
        }
        for (id, (at, g)) in new {
            put(How::Added, id, &g["label"], vec![], at);
        }
    }

    /// A column that's gone, or whose element is, when a `from` still names it.
    fn lost(&mut self) {
        // By their last part, as a name can be written from inside something.
        let mut gone: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let paths: Vec<String> = self
            .old
            .walk(ROOT)
            .into_iter()
            .flat_map(|i| {
                let (a, n) = (&self.old[i], self.after(i));
                let missing = a.fields.iter().filter(|f| n.is_none_or(|n| self.new[n].field(&f.name).is_none()));
                let columns: Vec<String> = missing.map(|f| format!("{}.{}", a.path, f.name)).collect();
                columns.into_iter().chain(n.is_none().then(|| a.path.clone()))
            })
            .collect();
        for p in &paths {
            gone.entry(last(p)).or_default().push(p);
        }
        for n in self.new.walk(ROOT) {
            let e = &self.new[n];
            for f in &e.fields {
                for l in &f.lost {
                    let was = |p: &&&str| **p == l || p.strip_suffix(l.as_str()).is_some_and(|x| x.ends_with('.')) || l.strip_suffix(**p).is_some_and(|x| x.ends_with('.'));
                    if let Some(p) = gone.get(last(l)).and_then(|all| all.iter().find(was)) {
                        let id = format!("{}.{}", e.path, f.name);
                        self.out.breaks.push(Break { why: format!("`{id}` still comes from `{p}`, which is gone"), id, at: f.at.clone() });
                    }
                }
            }
        }
    }

    /// A column whose type or unit changed, when one built from it stayed as
    /// it was.
    fn unfollowed(&mut self) {
        for n in self.new.walk(ROOT) {
            for f in &self.new[n].fields {
                let before = self.from[n.0 as usize].and_then(|i| self.old[i].field(&f.name));
                for t in &f.from {
                    let Some((name, i)) = t.column.as_ref().zip(self.from[t.element.0 as usize]) else { continue };
                    let (Some(a), Some(b), Some(before)) = (self.old[i].field(name), self.new[t.element].field(name), before) else { continue };
                    let id = format!("{}.{}", self.new[n].path, f.name);
                    let what = if tighter(&a.kind, &b.kind) && before.kind == f.kind {
                        ("type", &a.kind, &b.kind)
                    } else if !a.unit.is_empty() && !a.unit.eq_ignore_ascii_case(&b.unit) && before.unit == f.unit {
                        ("unit", &a.unit, &b.unit)
                    } else {
                        continue;
                    };
                    let new = if what.2.is_empty() { "nothing" } else { what.2 };
                    self.out.breaks.push(Break { why: format!("`{id}` comes from `{}`, whose {} went from `{}` to `{new}`", t.path, what.0, what.1), id, at: f.at.clone() });
                }
            }
        }
    }

    fn classes(&mut self) {
        let names = |m: &'a Model| m.classes.iter().map(|c| (c.name.as_str(), c.label.as_str())).collect::<BTreeMap<_, _>>();
        let (before, after) = (names(self.old), names(self.new));
        let has = |m: &'a Model, i: Id| m[i].classes.iter().map(|c| c.class.as_str()).collect::<BTreeSet<_>>();
        for n in self.new.walk(ROOT) {
            let e = &self.new[n];
            let (was, is) = (self.from[n.0 as usize].map(|i| has(self.old, i)).unwrap_or_default(), has(self.new, n));
            for class in was.symmetric_difference(&is) {
                let label = after.get(class).or(before.get(class)).unwrap_or(class);
                self.out.reaches.push(Reach { class: class.to_string(), label: label.to_string(), id: e.path.clone(), now: is.contains(class), at: e.at.clone() });
            }
        }
    }

    /// A formula that has lost a name it had.
    fn formulas(&mut self) {
        let had: BTreeSet<(Id, String)> = meaning::missing(self.old).into_iter().flat_map(|(i, v)| v.into_iter().map(move |x| (i, x))).collect();
        for (n, names) in meaning::missing(self.new) {
            let e = &self.new[n];
            let Some(i) = self.from[n.0 as usize].filter(|i| self.old[*i].formula == e.formula) else { continue };
            for x in names.into_iter().filter(|x| !had.contains(&(i, x.clone()))) {
                self.out.breaks.push(Break {
                    id: e.path.clone(),
                    why: format!("the formula of `{}` still uses `{x}`, which nothing feeding it has now", e.path),
                    at: e.at.clone(),
                });
            }
        }
    }
}

fn last(path: &str) -> &str {
    let cut = cuts(path).into_iter().find(|&n| n < path.len() && path[n..].starts_with('.'));
    cut.map_or(path, |n| &path[n + 1..])
}

/// Whether a value that fitted the old type might not fit the new one.
fn tighter(old: &str, new: &str) -> bool {
    let read = |s: &str| {
        let s = s.to_lowercase();
        let (word, rest) = s.split_once('(').unwrap_or((&s, ""));
        let sizes: Vec<u32> = rest.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
        (word.trim().to_string(), sizes)
    };
    let ((a, was), (b, now)) = (read(old), read(new));
    const WIDER: &[&[&str]] = &[&["tinyint", "smallint", "int", "integer", "bigint", "long"], &["float", "double"]];
    if a != b {
        let place = |w: &str| WIDER.iter().enumerate().find_map(|(i, l)| l.iter().position(|x| *x == w).map(|k| (i, k)));
        return !matches!((place(&a), place(&b)), (Some(a), Some(b)) if a.0 == b.0 && a.1 <= b.1);
    }
    match (&was[..], &now[..]) {
        (_, []) => false,
        // More places after the point leave fewer before it.
        ([p, s], [q, t]) => t < s || q.saturating_sub(*t) < p.saturating_sub(*s),
        ([p], [q]) => q < p,
        _ => true,
    }
}

/// A label without the marks of what it cites, which are letters given out in
/// order and change with any other reference.
fn words(r: &Rich) -> String {
    let text = if r.runs.iter().any(|r| r.cite.is_some()) { r.runs.iter().filter(|r| r.cite.is_none()).map(|r| r.text.as_str()).collect() } else { r.plain.clone() };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cites(list: &[&Rich]) -> String {
    sorted(list.iter().flat_map(|r| &r.runs).filter_map(|r| r.cite.clone()))
}

fn sorted(list: impl IntoIterator<Item = String>) -> String {
    list.into_iter().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ")
}

fn marks<'a>(list: impl IntoIterator<Item = &'a Mark>) -> String {
    sorted(list.into_iter().map(|c| c.class.clone()))
}

fn show(v: &PropValue) -> String {
    match v {
        PropValue::Yes(b) => if *b { "yes" } else { "no" }.into(),
        PropValue::Number(n) => n.to_string(),
        PropValue::Text(s) => s.clone(),
        PropValue::List(l) => l.iter().map(show).collect::<Vec<_>>().join(", "),
    }
}

fn element(m: &Model, i: Id, path: &dyn Fn(&Target) -> String) -> Facts {
    let e = &m[i];
    let place = |list: &[String], n: Option<usize>| n.and_then(|n| list.get(n)).cloned().unwrap_or_default();
    let mut f = Facts::new();
    let mut put = |k: &str, v: String| drop(f.insert(k.into(), v));
    put("kind", e.kind.clone());
    put("label", words(&e.label));
    put("detail", words(&e.detail));
    put("tip", words(&e.tip));
    put("ref", cites(&[&e.label, &e.detail, &e.tip]));
    put("meta", e.meta.clone());
    put("product", e.product.clone());
    put("icon", e.icon.clone());
    put("picture", e.picture.as_ref().map_or(String::new(), |p| p.0.clone()));
    put("tone", e.tone.map_or("", |t| t.word()).into());
    put("status", e.status.map_or("live", |s| s.word()).into());
    put("layer", e.layer.clone());
    put("domain", e.domain.clone());
    put("owner", e.owner.clone());
    put("tag", sorted(e.tags.iter().cloned()));
    // `reaches` tells of a class that came by lineage.
    put("class", marks(e.classes.iter().filter(|c| !c.origin.is_inferred())));
    put("grain", sorted(e.grain.iter().cloned()));
    put("formula", e.formula.clone());
    put("means", e.term.clone());
    put("unit", e.unit.clone());
    put("column", place(&m.ask.columns, e.column));
    put("band", place(&m.ask.bands, e.band));
    put("look", e.style.look.map_or("", |l| l.word()).into());
    put("shape", e.style.shape.map_or("", |l| l.word()).into());
    put("style", sorted(e.style.names.iter().cloned()));
    e.props.iter().for_each(|(k, p)| put(k, show(&p.value)));
    if let Some(d) = m.decisions.iter().find(|d| d.element == i) {
        put("choose", sorted(d.choose.iter().cloned()));
        put("over", sorted(d.over.iter().cloned()));
        put("because", d.because.clone());
        put("addresses", sorted(d.addresses.iter().map(path)));
    }
    f
}

fn column(c: &Field, path: &dyn Fn(&Target) -> String) -> Facts {
    let yes = |b: bool| if b { "yes" } else { "" }.to_string();
    [
        ("type", c.kind.clone()),
        ("key", yes(c.key)),
        ("entity", c.entity.clone()),
        ("unit", c.unit.clone()),
        ("means", c.term.clone()),
        ("note", c.note.clone()),
        ("null", c.null.clone()),
        ("values", sorted(c.values.iter().cloned())),
        ("balance", yes(c.balance)),
        ("class", marks(&c.classes)),
        ("from", if c.made { "none".into() } else { sorted(c.from.iter().map(path)) }),
        ("how", c.how.clone()),
        ("masks", sorted(c.masks.iter().cloned())),
        ("watermark", yes(c.watermark)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

/// `a <-> b` is the same as `b <-> a`.
fn ends(a: Id, b: Id, e: &Edge) -> (Option<Id>, Option<Id>) {
    if e.both && b < a { (Some(b), Some(a)) } else { (Some(a), Some(b)) }
}

fn line(e: &Edge) -> Facts {
    let amount = |v: String| if v == "0" { String::new() } else { v };
    let status = e.status.map_or("live", |s| s.word()).to_string();
    // As people write it, unless that would round it.
    let said = crate::eval::say_amount(e.volume, &e.unit);
    let exact = crate::eval::amount(&said).is_some_and(|(v, _)| v == e.volume);
    let volume = match e.volume {
        0.0 => String::new(),
        _ if exact => said,
        v => format!("{v} {}", e.unit).trim().to_string(),
    };
    [
        ("relation", e.relation.clone()),
        ("label", words(&e.label)),
        ("tip", words(&e.tip)),
        ("ref", cites(&[&e.label, &e.tip])),
        ("status", status),
        ("head", e.head.word().into()),
        ("tail", e.tail.word().into()),
        ("both ways", if e.both { "yes".into() } else { String::new() }),
        ("weight", amount(e.weight.to_string())),
        ("volume", volume),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

fn join(m: &Model, e: &Edge, how: How, settings: Vec<Setting>) -> Change {
    Change { what: What::Connection, how, id: format!("{} {} {}", m[e.from].path, e.arrow(), m[e.to].path), was: None, label: words(&e.label), settings, at: e.at.clone() }
}

fn borrowed<'n, 'm>(all: &'n BTreeMap<String, (&'m Span, Facts)>) -> BTreeMap<&'n str, (&'m Span, Facts)> {
    all.iter().map(|(k, (at, f))| (k.as_str(), (*at, f.clone()))).collect()
}

/// An expression as people write it, with the value of anything from a `let`,
/// since changing that changes the rule.
fn written(e: &Expr, vars: &Vars) -> String {
    let all = |l: &[Expr], by: &str| l.iter().map(|x| written(x, vars)).collect::<Vec<_>>().join(by);
    match &e.value {
        Value::Str(parts) => {
            let part = |p: &Part| match p {
                Part::Text(s) => s.clone(),
                Part::Hole(s) => format!("{{{s}}}"),
            };
            format!("'{}'", parts.iter().map(part).collect::<String>())
        }
        Value::Path(p) => match (&p[..], vars.0.get(&p[0])) {
            ([_], Some(v)) => value(v),
            _ => p.join("."),
        },
        Value::Named(r) => {
            let seg = |s: &Seg| if s.index.is_empty() { written(&s.name, vars) } else { format!("{}[{}]", written(&s.name, vars), all(&s.index, ",")) };
            r.segs.iter().map(seg).collect::<Vec<_>>().join(".").replace('\'', "")
        }
        Value::List(l) => format!("[{}]", all(l, ", ")),
        Value::Record(r) => format!("{{{}}}", r.iter().map(|(k, x)| format!("{k}: {}", written(x, vars))).collect::<Vec<_>>().join(", ")),
        Value::Call(name, args) => format!("{name}({})", all(args, ", ")),
        Value::Every(kind) => format!("every {kind}"),
        Value::All(l) => format!("({})", all(l, " and ")),
        Value::Any(l) => format!("({})", all(l, " or ")),
        Value::Not(x) => format!("not {}", written(x, vars)),
        Value::Test(t) => {
            let op = match &t.1 {
                Op::Eq => "==",
                Op::Ne => "!=",
                Op::Lt => "<",
                Op::Le => "<=",
                Op::Gt => ">",
                Op::Ge => ">=",
                Op::Has => "has",
                Op::Is => "is",
                Op::Relation(r) => r,
            };
            format!("{} {op} {}", written(&t.0, vars), written(&t.2, vars))
        }
    }
}

fn value(v: &Val) -> String {
    match v {
        Val::S(s) => format!("'{s}'"),
        Val::L(l, _) => format!("[{}]", l.iter().map(value).collect::<Vec<_>>().join(", ")),
        Val::R(r, _) => format!("{{{}}}", r.iter().map(|(k, x)| format!("{k}: {}", value(x))).collect::<Vec<_>>().join(", ")),
        _ => String::new(),
    }
}

fn compare(mut old: Facts, new: Facts) -> Vec<Setting> {
    let mut out: Vec<Setting> = vec![];
    for (name, new) in new {
        let old = old.remove(&name).unwrap_or_default();
        if old != new {
            out.push(Setting { name, old, new });
        }
    }
    out.extend(old.into_iter().filter(|(_, v)| !v.is_empty()).map(|(name, old)| Setting { name, old, new: String::new() }));
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

impl What {
    pub fn word(self) -> &'static str {
        ["element", "column", "connection", "term", "entity", "relationship", "class", "rule", "waiver", "control", "pattern"][self as usize]
    }
}

impl std::fmt::Display for Diff {
    /// One line for each change, then what breaks, then how many of each.
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.changes.is_empty() && self.breaks.is_empty() && self.reaches.is_empty() {
            return writeln!(f, "Nothing changed");
        }
        for c in &self.changes {
            let sign = ['+', '-', '>', '~'][c.how as usize];
            let mut s = format!("{sign} {} {}", c.what.word(), c.was.as_ref().unwrap_or(&c.id));
            if c.how == How::Renamed {
                let _ = write!(s, " is now {}", c.id);
            }
            if matches!(c.how, How::Added | How::Removed) && !c.label.is_empty() && c.what != What::Column {
                let _ = write!(s, " \"{}\"", c.label);
            }
            let settings: Vec<String> = c.settings.iter().map(Setting::to_string).collect();
            if !settings.is_empty() {
                let _ = write!(s, ": {}", settings.join("; "));
            }
            writeln!(f, "{s}")?;
        }
        for r in &self.reaches {
            writeln!(f, "* {} {} `{}`", inside(&r.label), if r.now { "now reaches" } else { "no longer reaches" }, r.id)?;
        }
        for b in &self.breaks {
            writeln!(f, "! {}", b.why)?;
        }
        let count = |h: How| self.changes.iter().filter(|c| c.how == h).count();
        let all = [(How::Added, "added"), (How::Removed, "removed"), (How::Renamed, "renamed"), (How::Changed, "changed")];
        let all: Vec<String> = all.iter().map(|(h, w)| format!("{} {w}", count(*h))).collect();
        writeln!(f, "\n{}, {} broken", all.join(", "), self.breaks.len())
    }
}

/// A label as it reads inside a sentence, so `Personal data` loses its capital
/// and `PII` doesn't.
fn inside(label: &str) -> String {
    let mut c = label.chars();
    match (c.next(), c.next()) {
        (Some(a), Some(b)) if b.is_lowercase() => a.to_lowercase().chain(label.chars().skip(1)).collect(),
        _ => label.into(),
    }
}

impl std::fmt::Display for Setting {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let text = |s: &str| if s.contains(' ') { format!("\"{s}\"") } else { s.to_string() };
        if self.name == "from" {
            return match (self.old.is_empty(), self.new.is_empty()) {
                (true, _) => write!(f, "comes from {}", self.new),
                (_, true) => write!(f, "no longer comes from {}", self.old),
                _ => write!(f, "comes from {}, now {}", self.old, self.new),
            };
        }
        match (self.old.is_empty(), self.new.is_empty()) {
            (true, _) => write!(f, "{} set to {}", self.name, text(&self.new)),
            (_, true) => write!(f, "{} taken out, was {}", self.name, text(&self.old)),
            _ => write!(f, "{} from {} to {}", self.name, text(&self.old), text(&self.new)),
        }
    }
}
