//! Picks what a drawing shows. The full model stays as it was.

use crate::diag::Diagnostic;
use crate::kinds::{End, Line, View};
use crate::lineage;
use crate::model::*;
use crate::rich::Rich;
use std::collections::BTreeMap;

/// Applies `trace`, `why`, `lines`, `only` and `depth`. Connections to folded elements move up to the
/// nearest one still showing, so a summary never loses a connection.
pub fn view(full: &Model, depth: usize) -> Model {
    if full.ask.view == Some(View::Concepts) {
        let mut d = crate::concepts::drawing(full);
        if depth > 0 {
            d.ask.view = None;
            d = view(&d, depth);
            d.ask.view = full.ask.view;
        }
        return d;
    }
    let mut m = full.clone();
    let on = lineage::shown(full);
    if let Some(on) = &on {
        let mut lines = on.lines.iter();
        m.edges.retain(|_| lines.next() == Some(&true));
        (m.ask.trace, m.ask.why) = (None, None);
    }
    keep_lines(&mut m);
    let edges = std::mem::take(&mut m.edges);
    let mut keep = vec![full.ask.only.is_empty(); m.elements.len()];
    let mut whole = vec![false; m.elements.len()];
    for &t in &full.ask.only {
        if std::mem::replace(&mut whole[t.0 as usize], true) {
            continue;
        }
        for i in m.walk(t) {
            keep[i.0 as usize] = true;
        }
        let mut p = Some(t);
        while let Some(i) = p {
            keep[i.0 as usize] = true;
            p = full[i].parent;
        }
    }
    if let Some(on) = &on {
        keep.iter_mut().zip(&on.elements).for_each(|(k, on)| *k &= on);
        // A container has nothing to say when `only` leaves nothing in it.
        for i in full.walk(ROOT).into_iter().rev().filter(|&i| !full[i].is_leaf()) {
            keep[i.0 as usize] &= full[i].children.iter().any(|c| keep[c.0 as usize]);
        }
    }
    let mut stand: Vec<Option<Id>> = vec![None; m.elements.len()];
    let mut todo = vec![(ROOT, 0, ROOT)];
    while let Some((n, level, rep)) = todo.pop() {
        let mut kids = Vec::new();
        for c in std::mem::take(&mut m[n].children) {
            if !keep[c.0 as usize] {
                continue;
            }
            if depth > 0 && level >= depth {
                stand[c.0 as usize] = Some(rep);
                m[rep].hidden += 1;
                todo.push((c, level + 1, rep));
            } else {
                stand[c.0 as usize] = Some(c);
                kids.push(c);
                todo.push((c, level + 1, c));
            }
        }
        m[n].children = kids;
    }
    for e in &mut m.elements {
        if e.detail.is_empty() && e.hidden > 0 {
            e.detail = format!("{} element{} inside", e.hidden, if e.hidden == 1 { "" } else { "s" }).into();
        }
    }
    let mut lines = Merge::default();
    for e in &edges {
        let (Some(a), Some(b)) = (stand[e.from.0 as usize], stand[e.to.0 as usize]) else { continue };
        if m.within(a, b) || m.within(b, a) {
            continue;
        }
        lines.add(a, b, m[a].hidden > 0 || m[b].hidden > 0, e);
    }
    m.edges = lines.done();
    let shown: Vec<bool> = stand.iter().enumerate().map(|(i, s)| *s == Some(Id(i as u32))).collect();
    for r in &mut m.rules {
        r.members.retain(|i| shown[i.0 as usize]);
    }
    m.rules.retain(|r| r.members.len() > 1);
    if let Some(p) = on.as_ref().and_then(|on| on.path.as_ref()) {
        crate::columns::draw(&mut m, full, p);
    }
    m
}

/// Says so when nothing is left of a model that had something in it.
pub fn blank(m: &Model) -> Option<Diagnostic> {
    if !m[ROOT].is_leaf() || m.elements.len() < 2 || m.ask.view == Some(View::Concepts) {
        return None;
    }
    let say = "nothing is left to draw. `only`, `lines`, `trace` and `why` each leave things out, and here they leave out everything";
    Some(Diagnostic::warning("W401", &Default::default(), say))
}

/// Whether `only` would have kept it, so leaving it out is news.
fn asked(m: &Model, i: Id) -> bool {
    m.ask.only.is_empty() || std::iter::successors(Some(i), |&i| m[i].parent).any(|i| m.ask.only.contains(&i))
}

/// Drops the line styles that aren't asked for, and any element whose every
/// line went with them. Elements that never had a line stay.
fn keep_lines(m: &mut Model) {
    if m.ask.lines.is_empty() {
        return;
    }
    // Whether an element had a line, and whether it still has one.
    let mut marks = vec![(false, false); m.elements.len()];
    let want = std::mem::take(&mut m.ask.lines);
    m.edges.retain(|e| {
        let kept = want.contains(&e.line);
        for i in [e.from, e.to] {
            let k = &mut marks[i.0 as usize];
            *k = (true, k.1 || kept);
        }
        kept
    });
    m.ask.lines = want;
    // A line to a container is a line to everything inside it.
    let order = m.walk(ROOT);
    for &i in &order {
        if let Some(p) = m[i].parent {
            let (up, k) = (marks[p.0 as usize], &mut marks[i.0 as usize]);
            *k = (k.0 || up.0, k.1 || up.1);
        }
    }
    let mut gone = vec![false; m.elements.len()];
    let mut names = Vec::new();
    for &i in order.iter().rev() {
        let (had, has) = marks[i.0 as usize];
        gone[i.0 as usize] = if m[i].is_leaf() { had && !has } else { m[i].children.iter().all(|c| gone[c.0 as usize]) };
        if gone[i.0 as usize] && m[i].is_leaf() && asked(m, i) {
            names.push(m[i].label.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    for i in order.into_iter().chain([ROOT]) {
        m[i].children.retain(|c| !gone[c.0 as usize]);
    }
    if !names.is_empty() {
        names.reverse();
        m.notes.push(format!("`lines` leaves out {}", names.join(", ")));
    }
}

/// Joins lines between the same two elements. Between closed groups, one line
/// stands for everything of its style. Elsewhere only identical lines join.
#[derive(Default)]
pub(crate) struct Merge {
    #[allow(clippy::type_complexity)]
    seen: BTreeMap<(Id, Id, Line, Option<(Rich, End, End)>), usize>,
    out: Vec<Edge>,
    mixed: Vec<bool>,
}

impl Merge {
    pub fn add(&mut self, a: Id, b: Id, closed: bool, e: &Edge) {
        let key = (a, b, e.line, (!closed).then(|| (e.label.clone(), e.head, e.tail)));
        let Some(&i) = self.seen.get(&key) else {
            self.seen.insert(key, self.out.len());
            self.out.push(Edge { from: a, to: b, ..e.clone() });
            self.mixed.push(false);
            return;
        };
        let old = &mut self.out[i];
        old.count += 1;
        old.both |= e.both;
        old.weight = old.weight.max(e.weight);
        old.volume += e.volume;
        if old.unit.is_empty() {
            old.unit = e.unit.clone();
        }
        if old.tip != e.tip {
            old.tip = Rich::default();
        }
        if old.status != e.status {
            old.status = None;
        }
        if old.head != e.head {
            old.head = e.line.head();
        }
        if old.tail != e.tail {
            old.tail = End::None;
        }
        self.mixed[i] |= old.label != e.label;
    }

    pub fn done(mut self) -> Vec<Edge> {
        for (e, _) in self.out.iter_mut().zip(self.mixed).filter(|x| x.1) {
            e.label = format!("{} connections", e.count).into();
        }
        self.out
    }
}
