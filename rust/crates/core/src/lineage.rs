//! Follows data from where it starts to where it's used, and reasons from a
//! resource up to what it's for. They're two different walks, over
//! the same sort of graph.
//!
//! Every element is two points: what arrives at it, and what leaves it. A line
//! to a container arrives at everything inside, and a line from one leaves
//! everything inside. With one point for both, two elements in a container
//! would seem to feed each other. Every column is a point as well. A column
//! that says `from` has only those sources. Any other column gets whatever
//! arrives at its dataset, which is coarse.

use crate::diag::Diagnostic;
use crate::expr::column_path;
use crate::kinds::{End, Follow, Line, Show, View};
use crate::meaning;
use crate::model::*;
use crate::stage::Stage;
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

/// Something a walk reached.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub element: Id,
    /// The columns it reached. None are named when it's the whole element.
    pub columns: Vec<String>,
    /// Columns it might reach as well, when others are known for certain.
    pub maybe: Vec<String>,
    pub steps: usize,
    /// The relation of the last step, `from` for a column mapping, or `inside`
    /// for something in a container that was reached.
    pub by: &'static str,
    /// Where the last step came from.
    pub next_to: Target,
    /// Whether any step was known only for a whole dataset.
    pub coarse: bool,
}

/// What feeds something, or what it feeds, nearest first.
#[derive(Clone, Debug)]
pub struct Traced {
    pub of: Target,
    pub up: bool,
    pub found: Vec<Found>,
    /// Pipelines and the like that lie between, when columns say more about
    /// the path than the lines do.
    pub through: Vec<Id>,
    /// Positions in `Model::edges` of the lines on the way.
    pub lines: Vec<usize>,
}

/// Why something is there, nearest reason first.
#[derive(Clone, Debug)]
pub struct Reasons {
    pub of: Target,
    pub found: Vec<Found>,
    pub lines: Vec<usize>,
}

/// What a change to something could touch.
#[derive(Clone, Debug)]
pub struct Impact {
    pub of: Target,
    /// What runs on it or is stored in it.
    pub rests: Vec<Found>,
    /// What data from it, or from those, reaches.
    pub found: Vec<Found>,
    /// Who to tell, by name, with what they own.
    pub owners: Vec<(String, Vec<Id>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Hop {
    /// Between points of the same element, or out to the container around it.
    Part,
    /// Into what a container holds.
    Inside,
    /// `from` with a column.
    Column,
    /// `from` with a whole dataset.
    Whole,
    /// A line, by its position in the model.
    Line(u32),
    /// Something said in a setting.
    Said(&'static str),
}

impl Hop {
    fn counts(self) -> bool {
        !matches!(self, Hop::Part | Hop::Inside)
    }
}

const NONE: u32 = u32::MAX;

/// Links by the point they start from.
struct Links {
    at: Vec<u32>,
    to: Vec<(u32, Hop)>,
}

impl Links {
    fn new(points: usize, all: impl Iterator<Item = (u32, u32, Hop)> + Clone) -> Self {
        let mut at = vec![0u32; points + 1];
        all.clone().for_each(|l| at[l.0 as usize + 1] += 1);
        (0..points).for_each(|i| at[i + 1] += at[i]);
        let mut free = at.clone();
        let mut to = vec![(0, Hop::Part); at[points] as usize];
        for (from, other, hop) in all {
            let place = &mut free[from as usize];
            to[*place as usize] = (other, hop);
            *place += 1;
        }
        Self { at, to }
    }
    fn of(&self, p: u32) -> &[(u32, Hop)] {
        &self.to[self.at[p as usize] as usize..self.at[p as usize + 1] as usize]
    }
}

/// How to walk.
#[derive(Clone, Copy)]
struct Way {
    up: bool,
    /// Whether whatever arrives at an element leaves it too, even when its
    /// columns say otherwise. A question about a whole dataset goes by lines.
    whole: bool,
    /// Whether to pass through columns at all.
    columns: bool,
}

struct Graph<'a> {
    m: &'a Model,
    /// Where each element's columns start.
    base: Vec<u32>,
    /// The element each column is in.
    holder: Vec<Id>,
    /// Points past the columns, which stand for nothing in the drawing.
    extra: usize,
    next: Links,
    prev: Links,
    /// Whether a line to the container around it is about this element too.
    held: Vec<bool>,
    /// Lines to a metric whose formula names every column it takes. Those say
    /// more than the line. Empty when there are none.
    told: Vec<bool>,
}

fn arrives(i: Id) -> u32 {
    i.0 * 2
}
fn leaves(i: Id) -> u32 {
    i.0 * 2 + 1
}

impl<'a> Graph<'a> {
    fn empty(m: &'a Model, columns: bool) -> Self {
        let (mut base, mut holder) = (Vec::with_capacity(m.elements.len()), Vec::new());
        for (i, e) in m.elements.iter().enumerate() {
            base.push((m.elements.len() * 2 + holder.len()) as u32);
            if columns {
                holder.extend(std::iter::repeat_n(Id(i as u32), e.fields.len()));
            }
        }
        let none = || Links { at: vec![], to: vec![] };
        Self { m, base, holder, extra: 0, next: none(), prev: none(), held: vec![true; m.elements.len()], told: vec![] }
    }

    fn points(&self) -> usize {
        self.m.elements.len() * 2 + self.holder.len() + self.extra
    }

    fn link(mut self, all: Vec<(u32, u32, Hop)>) -> Self {
        self.prev = Links::new(self.points(), all.iter().map(|&(a, b, h)| (b, a, h)));
        self.next = Links::new(self.points(), all.into_iter());
        self
    }

    /// Where data goes, from lines and from what columns say.
    fn data(m: &'a Model) -> Self {
        let mut g = Self::empty(m, true);
        // Data doesn't come to rest in a goal or a policy.
        for (i, e) in m.elements.iter().enumerate() {
            g.held[i] = !(e.is_leaf() && matches!(e.layer.as_str(), "intent" | "business" | "governance"));
        }
        let mut all = Vec::new();
        for (k, e) in m.edges.iter().enumerate().filter(|(_, e)| carries(e)) {
            let (a, b) = e.flow();
            all.push((leaves(a), arrives(b), Hop::Line(k as u32)));
            if e.both {
                all.push((leaves(b), arrives(a), Hop::Line(k as u32)));
            }
        }
        // Columns by name, for a dataset that others name many times.
        let mut names: BTreeMap<Id, BTreeMap<String, u32>> = BTreeMap::new();
        for i in m.walk(ROOT) {
            let (i, e) = (i.0 as usize, &m[i]);
            for (k, f) in e.fields.iter().enumerate() {
                for t in &f.from {
                    let column = t.column.as_ref().and_then(|c| {
                        // Looking through a short list beats keeping an index.
                        if m[t.element].fields.len() < 20 {
                            return m[t.element].fields.iter().position(|f| f.name.eq_ignore_ascii_case(c)).map(|k| k as u32);
                        }
                        let all = names.entry(t.element).or_insert_with(|| {
                            let list = m[t.element].fields.iter().enumerate().rev();
                            list.map(|(k, f)| (f.name.to_ascii_lowercase(), k as u32)).collect()
                        });
                        all.get(&c.to_ascii_lowercase()).copied()
                    });
                    let (from, hop) = column.map_or((leaves(t.element), Hop::Whole), |c| (g.base[t.element.0 as usize] + c, Hop::Column));
                    all.push((from, g.base[i] + k as u32, hop));
                }
            }
        }
        let mut exact = BTreeSet::new();
        for (i, used, sure) in meaning::uses(m) {
            all.extend(used.into_iter().map(|(from, k)| (k.map_or(leaves(from), |k| g.base[from.0 as usize] + k as u32), arrives(i), Hop::Said("formula"))));
            exact.extend((sure && m[i].fields.is_empty() && m[i].is_leaf()).then_some(i));
        }
        if !exact.is_empty() {
            g.told = m.edges.iter().map(|e| !e.both && exact.contains(&e.flow().1)).collect();
        }
        g.link(all)
    }

    /// From each thing to what it's there for. `rests` keeps only what runs on
    /// something or is stored in it.
    fn reasons(m: &'a Model, rests: bool) -> Self {
        let mut g = Self::empty(m, false);
        let mut all = Vec::new();
        for (k, e) in m.edges.iter().enumerate() {
            if e.relation == "addresses" {
                if !rests {
                    all.push((leaves(e.to), arrives(e.from), Hop::Line(k as u32)));
                    if matches!(m[e.to].layer.as_str(), "intent" | "business") {
                        all.push((leaves(e.from), arrives(e.to), Hop::Line(k as u32)));
                    }
                }
                continue;
            }
            let under = matches!(e.relation.as_str(), "runs_on" | "stored_in");
            if !e.rel().is_some_and(|r| r.follow == Follow::Realisation) || (rests && !under) {
                continue;
            }
            // A resource is there for what's on it, and that for its need.
            let (thing, why) = if under || e.relation == "applies_to" { (e.to, e.from) } else { (e.from, e.to) };
            all.push((leaves(thing), arrives(why), Hop::Line(k as u32)));
        }
        if !rests {
            // One point for each pattern, because many decisions can choose it
            // and it can make many things.
            let mut patterns: BTreeMap<&str, u32> = BTreeMap::new();
            // An environment can leave a decision out.
            let tree = m.spans();
            let first = g.points() as u32;
            for d in m.decisions.iter().filter(|d| tree.has(d.element)) {
                for name in &d.choose {
                    let n = first + patterns.len() as u32;
                    let p = *patterns.entry(name).or_insert(n);
                    all.push((p, arrives(d.element), Hop::Said("chooses")));
                }
            }
            for &i in &tree.order {
                if let Origin::Generated { from, .. } = &m[i].origin
                    && let Some(&p) = patterns.get(from.as_str())
                {
                    all.push((leaves(i), p, Hop::Part));
                }
            }
            g.extra = patterns.len();
        }
        g.link(all)
    }

    /// The element a point is in, and which of its columns it is.
    fn place(&self, p: u32) -> Option<(Id, Option<usize>)> {
        let n = self.m.elements.len();
        let p = p as usize;
        if p < n * 2 {
            return Some((Id(p as u32 / 2), None));
        }
        let i = *self.holder.get(p - n * 2)?;
        Some((i, Some(p - self.base[i.0 as usize] as usize)))
    }

    fn columns(&self, i: Id) -> std::ops::Range<u32> {
        let from = self.base[i.0 as usize];
        let n = if self.holder.is_empty() { 0 } else { self.m[i].fields.len() };
        from..from + n as u32
    }

    fn target(&self, p: u32) -> Target {
        let (element, k) = self.place(p).unwrap_or((ROOT, None));
        match k {
            Some(k) => Target { element, column: Some(self.m[element].fields[k].name.clone()), path: column_path(self.m, element, k) },
            None => Target { element, column: None, path: self.m[element].path.clone() },
        }
    }

    /// Whether what arrives at an element also leaves it, with no columns or
    /// contents to say more.
    fn passes(&self, i: Id) -> bool {
        self.columns(i).is_empty() && !self.m[i].children.iter().any(|c| self.held[c.0 as usize])
    }

    /// Every step from a point.
    fn steps(&self, p: u32, way: Way, out: &mut Vec<(u32, Hop)>) {
        out.clear();
        let Some((i, k)) = self.place(p) else {
            out.extend(if way.up { self.prev.of(p) } else { self.next.of(p) });
            return;
        };
        let e = &self.m[i];
        let open = |k: &u32| way.whole || e.fields[(k - self.base[i.0 as usize]) as usize].open();
        let kids = |point: fn(Id) -> u32| e.children.iter().filter(|c| self.held[c.0 as usize]).map(move |&c| (point(c), Hop::Inside));
        let around = |point: fn(Id) -> u32| e.parent.filter(|&p| p != ROOT && self.held[i.0 as usize]).map(|p| (point(p), Hop::Part));
        let columns = || if way.columns { self.columns(i) } else { 0..0 };
        let arriving = p == arrives(i);
        match (k, arriving, way.up) {
            (Some(_), _, false) => out.push((leaves(i), Hop::Part)),
            (Some(_), _, true) => out.extend(open(&p).then_some((arrives(i), Hop::Part))),
            (None, true, false) => {
                out.extend(kids(arrives));
                out.extend(columns().filter(open).map(|c| (c, Hop::Part)));
                out.extend((way.whole || self.passes(i)).then_some((leaves(i), Hop::Part)));
            }
            (None, true, true) => out.extend(around(arrives)),
            (None, false, false) => out.extend(around(leaves)),
            (None, false, true) => {
                out.extend(kids(leaves));
                out.extend(columns().map(|c| (c, Hop::Part)));
                out.extend((way.whole || self.passes(i)).then_some((arrives(i), Hop::Part)));
            }
        }
        let links = if way.up { self.prev.of(p) } else { self.next.of(p) };
        let told = |h: &Hop| matches!(h, Hop::Line(k) if way.columns && !way.whole && self.told.get(*k as usize) == Some(&true));
        out.extend(links.iter().filter(|(to, h)| (way.columns || !self.is_column(*to)) && !told(h)));
    }

    fn is_column(&self, p: u32) -> bool {
        (p as usize).checked_sub(self.m.elements.len() * 2).is_some_and(|k| k < self.holder.len())
    }

    /// Whether a step loses track of which column it is.
    fn blurs(&self, from: u32, to: u32, hop: Hop) -> bool {
        let column = |p: u32| self.is_column(p);
        let arriving = |p: u32| !column(p) && p.is_multiple_of(2);
        match hop {
            Hop::Whole | Hop::Line(_) => true,
            // Between a column and what arrives at its dataset.
            Hop::Part => (column(to) && arriving(from)) || (column(from) && arriving(to)),
            _ => false,
        }
    }

    /// An element, everything in it and all their columns, for a walk to
    /// start from.
    fn all_of(&self, i: Id, up: bool) -> Vec<Start> {
        let point = if up { arrives } else { leaves };
        let inside = std::iter::once(i).chain(self.m.walk(i));
        inside.flat_map(|i| std::iter::once(point(i)).chain(self.columns(i))).map(|p| (p, NONE, Hop::Part)).collect()
    }

    /// Visits everything that can be reached, each point once. Exact paths
    /// come before coarse ones, and short ones before long ones. Loops end
    /// because nothing is visited twice.
    fn walk(&self, w: &mut Walk, starts: &[Start], way: Way, shut: &dyn Fn(u32) -> bool, work: &mut usize) {
        w.fresh(self.points());
        let mut todo: BinaryHeap<_> = starts.iter().map(|&(p, prev, hop)| Reverse((false, 0, p, prev, hop))).collect();
        let mut near = Vec::new();
        while let Some(Reverse((coarse, steps, p, prev, hop))) = todo.pop() {
            if w.at(p).is_some() {
                continue;
            }
            if *work == 0 {
                return;
            }
            // What starts the walk speaks for itself, whatever put it there.
            let root = w.at(prev).filter(|_| steps > 0 || hop == Hop::Part).map_or(p, |s| s.root);
            w.set(p, Seen { prev, hop, coarse, steps, root });
            self.steps(p, way, &mut near);
            *work = work.saturating_sub(1 + near.len());
            for &(to, hop) in &near {
                if w.at(to).is_none() && !shut(to) {
                    todo.push(Reverse((coarse || (way.columns && self.blurs(p, to, hop)), steps + u32::from(hop.counts()), to, p, hop)));
                }
            }
        }
    }

    /// Lines that leave a point on one walk and arrive at a point on the other.
    fn lines(&self, from: &Walk, to: &Walk) -> impl Iterator<Item = usize> {
        let points = 0..self.m.elements.len() as u32;
        let left = points.map(|i| leaves(Id(i))).filter(|&p| from.at(p).is_some());
        left.flat_map(|p| self.next.of(p)).filter(|(p, _)| to.at(*p).is_some()).filter_map(|(_, h)| match h {
            Hop::Line(k) => Some(*k as usize),
            _ => None,
        })
    }

    /// Inferred lines between elements whose columns a walk went between.
    fn mapped(&self, w: &Walk) -> Vec<usize> {
        let mine = |e: &Edge| e.origin.is_inferred() && e.relation == "data";
        if !self.m.edges.iter().any(mine) {
            return vec![];
        }
        let mut pairs = BTreeSet::new();
        for &p in &w.order {
            let to = self.next.of(p).iter().filter(|(q, h)| matches!(h, Hop::Column | Hop::Whole) && w.at(*q).is_some());
            pairs.extend(to.filter_map(|(q, _)| Some((self.place(p)?.0, self.place(*q)?.0))));
        }
        self.m.edges.iter().enumerate().filter(|(_, e)| mine(e) && pairs.contains(&(e.from, e.to))).map(|(k, _)| k).collect()
    }

    /// What a walk found, apart from what it started from.
    fn found(&self, w: &Walk, way: Way, skip: &BTreeSet<Id>, start: Option<u32>) -> Vec<Found> {
        let mut out: Vec<(Found, usize)> = Vec::new();
        let mut place: BTreeMap<Id, usize> = BTreeMap::new();
        for &p in &w.order {
            let Some((i, k)) = self.place(p) else { continue };
            // Going down, a dataset is reached when something arrives. With
            // columns that all come from elsewhere, nothing really does.
            let reached = match k {
                Some(_) => Some(p) != start,
                None => (p == leaves(i)) == way.up && (way.up || way.whole || self.columns(i).is_empty()),
            };
            let Some(s) = w.at(p).filter(|_| reached && !skip.contains(&i)) else { continue };
            let n = *place.entry(i).or_insert(out.len());
            if n == out.len() {
                let (by, next_to) = self.last(w, p);
                out.push((Found { element: i, columns: vec![], maybe: vec![], steps: s.steps as usize, by, next_to, coarse: s.coarse }, 0));
            }
            if let Some(k) = k {
                let (f, seen) = &mut out[n];
                *seen += 1;
                // Exact ones come first, so any doubt is about the rest.
                let list = if f.coarse == s.coarse { &mut f.columns } else { &mut f.maybe };
                list.push(self.m[i].fields[k].name.clone());
            }
        }
        for (f, seen) in &mut out {
            if f.coarse && *seen == self.m[f.element].fields.len() {
                f.columns.clear();
            }
        }
        let mut out: Vec<Found> = out.into_iter().map(|o| o.0).collect();
        out.sort_by_key(|f| f.steps);
        out
    }

    /// Keeps the doubtful columns that something really could reach. A question
    /// about a whole dataset goes by lines, even past columns that say where
    /// they come from, so this walks again by what the columns say.
    fn doubt(&self, found: &mut [Found], starts: &[Start], way: Way) {
        if !way.whole || found.iter().all(|f| f.maybe.is_empty()) {
            return;
        }
        // Nothing arrives at a dataset except through its columns.
        let real = |p: u32| !way.up || self.is_column(p) || self.place(p).is_none_or(|(i, _)| self.columns(i).is_empty());
        let starts: Vec<Start> = starts.iter().copied().filter(|s| real(s.0)).collect();
        let mut w = Walk::default();
        self.walk(&mut w, &starts, Way { whole: false, ..way }, &never, &mut { usize::MAX });
        for f in found {
            let (e, base) = (&self.m[f.element], self.base[f.element.0 as usize]);
            f.maybe.retain(|c| e.fields.iter().position(|x| x.name == *c).is_some_and(|k| w.at(base + k as u32).is_some()));
        }
    }

    /// The step that led to a point's element, and where it came from.
    fn last(&self, w: &Walk, mut p: u32) -> (&'static str, Target) {
        while let Some(s) = w.at(p).filter(|s| s.prev != NONE) {
            p = s.prev;
            let by = match s.hop {
                Hop::Part => continue,
                Hop::Inside => "inside",
                Hop::Column | Hop::Whole => "from",
                Hop::Line(k) => self.m.edges[k as usize].rel().map_or("", |r| r.name),
                Hop::Said(word) => word,
            };
            // A pattern isn't a place, so what it made is named instead.
            while let (None, Some(s)) = (self.place(p), w.at(p)) {
                p = s.prev;
            }
            return (by, self.target(p));
        }
        ("", self.target(p))
    }
}

/// Whether data moves along a line that the source says. An inferred one only
/// draws what a column's `from` said already.
pub(crate) fn carries(e: &Edge) -> bool {
    !e.origin.is_inferred() && e.rel().is_some_and(|r| r.follow == Follow::Data)
}

/// A point to start from, with what led to it.
type Start = (u32, u32, Hop);

#[derive(Clone, Copy)]
struct Seen {
    prev: u32,
    hop: Hop,
    coarse: bool,
    steps: u32,
    /// The point the path started from.
    root: u32,
}

/// Where a walk has been. It can be used again without clearing it all.
#[derive(Default)]
struct Walk {
    seen: Vec<Option<Seen>>,
    order: Vec<u32>,
}

impl Walk {
    fn fresh(&mut self, points: usize) {
        for p in self.order.drain(..) {
            self.seen[p as usize] = None;
        }
        self.seen.resize(points, None);
    }
    fn at(&self, p: u32) -> Option<Seen> {
        self.seen.get(p as usize).copied().flatten()
    }
    fn set(&mut self, p: u32, s: Seen) {
        self.seen[p as usize] = Some(s);
        self.order.push(p);
    }
}

fn never(_: u32) -> bool {
    false
}

/// An element with everything in it and around it.
fn family(m: &Model, i: Id) -> BTreeSet<Id> {
    std::iter::successors(Some(i), |p| m[*p].parent).chain(m.walk(i)).collect()
}

/// Follows data up to where it comes from, or down to where it ends up. For a
/// column it goes by what columns say, and only by lines where they say
/// nothing. For an element it goes by both.
pub fn trace(m: &Model, of: &Target, up: bool) -> Traced {
    follow(m, of, up).0
}

fn follow<'a>(m: &'a Model, of: &Target, up: bool) -> (Traced, Graph<'a>, Walk) {
    let g = Graph::data(m);
    let (mut w, i) = (Walk::default(), of.element);
    let column = of.column.as_ref().and_then(|c| m[i].fields.iter().position(|f| f.name.eq_ignore_ascii_case(c))).map(|k| g.base[i.0 as usize] + k as u32);
    let way = Way { up, whole: column.is_none(), columns: true };
    let starts = column.map_or_else(|| g.all_of(i, up), |p| vec![(p, NONE, Hop::Part)]);
    g.walk(&mut w, &starts, way, &never, &mut { usize::MAX });
    let mut skip = family(m, i);
    if column.is_some() {
        skip.remove(&i);
    }
    let mut found = g.found(&w, way, &skip, column);
    g.doubt(&mut found, &starts, way);
    let mut lines: BTreeSet<usize> = g.lines(&w, &w).collect();
    let mut through = Vec::new();
    if column.is_some() {
        // Columns skip over the pipelines between them. Those are whatever is
        // both after and before something on the trace.
        let ends: BTreeSet<Id> = found.iter().map(|f| f.element).chain([i]).collect();
        let [after, before] = [false, true].map(|up| {
            let point = if up { arrives } else { leaves };
            let starts: Vec<Start> = ends.iter().map(|&i| (point(i), NONE, Hop::Part)).collect();
            let mut w = Walk::default();
            g.walk(&mut w, &starts, Way { up, whole: false, columns: false }, &never, &mut { usize::MAX });
            w
        });
        let between = |i: &Id| !ends.contains(i) && g.passes(*i) && after.at(arrives(*i)).is_some() && before.at(leaves(*i)).is_some();
        through = m.walk(ROOT).into_iter().filter(between).collect();
        lines.extend(g.lines(&after, &before));
    }
    lines.extend(g.mapped(&w));
    (Traced { of: of.clone(), up, found, through, lines: lines.into_iter().collect() }, g, w)
}

const REASONS: Way = Way { up: false, whole: true, columns: false };

/// The requirements, capabilities and decisions behind an element, with what
/// joins it to them.
pub fn why(m: &Model, of: Id) -> Reasons {
    let g = Graph::reasons(m, false);
    let mut w = Walk::default();
    g.walk(&mut w, &g.all_of(of, false), REASONS, &never, &mut { usize::MAX });
    let found = g.found(&w, REASONS, &family(m, of), None);
    let lines: BTreeSet<usize> = g.lines(&w, &w).collect();
    Reasons { of: Target { element: of, column: None, path: m[of].path.clone() }, found, lines: lines.into_iter().collect() }
}

/// Everything a change could touch: what rests on it, then wherever data from
/// any of those goes.
pub fn impact(m: &Model, of: &Target) -> Impact {
    let mut rests = vec![];
    let found = if of.column.is_some() {
        trace(m, of, false).found
    } else {
        let g = Graph::reasons(m, true);
        let mut w = Walk::default();
        g.walk(&mut w, &g.all_of(of.element, false), REASONS, &never, &mut { usize::MAX });
        let mut skip = family(m, of.element);
        rests = g.found(&w, REASONS, &skip, None);
        let g = Graph::data(m);
        let mut starts = g.all_of(of.element, false);
        for f in &rests {
            skip.insert(f.element);
            starts.extend(std::iter::once(leaves(f.element)).chain(g.columns(f.element)).map(|p| (p, NONE, Hop::Part)));
        }
        let way = Way { up: false, whole: true, columns: true };
        let mut w = Walk::default();
        g.walk(&mut w, &starts, way, &never, &mut { usize::MAX });
        let mut found = g.found(&w, way, &skip, None);
        g.doubt(&mut found, &starts, way);
        found
    };
    let mut owners: BTreeMap<&str, Vec<Id>> = BTreeMap::new();
    for f in rests.iter().chain(&found).filter(|f| !m[f.element].owner.is_empty()) {
        owners.entry(&m[f.element].owner).or_default().push(f.element);
    }
    let owners = owners.into_iter().map(|(o, l)| (o.to_string(), l)).collect();
    Impact { of: of.clone(), rests, found, owners }
}

/// What `trace` and `why` leave in a drawing.
pub(crate) struct Shown {
    pub elements: Vec<bool>,
    pub lines: Vec<bool>,
    pub path: Option<Path>,
}

/// A column of an element, or the element itself.
pub(crate) type Spot = (Id, Option<usize>);

/// What tracing one column reached, column by column.
pub(crate) struct Path {
    /// The columns to list for each element, by position, and whether each is
    /// only possible. One with none listed could use any of its columns.
    pub columns: BTreeMap<Id, Vec<(usize, bool)>>,
    pub steps: Vec<(Spot, Spot)>,
    pub through: BTreeSet<Id>,
    /// Lines known only for whole elements, by where they start and end.
    pub coarse: BTreeSet<(Id, Id)>,
    /// Every line that was followed, even when nothing came of it.
    pub followed: BTreeSet<(Id, Id)>,
}

impl Path {
    fn new(t: &Traced, g: &Graph, w: &Walk) -> Self {
        let place = |i: Id, name: &String| g.m[i].fields.iter().position(|f| f.name == *name);
        let mut columns: BTreeMap<Id, Vec<(usize, bool)>> = BTreeMap::new();
        for f in &t.found {
            let list = columns.entry(f.element).or_default();
            list.extend(f.columns.iter().filter_map(|c| Some((place(f.element, c)?, f.coarse))));
            list.extend(f.maybe.iter().filter_map(|c| Some((place(f.element, c)?, true))));
        }
        let own = t.of.column.as_ref().and_then(|c| g.m[t.of.element].fields.iter().position(|f| f.name.eq_ignore_ascii_case(c)));
        columns.entry(t.of.element).or_default().extend(own.map(|k| (k, false)));
        columns.values_mut().for_each(|l| {
            l.sort_unstable();
            l.dedup_by_key(|c| c.0);
        });
        let mut steps = BTreeSet::new();
        for &p in &w.order {
            let to = g.next.of(p).iter().filter(|(q, h)| matches!(h, Hop::Column | Hop::Whole | Hop::Said(_)) && w.at(*q).is_some());
            steps.extend(to.filter_map(|(q, _)| Some((g.place(p)?, g.place(*q)?))));
        }
        // A line that was followed, but only to columns that all come from
        // elsewhere, has nothing to show.
        let mut ends: BTreeSet<u32> = BTreeSet::new();
        for &p in &w.order {
            let Some((i, k)) = g.place(p) else { continue };
            let last = || !g.next.of(leaves(i)).iter().any(|(_, h)| matches!(h, Hop::Line(_)));
            let open = k.map_or_else(|| g.passes(i) && last(), |k| g.m[i].fields[k].open());
            if open && w.at(arrives(i)).is_some() {
                ends.insert(arrives(i));
            }
        }
        let mut todo: Vec<u32> = ends.iter().copied().collect();
        let mut coarse = BTreeSet::new();
        let mut near = Vec::new();
        while let Some(p) = todo.pop() {
            g.steps(p, Way { up: true, whole: false, columns: true }, &mut near);
            for &(q, h) in near.iter().filter(|(q, _)| w.at(*q).is_some() && !g.is_column(*q)) {
                if let (Hop::Line(_), Some(a), Some(b)) = (h, g.place(q), g.place(p)) {
                    coarse.insert((a.0, b.0));
                }
                if ends.insert(q) {
                    todo.push(q);
                }
            }
        }
        let followed = g.lines(w, w).filter(|&k| g.told.get(k) != Some(&true)).flat_map(|k| {
            let (a, b) = g.m.edges[k].flow();
            [(a, b), (b, a)].into_iter().take(1 + usize::from(g.m.edges[k].both))
        });
        let through = t.found.iter().map(|f| f.element).filter(|&i| g.passes(i)).chain(t.through.iter().copied()).collect();
        Self { followed: followed.collect(), columns, steps: steps.into_iter().collect(), through, coarse }
    }
}

/// How data moves between columns, for a page to follow by itself. Element `i`
/// has two points, `2i` where data arrives and `2i + 1` where it leaves. Its
/// columns come after those of all elements, in order.
#[derive(Debug, Default)]
pub struct Flow {
    /// From, to, and either the position of a line in `lines` or a reason.
    pub links: Vec<(u32, u32, i64)>,
    /// The same, for lines that a formula says more than. Only a question
    /// about whole elements follows them.
    pub told: Vec<(u32, u32, i64)>,
}

impl Flow {
    /// Between parts of an element or a container.
    pub const PART: i64 = -1;
    /// Between columns.
    pub const COLUMN: i64 = -2;
    /// Out of a whole dataset into a column.
    pub const WHOLE: i64 = -3;
}

/// The flow of a model whose elements are numbered by `order`, or none when it
/// has no columns. `line` numbers its lines. What joins a column to its own
/// element is left out, because it follows from the column.
pub fn flow(m: &Model, order: &[Id], line: impl Fn(usize) -> Option<usize>) -> Option<Flow> {
    order.iter().any(|&i| !m[i].fields.is_empty()).then_some(())?;
    let g = Graph::data(m);
    let mut at: BTreeMap<u32, u32> = BTreeMap::new();
    let mut n = order.len() as u32 * 2;
    for (k, &i) in order.iter().enumerate() {
        at.insert(arrives(i), k as u32 * 2);
        at.insert(leaves(i), k as u32 * 2 + 1);
        for c in g.columns(i) {
            at.insert(c, n);
            n += 1;
        }
    }
    let mut out = Flow::default();
    let mut near = Vec::new();
    for (&p, &a) in &at {
        // Lines a formula says more than are only in the wider way of walking.
        g.steps(p, Way { up: false, whole: false, columns: true }, &mut near);
        let own = |q: u32| g.is_column(p) != g.is_column(q);
        for &(q, h) in &near {
            let Some(&b) = at.get(&q) else { continue };
            match h {
                Hop::Part if own(q) => {}
                Hop::Part | Hop::Inside => out.links.push((a, b, Flow::PART)),
                Hop::Column | Hop::Said(_) => out.links.push((a, b, Flow::COLUMN)),
                Hop::Whole => out.links.push((a, b, Flow::WHOLE)),
                Hop::Line(k) => out.links.extend(line(k as usize).map(|k| (a, b, k as i64))),
            }
        }
        for &(q, h) in g.next.of(p) {
            if let Hop::Line(k) = h
                && g.told.get(k as usize) == Some(&true)
                && let (Some(&b), Some(k)) = (at.get(&q), line(k as usize))
            {
                out.told.push((a, b, k as i64));
            }
        }
    }
    out.links.sort_unstable();
    Some(out)
}

/// None when the drawing asks for neither. With both, it shows either one.
pub(crate) fn shown(m: &Model) -> Option<Shown> {
    let ask = &m.ask;
    if ask.trace.is_none() && ask.why.is_none() {
        return None;
    }
    let mut out = Shown { elements: vec![false; m.elements.len()], lines: vec![false; m.edges.len()], path: None };
    let mut keep = |ids: &mut dyn Iterator<Item = Id>, lines: &[usize]| {
        ids.for_each(|i| out.elements[i.0 as usize] = true);
        lines.iter().for_each(|&k| out.lines[k] = true);
    };
    let mut path = None;
    if let Some(a) = &ask.trace {
        let (t, g, w) = follow(m, &a.of, a.up);
        let cards = matches!(ask.view, None | Some(View::Flow | View::Layers | View::Board));
        if a.of.column.is_some() && ask.why.is_none() && ask.show.contains(&Show::Columns) && cards {
            path = Some(Path::new(&t, &g, &w));
        }
        keep(&mut t.found.iter().map(|f| f.element).chain(t.through).chain([a.of.element]), &t.lines);
    }
    if let Some(t) = &ask.why {
        let r = why(m, t.element);
        keep(&mut r.found.iter().map(|f| f.element).chain([t.element]), &r.lines);
    }
    // A container that's on the way shows with everything in it, and one that
    // holds something on the way shows around it.
    let order = m.walk(ROOT);
    let whole = |of: Id| ask.why.iter().map(|t| t.element).chain(ask.trace.iter().map(|a| a.of.element)).any(|i| i == of);
    for &i in &order {
        if let Some(p) = m[i].parent.filter(|&p| p != ROOT) {
            let bare = m[p].children.iter().all(|c| !out.elements[c.0 as usize]);
            if out.elements[p.0 as usize] && (bare || whole(p)) {
                m[p].children.iter().for_each(|c| out.elements[c.0 as usize] = true);
            }
        }
    }
    for &i in order.iter().rev().filter(|i| i.0 != 0) {
        if let (true, Some(p)) = (out.elements[i.0 as usize], m[i].parent) {
            out.elements[p.0 as usize] = true;
        }
    }
    out.elements[0] = true;
    out.path = path;
    Some(out)
}

/// An element and the position of one of its columns.
type Place = (Id, usize);

/// The steps that marking classes may take, and what one mark counts for.
const MOST_WORK: usize = 40_000_000;
const MARK: usize = 100;

/// Adds what follows from lineage: classes first, and then lines.
pub(crate) fn infer(s: &mut Stage) {
    mark(s);
    join(s);
}

/// A line for data that only the columns say moves.
pub(crate) fn data(from: Id, to: Id, why: String, at: &crate::diag::Span) -> Edge {
    Edge {
        from,
        to,
        relation: "data".into(),
        line: Line::Data,
        label: Default::default(),
        head: Line::Data.head(),
        tail: End::None,
        both: false,
        tip: Default::default(),
        status: None,
        origin: Origin::Inferred { why },
        weight: 0,
        volume: 0.0,
        unit: String::new(),
        count: 1,
        rows: (None, None),
        at: at.clone(),
    }
}

/// The steps that looking for missing lines may take.
const MOST_LOOKS: usize = 20_000_000;

/// Joins two datasets with a line when a column of one comes from the other
/// and no line says how the data gets there, so a drawing doesn't show them
/// apart.
fn join(s: &mut Stage) {
    let m = s.model();
    // What each dataset is a source for, with the first column that says so.
    let mut wanted: BTreeMap<Id, BTreeMap<Id, (usize, usize)>> = BTreeMap::new();
    for i in m.walk(ROOT) {
        for (k, f) in m[i].fields.iter().enumerate() {
            for (n, t) in f.from.iter().enumerate().filter(|(_, t)| t.element != i && !m.within(i, t.element) && !m.within(t.element, i)) {
                wanted.entry(t.element).or_default().entry(i).or_insert((k, n));
            }
        }
    }
    if wanted.is_empty() {
        return;
    }
    let g = Graph::data(m);
    let holds: Vec<bool> = m.elements.iter().enumerate().map(|(i, e)| !e.fields.is_empty() || m.is(Id(i as u32), "dataset")).collect();
    let (mut w, mut work, mut all, mut short_of) = (Walk::default(), MOST_LOOKS, Vec::new(), None);
    for (a, list) in &wanted {
        let starts: Vec<Start> = std::iter::once(*a).chain(m.walk(*a)).map(|i| (leaves(i), NONE, Hop::Part)).collect();
        // Data that stops in another dataset has gone somewhere else.
        let shut = |p: u32| p % 2 == 1 && holds.get(p as usize / 2) == Some(&true);
        g.walk(&mut w, &starts, Way { up: false, whole: false, columns: false }, &shut, &mut work);
        for (b, (k, n)) in list.iter().filter(|(b, _)| w.at(arrives(**b)).is_none()) {
            let f = &m[*b].fields[*k];
            if work == 0 {
                short_of = Some(f.at.clone());
                break;
            }
            let why = format!("`{}` comes from `{}`", short(&column_path(m, *b, *k)), short(&f.from[*n].path));
            all.push(data(*a, *b, why, &f.at));
        }
    }
    if let Some(at) = short_of {
        s.report(Diagnostic::warning("W707", &at, "columns come from so many datasets that some of the lines between them aren't drawn"));
    }
    s.model_mut().edges.append(&mut all);
}

/// Marks every element and column that a class reaches, and says how it got
/// there. A class on a column goes where that column goes. One on an element
/// is about everything in it, except a column that masks it.
fn mark(s: &mut Stage) {
    let m = s.model();
    let known: BTreeSet<&str> = m.classes.iter().map(|c| c.name.as_str()).collect();
    let mut first: BTreeMap<&str, (Vec<Id>, Vec<Place>)> = BTreeMap::new();
    let mut masks: BTreeMap<&str, Vec<Place>> = BTreeMap::new();
    for i in m.walk(ROOT) {
        for c in m[i].classes.iter().filter(|c| known.contains(c.class.as_str())) {
            first.entry(&c.class).or_default().0.push(i);
        }
        for (k, f) in m[i].fields.iter().enumerate() {
            f.classes.iter().filter(|c| known.contains(c.class.as_str())).for_each(|c| first.entry(&c.class).or_default().1.push((i, k)));
            f.masks.iter().for_each(|c| masks.entry(c).or_default().push((i, k)));
        }
    }
    if first.is_empty() {
        return;
    }
    let g = Graph::data(m);
    let (mut w, mut work, mut marks, mut names) = (Walk::default(), MOST_WORK, Vec::new(), vec![None; g.points()]);
    for (class, (elements, columns)) in &first {
        let point = |&(i, k): &Place| g.base[i.0 as usize] + k as u32;
        let masked: BTreeSet<u32> = masks.get(class).into_iter().flatten().map(point).collect();
        let said: BTreeSet<u32> = columns.iter().map(point).collect();
        let mut starts: Vec<Start> = said.iter().map(|&p| (p, NONE, Hop::Part)).collect();
        let mut held = BTreeSet::new();
        for &e in elements {
            let mut todo = vec![e];
            while let Some(i) = todo.pop() {
                if !held.insert(i) {
                    continue;
                }
                starts.push(if i == e { (leaves(e), NONE, Hop::Part) } else { (leaves(i), leaves(e), Hop::Inside) });
                starts.extend(g.columns(i).filter(|p| !masked.contains(p) && !said.contains(p)).map(|p| (p, leaves(e), Hop::Inside)));
                todo.extend(m[i].children.iter().filter(|c| g.held[c.0 as usize]));
            }
        }
        work = work.saturating_sub(starts.len());
        g.walk(&mut w, &starts, Way { up: false, whole: false, columns: true }, &|p| masked.contains(&p) && !said.contains(&p), &mut work);
        let has = |l: &[Mark]| l.iter().any(|c| c.class == **class);
        let mut done = BTreeSet::new();
        for &p in &w.order {
            let Some((i, k)) = g.place(p) else { continue };
            if work == 0 {
                break;
            }
            if let Some(k) = k
                && !has(&m[i].fields[k].classes)
            {
                work = work.saturating_sub(MARK);
                marks.push((i, Some(k), *class, g.reason(&w, p, &mut names)));
            }
            let reached = k.is_some() || held.contains(&i) || (p == arrives(i) && g.columns(i).is_empty());
            if reached && !has(&m[i].classes) && done.insert(i) {
                work = work.saturating_sub(MARK);
                let why = k.map_or_else(|| g.reason(&w, p, &mut names), |k| format!("its column `{}` has it", short(&m[i].fields[k].name)));
                marks.push((i, None, *class, why));
            }
        }
    }
    let marks: Vec<_> = marks.into_iter().map(|(i, k, c, why)| (i, k, c.to_string(), why)).collect();
    if work == 0 {
        let at = m.classes.first().map(|c| c.at.clone()).unwrap_or_default();
        s.report(Diagnostic::error("E702", &at, "classes reach too many places to follow, so some aren't marked. Use fewer classes, or say where columns come from with `from`"));
    }
    let m = s.model_mut();
    for (i, k, class, why) in marks {
        let e = &mut m[i];
        let (list, at) = match k.map(|k| &mut e.fields[k]) {
            Some(f) => (&mut f.classes, &f.at),
            None => (&mut e.classes, &e.at),
        };
        list.push(Mark { class, origin: Origin::Inferred { why }, at: at.clone() });
    }
}

/// How many places a reason names besides the first.
const NAMED: usize = 5;

impl Graph<'_> {
    /// How a class got to a point, such as "from `a.email` through `b`".
    fn reason(&self, w: &Walk, p: u32, names: &mut [Option<Arc<str>>]) -> String {
        let mut name = |p: u32| {
            let new = || {
                let (i, k) = self.place(p).unwrap_or((ROOT, None));
                format!("`{}`", short(&k.map_or(Cow::Borrowed(self.m[i].path.as_str()), |k| column_path(self.m, i, k).into()))).into()
            };
            names[p as usize].get_or_insert_with(new).clone()
        };
        let Some(end) = w.at(p) else { return String::new() };
        if end.steps == 0 {
            return format!("everything in {} has it", name(end.prev));
        }
        let (mut stops, mut at, home) = (Vec::new(), p, self.place(p).map(|x| x.0));
        let mut left = end.steps as usize;
        while let Some(s) = w.at(at).filter(|_| left > 0 && stops.len() < NAMED) {
            if s.hop.counts() {
                left -= 1;
                if left + 1 < end.steps as usize || self.place(at).map(|x| x.0) != home {
                    stops.push(name(at));
                }
            }
            at = s.prev;
        }
        stops.reverse();
        let mut out = format!("from {}", name(end.root));
        if left > 0 {
            out += &format!(" through {left} other{}, then ", if left == 1 { "" } else { "s" });
        } else if !stops.is_empty() {
            out += " through ";
        }
        for (i, stop) in stops.iter().enumerate() {
            out += if i > 0 { ", " } else { "" };
            out += stop;
        }
        out + if end.coarse { ", known only by dataset" } else { "" }
    }
}

/// A name with its middle cut out when it's very long.
fn short(s: &str) -> String {
    const LONGEST: usize = 120;
    if s.len() <= LONGEST {
        return s.into();
    }
    let all: Vec<char> = s.chars().take(LONGEST / 2).collect();
    let end: Vec<char> = s.chars().rev().take(LONGEST / 2).collect();
    all.into_iter().chain("...".chars()).chain(end.into_iter().rev()).collect()
}
