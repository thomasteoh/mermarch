//! Views made of rows and columns, and how lines between containers end there.
//!
//! These views place cards by layer, domain, column or band, so a container
//! isn't a box. A line to one is still a single fact, so it's drawn once. It
//! ends at an outline round the container's cards when they fill a block with
//! nothing else in it, and at the nearest card otherwise.

use crate::card::{blank, place};
use crate::scene::{self, *};
use crate::text::{one_line, width};
use crate::{Measure, Style};
use mermarch_core::kinds::End;
use mermarch_core::{Edge, Id, Model, ROOT, Rich};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// How far an outline stands off its cards, and the room for its name.
const RIM: f64 = 6.0;
const NAME: f64 = 20.0;

/// Rows and columns from the first to the last, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub r0: usize,
    pub r1: usize,
    pub c0: usize,
    pub c1: usize,
}

impl Block {
    fn one(r: usize, c: usize) -> Self {
        Self { r0: r, r1: r, c0: c, c1: c }
    }
    fn join(self, o: Self) -> Self {
        Self { r0: self.r0.min(o.r0), r1: self.r1.max(o.r1), c0: self.c0.min(o.c0), c1: self.c1.max(o.c1) }
    }
    fn meets(&self, o: &Self) -> bool {
        self.r0 <= o.r1 && o.r0 <= self.r1 && self.c0 <= o.c1 && o.c0 <= self.c1
    }
    pub fn mid(&self) -> (usize, usize) {
        ((self.r0 + self.r1) / 2, (self.c0 + self.c1) / 2)
    }
}

/// One end of a line: the element it's about, and the card or outline it
/// touches. The two differ when a container has no outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mouth {
    pub who: Id,
    pub at: Id,
}

pub struct Outline {
    block: Block,
    /// 1 for the innermost, more for one that holds others.
    level: usize,
}

pub struct Link<'a> {
    pub edge: Cow<'a, Edge>,
    pub from: Mouth,
    pub to: Mouth,
}

pub struct Cells {
    pub rows: usize,
    pub cols: usize,
    /// By element.
    slot: Vec<Option<(usize, usize)>>,
    /// The card in each place, row by row.
    card: Vec<Option<Id>>,
    outlines: BTreeMap<Id, Outline>,
}

impl Cells {
    pub fn new(m: &Model, rows: usize, cols: usize, slots: &[(Id, usize, usize)]) -> Self {
        let mut c = Cells { rows, cols, slot: vec![None; m.elements.len()], card: vec![None; rows * cols], outlines: BTreeMap::new() };
        for &(i, row, col) in slots {
            c.slot[i.0 as usize] = Some((row, col));
            c.card[row * cols + col] = Some(i);
        }
        c
    }

    pub fn slot(&self, i: Id) -> (usize, usize) {
        self.slot[i.0 as usize].unwrap_or_default()
    }

    pub fn card(&self, row: usize, col: usize) -> Option<Id> {
        self.card[row * self.cols + col]
    }

    pub fn block(&self, i: Id) -> Block {
        self.outlines.get(&i).map_or_else(|| Block::one(self.slot(i).0, self.slot(i).1), |o| o.block)
    }

    /// Finds the outlines and gives every line its two ends. Lines of one
    /// style between the same two elements become one.
    pub fn links<'a>(&mut self, m: &'a Model) -> Vec<Link<'a>> {
        self.outline(m);
        let ends: Vec<(Mouth, Mouth)> = m
            .edges
            .iter()
            .map(|e| {
                let near = |i: Id, to: (usize, usize)| if m[i].is_leaf() || self.outlines.contains_key(&i) { i } else { self.nearest(m, i, to) };
                let a = near(e.from, self.middle(m, e.to));
                let b = near(e.to, self.block(a).mid());
                (Mouth { who: e.from, at: a }, Mouth { who: e.to, at: b })
            })
            .collect();
        merge(m).into_iter().map(|(i, edge)| Link { edge, from: ends[i].0, to: ends[i].1 }).collect()
    }

    fn spread(&self, m: &Model, i: Id) -> Option<Block> {
        m.leaves(i).into_iter().filter_map(|l| self.slot[l.0 as usize]).map(|(r, c)| Block::one(r, c)).reduce(Block::join)
    }

    fn middle(&self, m: &Model, i: Id) -> (usize, usize) {
        if m[i].is_leaf() { self.slot(i) } else { self.outlines.get(&i).map(|o| o.block).or_else(|| self.spread(m, i)).map_or((0, 0), |b| b.mid()) }
    }

    fn nearest(&self, m: &Model, i: Id, to: (usize, usize)) -> Id {
        let far = |l: &Id| {
            let (r, c) = self.slot(*l);
            r.abs_diff(to.0) + c.abs_diff(to.1)
        };
        m.leaves(i).into_iter().min_by_key(far).unwrap_or(i)
    }

    fn outline(&mut self, m: &Model) {
        let mut want: Vec<Id> = m.edges.iter().flat_map(|e| [e.from, e.to]).filter(|&i| !m[i].is_leaf()).collect();
        want.sort_unstable();
        want.dedup();
        let depth = |mut i: Id| {
            let mut n = 0;
            while let Some(p) = m[i].parent {
                (i, n) = (p, n + 1);
            }
            n
        };
        want.sort_by_key(|&i| std::cmp::Reverse(depth(i)));
        for i in want {
            let Some(b) = self.spread(m, i) else { continue };
            let own = (b.r0..=b.r1).all(|r| (b.c0..=b.c1).all(|c| self.card(r, c).is_none_or(|l| m.within(l, i))));
            if !own {
                continue;
            }
            let mut level = 1;
            let mut clear = true;
            for (&o, x) in self.outlines.iter().filter(|(_, x)| x.block.meets(&b)) {
                clear &= m.within(o, i);
                level = level.max(x.level + 1);
            }
            // Deeper than this, the names would take more room than the cards.
            if clear && level <= 3 {
                self.outlines.insert(i, Outline { block: b, level });
            }
        }
    }

    /// The room outlines need: above and below each row, and before and after
    /// each column.
    pub fn margins(&self) -> Margins {
        let mut g = Margins { over: vec![0.0; self.rows + 1], under: vec![0.0; self.rows + 1], before: vec![0.0; self.cols + 1], after: vec![0.0; self.cols + 1] };
        for o in self.outlines.values() {
            let (k, b) = (o.level as f64, o.block);
            for (v, i, d) in [(&mut g.over, b.r0, NAME * k), (&mut g.under, b.r1, RIM * k), (&mut g.before, b.c0, RIM * k), (&mut g.after, b.c1, RIM * k)] {
                v[i] = v[i].max(d);
            }
        }
        g
    }

    /// The outline round a card's block, or the card itself.
    pub fn frame(&self, i: Id, rect: impl Fn(usize, usize) -> Rect) -> Rect {
        let b = self.block(i);
        let (p, q) = (rect(b.r0, b.c0), rect(b.r1, b.c1));
        let k = self.outlines.get(&i).map_or(0.0, |o| o.level as f64);
        let (x, y) = (p.x - RIM * k, p.y - NAME * k);
        Rect { x, y, w: q.right() + RIM * k - x, h: q.bottom() + RIM * k - y }
    }

    /// The outlines as boxes, the outermost first.
    pub fn boxes(&self, m: &Model, measure: Measure, rect: impl Fn(usize, usize) -> Rect) -> Vec<scene::Box> {
        let mut all: Vec<(Id, usize)> = self.outlines.iter().map(|(&i, o)| (i, o.level)).collect();
        all.sort_by_key(|&(i, level)| (std::cmp::Reverse(level), i));
        all.into_iter()
            .map(|(i, level)| {
                let e = &m[i];
                let r = self.frame(i, &rect);
                // An outline sits on a panel, which has the outermost colour.
                let mut b = blank(e, r, 1 + 3 - level);
                b.container = true;
                let label =
                    if width(measure, Style::Small, &e.label) <= r.w - 12.0 { e.label.clone() } else { Rich::from(one_line(measure, Style::Small, &e.label, r.w - 12.0, false)) };
                let w = width(measure, Style::Small, &label);
                b.patches.push(Rect { x: r.x + 4.0, y: r.y + 2.0, w: w + 4.0, h: 15.0 });
                b.texts.push(place(Style::Small, Ink::Muted, Anchor::Start, r.x + 6.0, r.y + 14.0, &label));
                b
            })
            .collect()
    }
}

pub struct Margins {
    pub over: Vec<f64>,
    pub under: Vec<f64>,
    pub before: Vec<f64>,
    pub after: Vec<f64>,
}

/// Joins lines of one style between the same two elements, keeping every label
/// and adding the volumes. Each comes with the position of the first.
pub fn merge(m: &Model) -> Vec<(usize, Cow<'_, Edge>)> {
    let mut seen = BTreeMap::new();
    let mut out: Vec<(usize, Cow<Edge>)> = Vec::new();
    for (i, e) in m.edges.iter().enumerate().filter(|(_, e)| e.from != ROOT && e.to != ROOT) {
        let Some(&at) = seen.get(&(e.from, e.to, e.line)) else {
            seen.insert((e.from, e.to, e.line), out.len());
            out.push((i, Cow::Borrowed(e)));
            continue;
        };
        let old: &mut Edge = out[at].1.to_mut();
        old.count += e.count;
        if old.head == End::None {
            old.head = e.head;
        }
        if old.tail == End::None {
            old.tail = e.tail;
        }
        old.both = (old.head == End::None) == (old.tail == End::None);
        old.weight = old.weight.max(e.weight);
        old.volume += e.volume;
        if old.unit.is_empty() {
            old.unit = e.unit.clone();
        }
        if old.tip.is_empty() {
            old.tip = e.tip.clone();
        }
        if old.label.is_empty() {
            old.label = e.label.clone();
        } else if !e.label.is_empty() && old.label != e.label {
            old.label = join(&old.label, &e.label);
        }
    }
    out
}

fn join(a: &Rich, b: &Rich) -> Rich {
    let runs = |r: &Rich| if r.runs.is_empty() { vec![mermarch_core::Run { text: r.plain.clone(), ..Default::default() }] } else { r.runs.clone() };
    let plain = format!("{}; {}", a.plain, b.plain);
    if a.runs.is_empty() && b.runs.is_empty() {
        return plain.into();
    }
    let gap = mermarch_core::Run { text: "; ".into(), ..Default::default() };
    Rich { plain, runs: runs(a).into_iter().chain([gap]).chain(runs(b)).collect() }
}

/// These views leave labels out, so lines carry none.
pub fn unlabelled(mut e: Cow<'_, Edge>) -> Cow<'_, Edge> {
    if !e.label.is_empty() {
        e.to_mut().label = Rich::default();
    }
    e
}
