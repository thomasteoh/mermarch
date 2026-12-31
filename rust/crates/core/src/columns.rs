//! Draws the trace of one column: each card lists only the columns on the way,
//! and lines go from column to column.

use crate::kinds::{Direction, End, Follow, Line, View};
use crate::lineage::{Path, data};
use crate::model::*;
use crate::rich::Rich;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Which ways data moves along a line.
fn ways(e: &Edge) -> impl Iterator<Item = (Id, Id)> {
    let (a, b) = e.flow();
    [(a, b), (b, a)].into_iter().take(1 + usize::from(e.both))
}

/// The same line with its arrow the way the data goes. `reads` points at what
/// it reads, which between columns would say the opposite of what's meant.
fn forward(e: Edge) -> Edge {
    let (from, to) = e.flow();
    if (from, to) == (e.from, e.to) { e } else { Edge { from, to, relation: "data".into(), head: Line::Data.head(), tail: End::None, ..e } }
}

/// Leaves only the traced columns on each card. Gives where each one went.
fn trim(m: &mut Model, p: &Path) -> BTreeMap<(Id, usize), usize> {
    let mut at = BTreeMap::new();
    for i in m.walk(ROOT) {
        let old = std::mem::take(&mut m[i].fields);
        let Some(list) = p.columns.get(&i) else { continue };
        if list.is_empty() && !old.is_empty() {
            m[i].fields = vec![Field { name: "Any column".into(), maybe: true, ..Field::default() }];
        }
        for (k, mut f) in old.into_iter().enumerate() {
            if let Some(&(_, maybe)) = list.iter().find(|c| c.0 == k) {
                f.maybe = maybe;
                at.insert((i, k), m[i].fields.len());
                m[i].fields.push(f);
            }
        }
    }
    m.ask.path = true;
    at
}

/// Applies a trace to what a drawing shows. Lines meet columns only in a flow that goes to the right, because
/// there the columns face each other.
pub(crate) fn draw(m: &mut Model, full: &Model, p: &Path) {
    let at = trim(m, p);
    let shown: BTreeSet<Id> = m.walk(ROOT).into_iter().collect();
    let ask = &m.ask;
    let level = matches!(ask.view, None | Some(View::Flow)) && ask.direction != Some(Direction::Down) && ask.follow.is_none();
    if !level || !(ask.lines.is_empty() || ask.lines.contains(&Line::Data)) || shown.iter().any(|&i| m[i].hidden > 0) {
        return;
    }
    let name = |s: (Id, Option<usize>)| s.1.map_or(String::new(), |k| full[s.0].fields[k].name.clone());
    // A column made from its neighbour says so in words.
    for &(from, to) in p.steps.iter().filter(|(a, b)| a.0 == b.0 && a.1.is_some()) {
        if let Some(&k) = to.1.and_then(|k| at.get(&(to.0, k))) {
            let f = &mut m[to.0].fields[k];
            f.how = if f.how.is_empty() { format!("from {}", name(from)) } else { format!("from {}, {}", name(from), f.how) };
        }
    }
    let old = std::mem::take(&mut m.edges);
    // A line to a container is a line to what's in it.
    let after = |i: Id| -> Vec<(usize, Id)> {
        let mut out = vec![];
        for (n, e) in old.iter().enumerate().filter(|(_, e)| e.rel().is_some_and(|r| r.follow == Follow::Data)) {
            for (a, b) in ways(e) {
                if a == i || m.within(i, a) {
                    out.extend(std::iter::once(b).chain(m.walk(b)).filter(|x| m[*x].is_leaf()).map(|x| (n, x)));
                }
            }
        }
        out
    };
    let mut next: BTreeMap<Id, Vec<(usize, Id)>> = BTreeMap::new();
    let mut lines: Vec<Edge> = vec![];
    // A pipeline gets a row for each column it helps to make, in their order.
    let mut rows: BTreeMap<(Id, Id, usize), usize> = BTreeMap::new();
    let mut said: BTreeSet<usize> = (0..old.len()).filter(|&n| ways(&old[n]).any(|w| p.coarse.contains(&w))).collect();
    let mut had = BTreeSet::new();
    for &(from, to) in &p.steps {
        if from.0 == to.0 || !shown.contains(&from.0) || !shown.contains(&to.0) || !m[from.0].is_leaf() || !m[to.0].is_leaf() {
            continue;
        }
        let row = |s: (Id, Option<usize>)| s.1.and_then(|k| at.get(&(s.0, k)).copied());
        // The shortest way through the pipelines between them.
        let mut back: BTreeMap<Id, (Id, usize)> = BTreeMap::new();
        let mut todo = VecDeque::from([from.0]);
        while let Some(i) = todo.pop_front().filter(|_| !back.contains_key(&to.0)) {
            for &(n, x) in &*next.entry(i).or_insert_with(|| after(i)) {
                if x != from.0 && (x == to.0 || p.through.contains(&x)) && !back.contains_key(&x) {
                    back.insert(x, (i, n));
                    todo.push_back(x);
                }
            }
        }
        let mut way = vec![];
        let mut i = to.0;
        while let Some(&(b, n)) = back.get(&i) {
            way.push((b, i, Some(n)));
            i = b;
            if b == from.0 {
                break;
            }
        }
        way.reverse();
        if way.is_empty() {
            way.push((from.0, to.0, None));
        }
        let mut start = row(from);
        for (a, b, n) in way {
            let end = if b == to.0 {
                row(to)
            } else {
                to.1.map(|k| {
                    let n = rows.len();
                    *rows.entry((b, to.0, k)).or_insert(n)
                })
            };
            if had.insert((a, start, b, end)) {
                let new = n.map_or_else(|| data(a, b, "its columns say so".into(), &full[b].at), |n| old[n].clone());
                // Words on a line belong to all of its columns, and are said once.
                let label = if n.is_some_and(|n| said.insert(n)) { new.label.clone() } else { Rich::default() };
                lines.push(Edge { from: a, to: b, rows: (start, end), label, weight: 0, volume: 0.0, unit: String::new(), count: 1, ..forward(new) });
            }
            start = end;
        }
    }
    let mut place: BTreeMap<(Id, usize), usize> = BTreeMap::new();
    for (&(i, of, k), &n) in &rows {
        place.insert((i, n), m[i].fields.len());
        m[i].fields.push(Field { name: name((of, Some(k))), ..Field::default() });
    }
    for e in &mut lines {
        for (i, row) in [(e.from, &mut e.rows.0), (e.to, &mut e.rows.1)] {
            *row = row.map(|n| if p.through.contains(&i) { place.get(&(i, n)).copied().unwrap_or(n) } else { n });
        }
    }
    let (mut kept, mut rest): (Vec<Edge>, Vec<Edge>) = old.into_iter().partition(|e| ways(e).any(|w| p.coarse.contains(&w)));
    kept.extend(lines);
    let mut on: BTreeSet<Id> = kept.iter().flat_map(|e| [e.from, e.to]).collect();
    // Data can arrive somewhere that no column carries it on from.
    loop {
        let more = |e: &Edge| ways(e).any(|w| p.followed.contains(&w) && p.columns.contains_key(&w.1) && p.through.contains(&w.1) && !on.contains(&w.1));
        let (new, others): (Vec<Edge>, Vec<Edge>) = rest.into_iter().partition(more);
        rest = others;
        if new.is_empty() {
            break;
        }
        on.extend(new.iter().flat_map(|e| [e.from, e.to]));
        kept.extend(new);
    }
    m.edges = kept.into_iter().map(forward).collect();
    let idle: Vec<Id> = shown.iter().copied().filter(|i| p.through.contains(i) && !on.contains(i)).collect();
    for i in idle {
        let mut i = i;
        while let Some(up) = m[i].parent {
            m[up].children.retain(|c| *c != i);
            if up == ROOT || !m[up].children.is_empty() || on.contains(&up) {
                break;
            }
            i = up;
        }
    }
    // Columns set the places here.
    m.rules.clear();
    m.elements.iter_mut().for_each(|e| e.arrange = None);
}
