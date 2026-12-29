//! Redraws the system from one element's point of view. What leads to it sits
//! on one side and what follows from it on the other.

use crate::kinds::Direction;
use crate::model::*;
use crate::view::Merge;
use std::collections::{BTreeSet, VecDeque};

/// Lines by the position of the element they start from, for one direction.
struct Side<'a> {
    m: &'a Model,
    tree: &'a Spans,
    lines: Vec<(usize, Id)>,
}

impl Side<'_> {
    fn starting(&self, from: usize, to: usize) -> impl Iterator<Item = Id> {
        let i = self.lines.partition_point(|l| l.0 < from);
        self.lines[i..].iter().take_while(move |l| l.0 < to).map(|l| l.1)
    }

    /// Where an element leads, through its own lines and those of anything
    /// inside it or around it.
    fn next(&self, n: Id) -> Vec<Id> {
        let (from, to) = self.tree.of(n);
        let mut out: Vec<Id> = self.starting(from, to).collect();
        let mut up = self.m[n].parent;
        while let Some(p) = up.filter(|&p| p != ROOT) {
            let at = self.tree.of(p).0;
            out.extend(self.starting(at, at + 1));
            up = self.m[p].parent;
        }
        out
    }

    /// Everything within some steps of the root, in the order it was reached.
    fn walk(&self, root: Id, hops: usize) -> Reach {
        let mut r = Reach { at: vec![root], is: vec![false; self.m.elements.len()], near: vec![false; self.m.elements.len()] };
        r.is[root.0 as usize] = true;
        let mut todo = VecDeque::from([(root, 0)]);
        while let Some((n, d)) = todo.pop_front() {
            if d == hops {
                continue;
            }
            for x in self.next(n) {
                if !std::mem::replace(&mut r.is[x.0 as usize], true) {
                    r.at.push(x);
                    todo.push_back((x, d + 1));
                }
            }
        }
        for &n in &r.at {
            let mut up = Some(n);
            while let Some(p) = up.filter(|&p| p != ROOT) {
                r.near[p.0 as usize] = true;
                up = self.m[p].parent;
            }
        }
        for &i in &self.tree.order {
            let above = self.m[i].parent.is_some_and(|p| r.is[p.0 as usize]);
            if above || r.is[i.0 as usize] {
                r.near[i.0 as usize] = true;
                // Passed on to whatever is inside.
                r.is[i.0 as usize] |= above;
            }
        }
        r
    }
}

struct Reach {
    /// Elements a line leads to.
    at: Vec<Id>,
    /// Those, and everything inside them.
    is: Vec<bool>,
    /// Those as well, and everything around them.
    near: Vec<bool>,
}

/// The model with only the elements that show, and what a drawing uses. A page
/// has one of these for every element. The others keep their names, so ids
/// still work.
fn copy(m: &Model, shown: &[bool]) -> Model {
    let elements = m
        .elements
        .iter()
        .zip(shown)
        .enumerate()
        .map(|(i, (e, &show))| {
            if show || i == ROOT.0 as usize {
                return Element { children: vec![], ..e.clone() };
            }
            Element { path: e.path.clone(), label: e.label.clone(), parent: e.parent, ..Element::default() }
        })
        .collect();
    Model {
        elements,
        terms: m.terms.clone(),
        entities: m.entities.clone(),
        relationships: m.relationships.clone(),
        refs: m.refs.clone(),
        keys: m.keys.clone(),
        ask: m.ask.clone(),
        kinds: m.kinds.clone(),
        classes: m.classes.clone(),
        traces: m.traces.clone(),
        env: m.env.clone(),
        ..Model::default()
    }
}

/// Shows `root` with what's up to `hops` steps from it, 3 when that's 0. A
/// container can be the root and is treated as one element. A line that ends
/// at a container is one fact about it, so it's drawn once and ends there.
/// Element ids stay the same as in `m`.
pub fn focus(m: &Model, root: Id, hops: usize) -> Model {
    if root == ROOT || root.0 as usize >= m.elements.len() {
        return m.clone();
    }
    let hops = if hops == 0 { 3 } else { hops };
    let tree = m.spans();
    let inside = |i: Id| m.within(i, root);
    // What's around the root speaks for it too.
    let stand = |i: Id| if inside(i) || m.within(root, i) { root } else { i };
    let shows = |e: &&Edge| (m.ask.lines.is_empty() || m.ask.lines.contains(&e.line)) && tree.has(e.from) && tree.has(e.to);
    let (mut next, mut prev) = (Vec::new(), Vec::new());
    for e in m.edges.iter().filter(shows) {
        let (a, b) = (stand(e.from), stand(e.to));
        if a == b {
            continue;
        }
        for (a, b) in [Some((a, b)), e.both.then_some((b, a))].into_iter().flatten() {
            next.push((tree.of(a).0, b));
            prev.push((tree.of(b).0, a));
        }
    }
    next.sort_by_key(|l| l.0);
    prev.sort_by_key(|l| l.0);
    let sides = [prev, next].map(|lines| Side { m, tree: &tree, lines });
    let reach = [sides[0].walk(root, hops), sides[1].walk(root, hops)];

    // Lines that lie on a path to or from the focus.
    let mut lines = Merge::default();
    let mut shown = vec![false; m.elements.len()];
    let closed = !m[root].is_leaf();
    for e in m.edges.iter().filter(shows) {
        let on = |r: &Reach| [e.from, e.to].iter().all(|&i| r.near[stand(i).0 as usize]);
        if stand(e.from) == stand(e.to) || !reach.iter().any(on) {
            continue;
        }
        let [a, b] = [e.from, e.to].map(|i| if inside(i) { root } else { i });
        lines.add(a, b, closed && (a == root || b == root), e);
        shown[a.0 as usize] = true;
        shown[b.0 as usize] = true;
    }
    for r in &reach {
        r.at.iter().for_each(|i| shown[i.0 as usize] = true);
    }

    let mut out = copy(m, &shown);
    for &i in tree.order.iter().filter(|i| shown[i.0 as usize]) {
        let mut up = m[i].parent;
        while let Some(p) = up.filter(|&p| p != ROOT && !shown[p.0 as usize]) {
            up = m[p].parent;
        }
        let up = up.unwrap_or(ROOT);
        out[up].children.push(i);
        let c = &mut out[i];
        (c.parent, c.arrange, c.cols, c.root) = (Some(up), None, 0, i == root);
    }
    for (side, r) in sides.iter().zip(&reach) {
        // Says how much is out of sight, so the edge of the view isn't
        // mistaken for the edge of the system.
        for &i in &r.at {
            out[i].hidden += side.next(i).into_iter().filter(|x| !r.near[x.0 as usize]).collect::<BTreeSet<_>>().len();
        }
    }
    for i in tree.order.iter().copied().filter(|i| shown[i.0 as usize]) {
        let more = std::mem::take(&mut out[i].hidden);
        if more > 0 {
            out[i].detail = format!("+{more} further on").into();
        } else if out[i].is_leaf() && !m[i].is_leaf() && out[i].detail.is_empty() {
            let n = m.leaves(i).len();
            out[i].detail = format!("{n} element{} inside", if n == 1 { "" } else { "s" }).into();
        }
        // A container that stands as a card, which styles still know as one.
        if out[i].is_leaf() && !m[i].is_leaf() {
            out[i].hidden = m.leaves(i).len();
        }
    }
    out.edges = lines.done();
    let ask = &mut out.ask;
    ask.direction = ask.direction.or(Some(Direction::Right));
    (ask.view, ask.focus, ask.hops, ask.depth) = (None, Some(root), hops, 0);
    ask.only.clear();
    ask.lines.clear();
    out
}
