//! Nested flow through ELK, with grids and rows packed here.

use crate::card::*;
use crate::finish::{Placed, Plan, scene, simplify};
use crate::scene::*;
use crate::text::width;
use crate::{Failed, Measure, Style};
use mermarch_core::kinds::*;
use mermarch_core::{Edge, Element, Id, Model, ROOT, Span};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

const GAP: f64 = 16.0; // between cards in a grid
const HEADER: f64 = 40.0;
const MAX_TEXT: f64 = 156.0;
/// The space a figure has on A4 with 2.5 cm margins, in CSS pixels.
const PAGE: (f64, f64) = (604.0, 820.0);

/// A place in the layout's own tree. Rows and columns add places that aren't
/// elements, which is why the model's tree isn't used directly.
type At = usize;

struct Place {
    of: Option<Id>, // none for the root and for an unseen row or column
    parent: Option<At>,
    children: Vec<At>,
    arrange: Option<Arrange>,
    cols: usize,
    group: bool,
    depth: usize,
}

/// One look a line can have where it meets a card.
#[derive(Clone, Copy, PartialEq, Eq)]
struct LineEnd {
    card: At,
    line: Line,
    end: End,
    out: bool,
}

/// A place lines have to share: one face of a card, or the gap beside a row.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Berth {
    grid: At,
    card: Option<At>,
    gap: usize,
    out: bool,
}

/// The part of a line inside a grid, from its edge to the card.
#[derive(Clone, Default)]
struct Inner {
    grid: At,
    path: Vec<Point>,
}

struct Path {
    edge: usize,
    points: Vec<Point>,
    label: Option<Rect>,
    inside: Option<(At, Inner, Inner)>,
    shift: f64,
}

struct Engine<'a> {
    m: &'a Model,
    measure: Measure<'a>,
    down: bool,
    small: bool,
    tree: Vec<Place>,
    ends: Vec<(At, At)>, // for each edge
    tops: Vec<At>,       // the nearest place holding both ends
    rect: Vec<Rect>,
    card: Vec<Card>,
    head: Vec<Option<Header>>,
    grid: Vec<bool>,
    around: Vec<bool>, // grids with lines that go around a card
    card_w: f64,
    list_w: f64,
    numbers: Vec<Option<usize>>,
    slots: BTreeMap<Berth, Vec<LineEnd>>,
    warnings: Vec<Warning>,
    /// How many times ELK has finished, and the runs that need its other way
    /// of placing cards.
    runs: usize,
    plain: BTreeSet<usize>,
    /// How wide each place is before it's stretched to fill a row.
    natural: Vec<Option<f64>>,
}

pub fn arrange(m: &Model, measure: Measure, small: bool) -> Result<Scene, Failed> {
    if let Some(why) = tangled(m) {
        return Ok(instead(m, measure, small, &why));
    }
    match direct(m, measure, small) {
        Ok(s) => Ok(s),
        // Nobody can act on what ELK says, and a drawing is better than none.
        Err(_) if !m.edges.is_empty() => Ok(instead(m, measure, small, "its lines can't be arranged")),
        Err(e) => Err(e),
    }
}

/// Lines at one card, and steps that lines take past other cards, that ELK
/// arranges in about a second. Beyond these its time grows with the square or
/// the cube, and the drawing is metres long.
const MOST_AT_ONE: usize = 600;
const MOST_STEPS: usize = 40_000;
/// Steps along the longest chain that each container covers, all added up. ELK
/// keeps containers apart at every step they share.
const MOST_WEAVING: usize = 5_000;

/// Why a flow drawing would take too long, or none when it's fine.
fn tangled(m: &Model) -> Option<String> {
    let mut fan = vec![0usize; m.elements.len()];
    let mut next: Vec<Vec<u32>> = vec![vec![]; m.elements.len()];
    for e in &m.edges {
        fan[e.from.0 as usize] += 1;
        fan[e.to.0 as usize] += 1;
        next[e.from.0 as usize].push(e.to.0);
    }
    let (n, i) = fan.iter().enumerate().map(|(i, &n)| (n, i)).max_by_key(|&(n, i)| (n, std::cmp::Reverse(i)))?;
    if n > MOST_AT_ONE {
        return Some(format!("{n} lines meet at `{}`, which is too many", m.elements[i].path));
    }
    let rank = ranks(&next);
    let steps: usize = m.edges.iter().map(|e| rank[e.from.0 as usize].abs_diff(rank[e.to.0 as usize])).sum();
    let cards = fan.iter().filter(|&&n| n > 0).count().max(1);
    let labels = if m.edges.iter().any(|e| !e.label.is_empty()) { 2 } else { 1 };
    // Lines that enter containers cost ELK several times as much.
    let nested = if m.edges.iter().any(|e| m[e.from].parent != m[e.to].parent) { 4 } else { 1 };
    let cost = steps * labels * nested * m.edges.len().div_ceil(cards);
    if cost > MOST_STEPS {
        return Some(format!("its {} lines pass too many other cards", m.edges.len()));
    }
    let mut covers: BTreeMap<Id, (usize, usize)> = BTreeMap::new();
    for i in m.edges.iter().flat_map(|e| [e.from, e.to]) {
        if let Some(up) = m[i].parent {
            let r = rank[i.0 as usize];
            let (low, high) = covers.entry(up).or_insert((r, r));
            (*low, *high) = ((*low).min(r), (*high).max(r));
        }
    }
    let woven: usize = covers.values().map(|(low, high)| high - low).sum();
    (nested > 1 && woven > MOST_WEAVING).then(|| format!("its lines weave between {} containers too many times", covers.len()))
}

/// How many steps each element is from a start, leaving out lines that lead
/// back.
pub fn ranks(next: &[Vec<u32>]) -> Vec<usize> {
    let (mut state, mut done) = (vec![0u8; next.len()], Vec::with_capacity(next.len()));
    let mut back = BTreeSet::new();
    let mut starts = vec![true; next.len()];
    next.iter().flatten().for_each(|&w| starts[w as usize] = false);
    let order = (0..next.len()).filter(|&i| starts[i]).chain((0..next.len()).filter(|&i| !starts[i]));
    for s in order {
        if state[s] != 0 {
            continue;
        }
        state[s] = 1;
        let mut todo = vec![(s, 0)];
        while let Some((v, i)) = todo.pop() {
            let Some(&w) = next[v].get(i) else {
                state[v] = 2;
                done.push(v);
                continue;
            };
            todo.push((v, i + 1));
            match state[w as usize] {
                0 => {
                    state[w as usize] = 1;
                    todo.push((w as usize, 0));
                }
                1 => {
                    back.insert((v, w));
                }
                _ => {}
            }
        }
    }
    let mut rank = vec![0; next.len()];
    for &v in done.iter().rev() {
        for &w in next[v].iter().filter(|&&w| !back.contains(&(v, w))) {
            rank[w as usize] = rank[w as usize].max(rank[v] + 1);
        }
    }
    rank
}

/// Rows of cards, which take milliseconds whatever the lines do.
pub fn instead(m: &Model, measure: Measure, small: bool, why: &str) -> Scene {
    let mut s = crate::layers::arrange(m, measure, small);
    let text = format!("this is drawn in layers, not as a flow, because {why}. Use `only`, `depth` or `lines` to show less");
    s.warnings.insert(0, Warning { at: Span::default(), text });
    s
}

fn direct(m: &Model, measure: Measure, small: bool) -> Result<Scene, Failed> {
    // ELK's usual way of placing cards fails on a few drawings, and its other
    // way copes with them. Those start again, as a graph can't be kept without
    // copying it, which costs every other drawing time.
    let draw = |down| -> Result<(Scene, usize), Failed> {
        let mut plain = BTreeSet::new();
        loop {
            let mut g = Engine::new(m, measure, down, small);
            g.plain = plain;
            let done = g.run();
            if done.is_ok() || !g.plain.insert(g.runs) {
                return done;
            }
            plain = g.plain;
        }
    };
    // Lines can only meet a row from the side.
    if m.edges.iter().any(|e| e.rows != (None, None)) {
        return Ok(draw(false)?.0);
    }
    if let Some(d) = m.ask.direction {
        return Ok(draw(d == Direction::Down)?.0);
    }
    // With no direction asked for, keep the one that stays larger on a page.
    // The two don't depend on each other. A browser has no threads here.
    #[cfg(not(target_arch = "wasm32"))]
    let (right, down) = std::thread::scope(|t| {
        let right = t.spawn(|| draw(false));
        let down = draw(true);
        (right.join().unwrap_or_else(|_| Err(Failed("the layout stopped unexpectedly".into()))), down)
    });
    #[cfg(target_arch = "wasm32")]
    let (right, down) = (draw(false), draw(true));
    let ((right, a), (down, b)) = (right?, down?);
    if a != b {
        return Ok(if b < a { down } else { right });
    }
    let fit = |s: &Scene| match m.ask.room {
        None => (PAGE.0 / s.width).min(PAGE.1 / s.height).min(1.0),
        Some((w, h, turns)) => {
            let fill = |w: f64, h: f64| (w / s.width).min(h / s.height);
            if turns { fill(w, h).max(fill(h, w)) } else { fill(w, h) }
        }
    };
    Ok(if fit(&down) > fit(&right) * 1.02 { down } else { right })
}

impl<'a> Engine<'a> {
    fn new(m: &'a Model, measure: Measure<'a>, down: bool, small: bool) -> Self {
        let mut tree = vec![Place { of: None, parent: None, children: vec![], arrange: m[ROOT].arrange, cols: m[ROOT].cols, group: false, depth: 0 }];
        let mut at = BTreeMap::from([(ROOT, 0)]);
        for i in m.walk(ROOT) {
            let up = at[&m[i].parent.unwrap_or(ROOT)];
            let depth = if up == 0 { 0 } else { tree[up].depth + 1 };
            at.insert(i, tree.len());
            tree.push(Place { of: Some(i), parent: Some(up), children: vec![], arrange: m[i].arrange, cols: m[i].cols, group: false, depth });
            let me = tree.len() - 1;
            tree[up].children.push(me);
        }
        // Each row or column becomes an unseen grid around its members.
        for r in &m.rules {
            let members: Vec<At> = r.members.iter().map(|i| at[i]).collect();
            let up = tree[members[0]].parent.unwrap_or(0);
            let me = tree.len();
            let depth = tree[members[0]].depth;
            tree.push(Place {
                of: None,
                parent: Some(up),
                arrange: Some(Arrange::Grid),
                cols: if r.row { members.len() } else { 1 },
                group: true,
                depth,
                children: members.clone(),
            });
            let mut kids = Vec::new();
            for &c in &tree[up].children {
                if c == members[0] {
                    kids.push(me);
                } else if !members.contains(&c) {
                    kids.push(c);
                }
            }
            tree[up].children = kids;
            for c in members {
                tree[c].parent = Some(me);
            }
        }
        let n = tree.len();
        let ends: Vec<(At, At)> = m.edges.iter().map(|e| (at[&e.from], at[&e.to])).collect();
        let head = tree.iter().map(|t| t.of.filter(|_| !t.children.is_empty()).map(|i| Header::new(measure, &m[i]))).collect();
        let mut g = Engine {
            m,
            measure,
            down,
            small,
            head,
            ends,
            tops: vec![],
            rect: vec![Rect::default(); n],
            card: (0..n).map(|_| Card::default()).collect(),
            grid: vec![false; n],
            around: vec![false; n],
            card_w: MIN_CARD,
            list_w: 0.0,
            numbers: vec![],
            slots: BTreeMap::new(),
            warnings: vec![],
            runs: 0,
            plain: BTreeSet::new(),
            natural: vec![None; tree.len()],
            tree,
        };
        g.tops = g.ends.iter().map(|&(a, b)| g.lca(a, b)).collect();
        g
    }

    fn of(&self, n: At) -> Option<&'a Element> {
        self.tree[n].of.map(|i| &self.m[i])
    }
    fn lca(&self, a: At, b: At) -> At {
        let mut seen = BTreeSet::new();
        let mut p = Some(a);
        while let Some(x) = p {
            seen.insert(x);
            p = self.tree[x].parent;
        }
        let mut p = b;
        while !seen.contains(&p) {
            p = self.tree[p].parent.unwrap_or(0);
        }
        p
    }
    fn index(&self, n: At) -> usize {
        self.tree[n].parent.and_then(|p| self.tree[p].children.iter().position(|&c| c == n)).unwrap_or(0)
    }

    fn run(&mut self) -> Result<(Scene, usize), Failed> {
        for i in 1..self.tree.len() {
            if self.tree[i].children.is_empty()
                && let Some(n) = self.of(i)
            {
                // Cards share one width, so rows and columns line up.
                let want = words_width(self.measure, n, MAX_TEXT * 0.85);
                self.card_w = self.card_w.max(snap(want.min(MAX_TEXT) + Frame::new(self.measure, n, self.small).beside()));
                self.list_w = self.list_w.max(snap(list_width(self.m, self.measure, n, self.small)));
            }
        }
        self.choose_grids();
        for (i, &(a, b)) in self.ends.iter().enumerate() {
            for (n, out) in [(a, true), (b, false)] {
                if let Some(p) = self.tree[n].parent
                    && self.grid[p]
                    && self.tops[i] != p
                    && self.slot(n, out).card.is_none()
                {
                    self.around[p] = true;
                }
            }
        }
        let numbered = crate::trail::numbered(self.m, self.measure);
        let mut k = 0;
        self.numbers = self
            .m
            .edges
            .iter()
            .map(|e| {
                (numbered && !e.label.is_empty()).then(|| {
                    k += 1;
                    k
                })
            })
            .collect();

        let mut paths = Vec::new();
        self.size(0, 0.0, &mut paths)?;
        // Children are stored relative to their parent until this point.
        let mut order = Vec::new();
        let mut todo = vec![0];
        while let Some(n) = todo.pop() {
            let o = self.rect[n];
            for &c in &self.tree[n].children {
                self.rect[c].x += o.x;
                self.rect[c].y += o.y;
            }
            if self.tree[n].of.is_some() {
                order.push(n);
            }
            todo.extend(self.tree[n].children.iter().rev());
        }
        for p in &mut paths {
            self.finish(p);
        }
        paths.sort_by_key(|p| p.edge);
        if self.m.ask.view == Some(View::Entities) {
            self.gather(&mut paths);
        }
        self.bounds(&mut paths);
        let broken = self.broken();
        Ok((self.scene(&order, paths), broken))
    }

    /// Decides which containers are packed. A grid can take lines to its direct
    /// children only, so anything deeper turns it back into a flow.
    fn choose_grids(&mut self) {
        let mut touched = vec![false; self.tree.len()];
        for (i, &(a, b)) in self.ends.iter().enumerate() {
            let top = self.tops[i];
            touched[top] = true;
            for n in [a, b] {
                let mut p = self.tree[n].parent.unwrap_or(0);
                while p != top {
                    touched[p] = true;
                    p = self.tree[p].parent.unwrap_or(0);
                }
            }
        }
        for n in 0..self.tree.len() {
            let t = &self.tree[n];
            self.grid[n] = !t.children.is_empty() && (t.arrange == Some(Arrange::Grid) || (t.arrange.is_none() && !touched[n]));
        }
        let mut drop = BTreeSet::new();
        for (i, &(a, b)) in self.ends.iter().enumerate() {
            let top = self.tops[i];
            for n in [a, b] {
                let near = self.tree[n].parent.unwrap_or(0);
                let mut p = near;
                while p != top {
                    if p != near {
                        drop.insert(p);
                    }
                    p = self.tree[p].parent.unwrap_or(0);
                }
                if near != top {
                    drop.insert(top);
                }
            }
            if self.grid[top] && ((!self.m.edges[i].label.is_empty() && !self.tree[top].group) || !self.adjacent(top, a, b)) {
                drop.insert(top);
            }
        }
        for n in drop {
            if self.grid[n] {
                self.grid[n] = false;
                if self.tree[n].arrange == Some(Arrange::Grid) && !self.tree[n].group {
                    let (name, at) = self.of(n).map_or(("the diagram".into(), Span::default()), |e| (format!("`{}`", e.path), e.at.clone()));
                    self.warnings.push(Warning { at, text: format!("{name} uses flow layout, because lines reach inside its grid") });
                }
            }
        }
    }

    fn adjacent(&self, p: At, a: At, b: At) -> bool {
        let c = self.columns(p);
        let (i, j) = (self.index(a), self.index(b));
        (i / c == j / c && i.abs_diff(j) == 1) || i.abs_diff(j) == c
    }

    fn columns(&self, n: At) -> usize {
        let t = &self.tree[n];
        let k = t.children.len();
        if t.cols > 0 {
            return t.cols.min(k);
        }
        if t.children.iter().any(|&c| !self.tree[c].children.is_empty()) {
            return 1;
        }
        match k {
            0..=3 => k.max(1),
            4 if self.card_w > 160.0 => 2,
            4 => 4,
            5 | 6 | 9 => 3,
            _ => 4,
        }
    }

    /// Keeps a container at least as wide as its own title row.
    fn header_width(&self, n: At) -> f64 {
        self.head[n].as_ref().map_or(0.0, Header::width)
    }

    fn insets(&self, n: At) -> (f64, f64) {
        if n == 0 {
            return (0.0, 0.0);
        }
        if self.tree[n].group {
            // Lines from outside may need to run around the first card.
            let crosses = self.ends.iter().any(|&(a, b)| self.inside(a, n) != self.inside(b, n));
            return if crosses { (self.lane(n), self.lane(n)) } else { (0.0, 0.0) };
        }
        let header = HEADER + self.head[n].as_ref().map_or(0.0, Header::extra);
        if self.down && !self.grid[n] {
            return (header + 16.0, PAD);
        }
        if self.around[n] {
            return (header + self.lane(n) - GAP, PAD + 8.0);
        }
        (header, PAD)
    }

    fn inside(&self, mut a: At, b: At) -> bool {
        loop {
            if a == b {
                return true;
            }
            match self.tree[a].parent {
                Some(p) => a = p,
                None => return false,
            }
        }
    }

    /// Room beside a card for lines that go around it, arrowheads included.
    fn lane(&self, n: At) -> f64 {
        if self.around[n] { 28.0 } else { GAP }
    }

    fn size(&mut self, n: At, want: f64, paths: &mut Vec<Path>) -> Result<(), Failed> {
        if self.tree[n].children.is_empty() {
            self.fill(n, want);
            Ok(())
        } else if self.grid[n] {
            self.pack(n, want, paths)
        } else {
            self.flow(n, want, paths)
        }
    }

    fn fill(&mut self, n: At, want: f64) {
        let Some(e) = self.of(n) else { return };
        let mut w = self.card_w.max(want);
        if self.list_w > 0.0 && !list(self.m, e).is_empty() {
            w = w.max(self.list_w);
        }
        let c = Card::new(self.m, self.measure, e, w, self.small);
        (self.rect[n].w, self.rect[n].h) = (c.w, c.h);
        self.card[n] = c;
    }

    fn pack(&mut self, n: At, want: f64, paths: &mut Vec<Path>) -> Result<(), Failed> {
        let cols = self.columns(n);
        let (top, side) = self.insets(n);
        let mut gap = (if n == 0 { 24.0 } else { GAP }).max(self.lane(n));
        let mine: Vec<usize> = (0..self.ends.len()).filter(|&i| self.tops[i] == n).collect();
        let pair = |i: usize| (self.ends[i].0.min(self.ends[i].1), self.ends[i].0.max(self.ends[i].1));
        let mut between: BTreeMap<(At, At), (usize, usize)> = BTreeMap::new();
        for &i in &mine {
            between.entry(pair(i)).or_default().0 += 1;
            if self.tree[n].group {
                let label = &self.m.edges[i].label;
                gap = gap.max(if label.is_empty() {
                    40.0
                } else if cols > 1 && self.numbers[i].is_none() {
                    snap(width(self.measure, Style::Small, label) + 52.0)
                } else {
                    56.0
                });
            }
        }
        let shifts: Vec<(usize, f64)> = mine
            .iter()
            .map(|&i| {
                let step = if self.m.edges[i].label.is_empty() { 12.0 } else { 20.0 };
                let Some((all, nth)) = between.get_mut(&pair(i)) else { return (i, 0.0) };
                *nth += 1;
                (i, step * ((*nth - 1) as f64 - (*all - 1) as f64 / 2.0))
            })
            .collect();
        let kids = self.tree[n].children.clone();
        let mut widths = vec![0.0f64; cols];
        for (i, &c) in kids.iter().enumerate() {
            // A throwaway pass finds natural widths before rows are stretched.
            // Without keeping them, each level of nesting would double the time.
            let w = match self.natural[c] {
                Some(w) => w,
                None => {
                    self.size(c, 0.0, &mut Vec::new())?;
                    *self.natural[c].insert(self.rect[c].w)
                }
            };
            widths[i % cols] = widths[i % cols].max(w);
        }
        let mut total = 2.0 * side + gap * (cols - 1) as f64 + widths.iter().sum::<f64>();
        let spare = want.max(self.header_width(n)) - total;
        if spare > 0.0 {
            widths.iter_mut().for_each(|w| *w += spare / cols as f64);
            total += spare;
        }
        let mut y = top;
        for row in kids.chunks(cols) {
            let (mut h, mut x) = (0.0f64, side);
            for (&c, &w) in row.iter().zip(&widths) {
                self.size(c, w, paths)?;
                (self.rect[c].x, self.rect[c].y) = (x, y);
                x += w + gap;
                h = h.max(self.rect[c].h);
            }
            for &c in row {
                self.rect[c].h = h;
            }
            y += h + gap;
        }
        (self.rect[n].w, self.rect[n].h) = (total, y - gap + side);
        paths.extend(shifts.into_iter().map(|(edge, shift)| Path { edge, points: vec![], label: None, inside: None, shift }));
        Ok(())
    }

    fn side(&self, out: bool) -> &'static str {
        match (self.down, out) {
            (true, true) => "SOUTH",
            (true, false) => "NORTH",
            (false, true) => "EAST",
            (false, false) => "WEST",
        }
    }

    fn options(&self, (top, side): (f64, f64), nested: bool) -> Value {
        let between = if self.m.edges.iter().any(|e| !e.label.is_empty()) { 30.0 } else { 48.0 };
        let mut o = json!({
            "elk.algorithm": "layered",
            "elk.direction": if self.down { "DOWN" } else { "RIGHT" },
            "elk.hierarchyHandling": "INCLUDE_CHILDREN",
            "elk.edgeRouting": "ORTHOGONAL",
            "elk.padding": format!("[top={top},left={side},bottom={side},right={side}]"),
            "elk.spacing.nodeNode": 24,
            "elk.layered.spacing.nodeNodeBetweenLayers": between,
            "elk.spacing.edgeNode": 16,
            "elk.layered.spacing.edgeNodeBetweenLayers": 16,
            "elk.spacing.edgeEdge": 12,
            "elk.layered.spacing.edgeEdgeBetweenLayers": 12,
            "elk.layered.nodePlacement.strategy": "NETWORK_SIMPLEX",
            "elk.layered.nodePlacement.networkSimplex.nodeFlexibility.default": "NONE",
            "elk.json.edgeCoords": "ROOT",
            "elk.json.shapeCoords": "PARENT",
        });
        if !nested {
            // ELK rejects this on nested containers.
            o["elk.layered.considerModelOrder.strategy"] = "NODES_AND_EDGES".into();
            if matches!(self.m.ask.view, Some(View::Entities | View::Meaning)) {
                // Nothing is nested here, so ELK can keep the parts that no
                // line joins clear of each other.
                o["elk.hierarchyHandling"] = "SEPARATE_CHILDREN".into();
            }
        }
        o
    }

    /// Lists the places one ELK run covers, sizing the cards and grids among
    /// them.
    fn build(&mut self, p: At, nodes: &mut BTreeMap<At, Value>, tree: &mut Vec<(At, At)>, paths: &mut Vec<Path>) -> Result<(), Failed> {
        let kids = self.tree[p].children.clone();
        let mut tallest = 0.0f64;
        for &c in &kids {
            tree.push((p, c));
            nodes.insert(c, json!({"id": format!("n{c}"), "ports": []}));
            if !self.tree[c].children.is_empty() && !self.grid[c] {
                self.build(c, nodes, tree, paths)?;
                let mut o = self.options(self.insets(c), true);
                o["elk.nodeSize.constraints"] = "MINIMUM_SIZE".into();
                // ELK turns a downward drawing on its side, but not this size.
                let (w, h) = (self.header_width(c), 80.0);
                o["elk.nodeSize.minimum"] = if self.down { format!("({h},{w})") } else { format!("({w},{h})") }.into();
                if let Some(v) = nodes.get_mut(&c) {
                    v["layoutOptions"] = o;
                }
                continue;
            }
            self.size(c, 0.0, paths)?;
            if self.tree[c].children.is_empty() && self.card[c].is_plain() {
                tallest = tallest.max(self.rect[c].h);
            }
        }
        for &c in &kids {
            let leaf = self.tree[c].children.is_empty();
            if leaf && self.card[c].is_plain() {
                self.rect[c].h = tallest;
            }
            if (leaf || self.grid[c])
                && let Some(v) = nodes.get_mut(&c)
            {
                v["width"] = self.rect[c].w.into();
                v["height"] = self.rect[c].h.into();
            }
        }
        Ok(())
    }

    fn flow(&mut self, n: At, want: f64, paths: &mut Vec<Path>) -> Result<(), Failed> {
        let mut nodes = BTreeMap::new();
        let mut tree = Vec::new();
        self.build(n, &mut nodes, &mut tree, paths)?;
        let mine: Vec<usize> = (0..self.ends.len())
            .filter(|&i| {
                let top = self.tops[i];
                (top == n || nodes.contains_key(&top)) && !self.grid[top]
            })
            .collect();

        // Lines join up where they leave one card or arrive at one card, never
        // both. Joining both would draw A to C when only A to B, D to B and D
        // to C exist.
        let m = self.m;
        let aimed = m.edges.iter().any(|e| e.rows != (None, None));
        let fans_of = |i: usize| -> [(Id, Line, End, usize, Option<usize>); 2] {
            let e = &m.edges[i];
            [(e.from, e.line, e.tail, 0, e.rows.0), (e.to, e.line, e.head, 1, e.rows.1)]
        };
        let mut fans: BTreeMap<_, usize> = BTreeMap::new();
        for i in 0..self.ends.len() {
            for f in fans_of(i) {
                *fans.entry(f).or_default() += 1;
            }
        }
        let end_of = |i: usize, k: usize, card: At| {
            let e: &Edge = &m.edges[i];
            LineEnd { card, line: e.line, end: if k == 0 { e.tail } else { e.head }, out: k == 0 }
        };
        let mut touched = BTreeSet::new();
        for &i in &mine {
            for (k, card) in [self.ends[i].0, self.ends[i].1].into_iter().enumerate() {
                if !nodes.contains_key(&card) {
                    let (key, v) = (self.slot(card, k == 0), end_of(i, k, card));
                    let list = self.slots.entry(key).or_default();
                    if !list.contains(&v) {
                        list.push(v);
                    }
                    touched.insert(key);
                }
            }
        }
        for key in touched {
            let mut list = self.slots.remove(&key).unwrap_or_default();
            list.sort_by_key(|a| (!a.out, std::cmp::Reverse(self.index(a.card))));
            self.slots.insert(key, list);
        }

        let mut edges = Vec::new();
        let mut inner = BTreeMap::new();
        let mut ports = BTreeSet::new();
        for &i in &mine {
            let e = &m.edges[i];
            let mut ids = Vec::new();
            let mut parts = Vec::new();
            for (k, card) in [self.ends[i].0, self.ends[i].1].into_iter().enumerate() {
                let out = k == 0;
                if let Some(v) = nodes.get_mut(&card) {
                    // One port per group of joined lines. Lines of different
                    // kinds are never in one group.
                    let [a, b] = fans_of(i);
                    let hub = if fans[&b] > fans[&a] { b } else { a };
                    let end = if out { e.tail } else { e.head };
                    let row = if out { e.rows.0 } else { e.rows.1 };
                    let mut port = format!("n{card}-{}-{}-{k}-{}-{}", e.line.name(), end.word(), hub.0.0, hub.3);
                    if aimed {
                        port += &format!("-{row:?}-{:?}", hub.4);
                    }
                    if ports.insert(port.clone()) {
                        if v["layoutOptions"].is_null() {
                            v["layoutOptions"] = json!({});
                        }
                        // ELK gives a container more ports for the lines that
                        // go inside it, and fails if these are held in place.
                        if v.get("width").is_some() {
                            v["layoutOptions"]["elk.portConstraints"] = if aimed { "FIXED_POS" } else { "FIXED_SIDE" }.into();
                        }
                        if self.of(card).is_some_and(|e| e.paint.look == Look::Icon) {
                            let (r, (wide, low)) = (self.rect[card], self.card[card].icon_end());
                            let side = ((r.w - wide) / 2.0).max(0.0);
                            v["layoutOptions"]["elk.spacing.portsSurrounding"] =
                                if self.down { format!("[top=0,left={side},bottom=0,right={side}]") } else { format!("[top=8,left=0,bottom={},right=0]", r.h - low) }.into();
                        }
                        let mut spot = json!({"id": port, "width": 0, "height": 0, "layoutOptions": {"elk.port.side": self.side(out)}});
                        if aimed && v.get("width").is_some() {
                            (spot["x"], spot["y"]) = (if out { self.rect[card].w } else { 0.0 }.into(), self.card[card].row(row).into());
                        }
                        push(&mut v["ports"], spot);
                    }
                    ids.push(port);
                    parts.push(Inner::default());
                    continue;
                }
                let host = self.tree[card].parent.unwrap_or(0);
                let (at, path) = self.grid_port(host, card, out, end_of(i, k, card));
                let port = format!("e{i}-{k}");
                if let Some(v) = nodes.get_mut(&host) {
                    v["layoutOptions"] = json!({"elk.portConstraints": "FIXED_POS"});
                    push(&mut v["ports"], json!({"id": port, "x": at.x, "y": at.y, "width": 0, "height": 0, "layoutOptions": {"elk.port.side": self.side(out)}}));
                }
                ids.push(port);
                parts.push(Inner { grid: host, path });
            }
            let mut v = json!({"id": format!("e{i}"), "sources": [ids[0]], "targets": [ids[1]]});
            if !e.label.is_empty() {
                let (w, h) = if self.numbers[i].is_some() { (2.0 * BADGE_R + 4.0, 2.0 * BADGE_R + 4.0) } else { (width(self.measure, Style::Small, &e.label).ceil() + 12.0, 18.0) };
                v["labels"] = json!([{"text": e.label, "width": w, "height": h,
                    "layoutOptions": {"elk.edgeLabels.inline": true, "elk.edgeLabels.placement": "CENTER"}}]);
            }
            edges.push(v);
            let to = parts.pop().unwrap_or_default();
            let from = parts.pop().unwrap_or_default();
            inner.insert(i, (from, to));
        }
        // Children go into their parents from the deepest up.
        let mut kids: BTreeMap<At, Vec<Value>> = BTreeMap::new();
        for &(p, c) in tree.iter().rev() {
            let mut v = nodes.remove(&c).unwrap_or_default();
            if let Some(mut k) = kids.remove(&c) {
                k.reverse();
                v["children"] = k.into();
            }
            kids.entry(p).or_default().push(v);
        }
        let mut top = kids.remove(&n).unwrap_or_default();
        top.reverse();
        // `json!` would copy the lists.
        let mut graph = json!({"id": "root", "layoutOptions": self.options(self.insets(n), false)});
        (graph["children"], graph["edges"]) = (top.into(), edges.into());
        if self.plain.contains(&self.runs) {
            replace(&mut graph, "elk.layered.nodePlacement.strategy", "BRANDES_KOEPF");
        }
        let done = crate::elk::run(graph).map_err(Failed)?;
        self.runs += 1;

        let num = |v: &Value| v.as_f64().unwrap_or(0.0);
        let wide = num(&done["width"]);
        self.rect[n].w = wide.max(self.header_width(n)).max(want);
        self.rect[n].h = num(&done["height"]);
        let shift = (self.rect[n].w - wide) / 2.0;
        let mut todo: Vec<(&Value, f64)> = done["children"].as_array().into_iter().flatten().map(|v| (v, shift)).collect();
        while let Some((v, dx)) = todo.pop() {
            let at: At = v["id"].as_str().and_then(|s| s[1..].parse().ok()).ok_or_else(|| Failed("a node lost its name".into()))?;
            self.rect[at] = Rect { x: num(&v["x"]) + dx, y: num(&v["y"]), w: num(&v["width"]), h: num(&v["height"]) };
            todo.extend(v["children"].as_array().into_iter().flatten().map(|v| (v, 0.0)));
        }
        for v in done["edges"].as_array().into_iter().flatten() {
            let edge: usize = v["id"].as_str().and_then(|s| s[1..].parse().ok()).ok_or_else(|| Failed("a line lost its name".into()))?;
            let point = |p: &Value| Point { x: num(&p["x"]) + shift, y: num(&p["y"]) };
            let mut points = Vec::new();
            for s in v["sections"].as_array().into_iter().flatten() {
                points.push(point(&s["startPoint"]));
                points.extend(s["bendPoints"].as_array().into_iter().flatten().map(point));
                points.push(point(&s["endPoint"]));
            }
            if points.len() < 2 {
                return Err(Failed(format!("no path for the connection at {}", self.m.edges[edge].at)));
            }
            let l = &v["labels"][0];
            let label = l["x"].is_number().then(|| Rect { x: num(&l["x"]) + shift, y: num(&l["y"]), w: num(&l["width"]), h: num(&l["height"]) });
            let (from, to) = inner.remove(&edge).unwrap_or_default();
            paths.push(Path { edge, points, label, inside: Some((n, from, to)), shift: 0.0 });
        }
        Ok(())
    }

    fn slot(&self, card: At, out: bool) -> Berth {
        let grid = self.tree[card].parent.unwrap_or(0);
        let (cols, i, all) = (self.columns(grid), self.index(card), self.tree[grid].children.len());
        let (near, mut gap) = if self.down {
            (if out { i + cols >= all } else { i < cols }, i % cols)
        } else {
            (if out { i % cols == cols - 1 || i == all - 1 } else { i.is_multiple_of(cols) }, i / cols)
        };
        if near {
            return Berth { grid, card: Some(card), gap: 0, out };
        }
        if out {
            gap += 1; // arrivals pass one side of a card, departures the other
        }
        Berth { grid, card: None, gap, out: false }
    }

    /// Finds where a line meets the outside of a grid, and the way from there
    /// to the card. Cards on the near side connect straight across. Others are
    /// reached along the gap beside them, so lines never cross a card.
    fn grid_port(&self, grid: At, card: At, out: bool, line: LineEnd) -> (Point, Vec<Point>) {
        let key = self.slot(card, out);
        let list = &self.slots[&key];
        let k = list.len() as f64;
        let i0 = list.iter().position(|l| *l == line).unwrap_or(0) as f64 - (k - 1.0) / 2.0;
        let half = self.lane(grid) / 2.0;
        let (gr, c) = (self.rect[grid], self.rect[card]);
        let shift = i0 * ((c.h - 12.0) / k).min(10.0);
        let track = i0 * (14.0 / k).min(6.0);
        let turn = -shift; // the outermost line turns off last
        let (cx, cy) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
        let p = |x, y| Point { x, y };
        if self.down {
            let (edge, face) = if out { (gr.h, c.bottom()) } else { (0.0, c.y) };
            if key.card.is_some() {
                return (p(cx + shift, edge), vec![p(cx + shift, face)]);
            }
            let (x, side) = if out { (c.right() + half + track, c.right()) } else { (c.x - half + track, c.x) };
            return (p(x, edge), vec![p(x, cy + turn), p(side, cy + turn)]);
        }
        let (edge, face) = if out { (gr.w, c.right()) } else { (0.0, c.x) };
        if key.card.is_some() {
            return (p(edge, cy + shift), vec![p(face, cy + shift)]);
        }
        let (y, side) = if out { (c.bottom() + half + track, c.bottom()) } else { (c.y - half + track, c.y) };
        (p(edge, y), vec![p(cx + 2.0 * turn, y), p(cx + 2.0 * turn, side)])
    }

    /// Moves a path to its final place and joins on the parts inside grids.
    fn finish(&self, r: &mut Path) {
        let p = |x, y| Point { x, y };
        match &r.inside {
            None => {
                let (a, b) = (self.rect[self.ends[r.edge].0], self.rect[self.ends[r.edge].1]);
                // Neighbours can differ in size, so the line takes the middle
                // they share.
                let ay = (a.y.max(b.y) + a.bottom().min(b.bottom())) / 2.0 + r.shift;
                let ax = (a.x.max(b.x) + a.right().min(b.right())) / 2.0 + r.shift;
                r.points = if a.right() <= b.x {
                    vec![p(a.right(), ay), p(b.x, ay)]
                } else if b.right() <= a.x {
                    vec![p(a.x, ay), p(b.right(), ay)]
                } else if a.y < b.y {
                    vec![p(ax, a.bottom()), p(ax, b.y)]
                } else {
                    vec![p(ax, a.y), p(ax, b.bottom())]
                };
            }
            Some((n, from, to)) => {
                let o = self.rect[*n];
                let (f, t) = (self.rect[from.grid], self.rect[to.grid]);
                let mut pts: Vec<Point> = from.path.iter().rev().map(|q| p(q.x + f.x, q.y + f.y)).collect();
                pts.extend(r.points.iter().map(|q| p(q.x + o.x, q.y + o.y)));
                pts.extend(to.path.iter().map(|q| p(q.x + t.x, q.y + t.y)));
                r.points = pts;
                if let Some(l) = &mut r.label {
                    l.x += o.x;
                    l.y += o.y;
                }
            }
        }
        // ELK rounds positions, which can leave a joint a pixel out.
        for i in 1..r.points.len() {
            let q = r.points[i - 1];
            if (q.x - r.points[i].x).abs() < 2.0 {
                r.points[i].x = q.x;
            }
            if (q.y - r.points[i].y).abs() < 2.0 {
                r.points[i].y = q.y;
            }
        }
        r.points = simplify(&r.points);
        let label = &self.m.edges[r.edge].label;
        if !label.is_empty() && r.label.is_none() {
            let (mut best, mut at) = (-1.0, Point::default());
            for s in r.points.windows(2) {
                let l = (s[0].x - s[1].x).abs() + (s[0].y - s[1].y).abs();
                if l > best {
                    (best, at) = (l, p((s[0].x + s[1].x) / 2.0, (s[0].y + s[1].y) / 2.0));
                }
            }
            let w = if self.numbers[r.edge].is_some() { 2.0 * BADGE_R } else { width(self.measure, Style::Small, label).ceil() + 12.0 };
            r.label = Some(Rect { x: at.x - w / 2.0, y: at.y - 9.0, w, h: 18.0 });
        }
    }

    /// Shifts everything so the drawing starts at the margin, and keeps the
    /// size on the root.
    /// Moves the parts of a flat drawing that no line joins, to fill a page.
    fn gather(&mut self, paths: &mut [Path]) {
        const GAP: f64 = 40.0;
        let mut part: Vec<At> = (0..self.tree.len()).collect();
        fn root(part: &mut [At], mut n: At) -> At {
            while part[n] != n {
                part[n] = part[part[n]];
                n = part[n];
            }
            n
        }
        for &(a, b) in &self.ends {
            let (a, b) = (root(&mut part, a), root(&mut part, b));
            part[a.max(b)] = a.min(b);
        }
        let mut sizes: BTreeMap<At, Rect> = BTreeMap::new();
        for (n, r) in self.rect.iter().enumerate().skip(1) {
            let at = sizes.entry(root(&mut part, n)).or_insert(*r);
            *at = at.with(r);
        }
        for p in paths.iter() {
            if let Some(at) = sizes.get_mut(&root(&mut part, self.ends[p.edge].0)) {
                p.points.iter().for_each(|q| *at = at.with(&Rect { x: q.x, y: q.y, w: 0.0, h: 0.0 }));
                p.label.iter().for_each(|l| *at = at.with(l));
            }
        }
        let blocks: Vec<(f64, f64)> = sizes.values().map(|r| (r.w, r.h)).collect();
        let to: BTreeMap<At, Point> = sizes.iter().zip(crate::pack::pack(&blocks, GAP, PAGE)).map(|((&n, r), (x, y))| (n, Point { x: x - r.x, y: y - r.y })).collect();
        for (n, r) in self.rect.iter_mut().enumerate().skip(1) {
            let by = to[&root(&mut part, n)];
            (r.x, r.y) = (r.x + by.x, r.y + by.y);
        }
        for p in paths {
            let by = to[&root(&mut part, self.ends[p.edge].0)];
            p.points.iter_mut().for_each(|q| (q.x, q.y) = (q.x + by.x, q.y + by.y));
            p.label.iter_mut().for_each(|l| (l.x, l.y) = (l.x + by.x, l.y + by.y));
        }
    }

    fn bounds(&mut self, paths: &mut [Path]) {
        const MARGIN: f64 = 4.0;
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        let mut see = |x: f64, y: f64| {
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        };
        for (r, t) in self.rect.iter().zip(&self.tree) {
            if t.of.is_some() {
                see(r.x, r.y);
                see(r.right(), r.bottom());
            }
        }
        for p in paths.iter() {
            p.points.iter().for_each(|q| see(q.x, q.y));
            if let Some(l) = &p.label {
                see(l.x, l.y);
                see(l.right(), l.bottom());
            }
        }
        if lo.0 > hi.0 {
            (lo, hi) = ((0.0, 0.0), (0.0, 0.0)); // nothing to draw
        }
        let (dx, dy) = (MARGIN - lo.0, MARGIN - lo.1);
        for r in &mut self.rect {
            r.x += dx;
            r.y += dy;
        }
        for p in paths.iter_mut() {
            for q in &mut p.points {
                q.x += dx;
                q.y += dy;
            }
            if let Some(l) = &mut p.label {
                l.x += dx;
                l.y += dy;
            }
        }
        self.rect[0] = Rect { x: 0.0, y: 0.0, w: (hi.0 - lo.0 + 2.0 * MARGIN).ceil(), h: (hi.1 - lo.1 + 2.0 * MARGIN).ceil() };
    }

    /// Counts the rows and columns the drawing doesn't follow.
    fn broken(&mut self) -> usize {
        let at: BTreeMap<Id, Rect> = self.tree.iter().zip(&self.rect).filter_map(|(t, r)| t.of.map(|i| (i, *r))).collect();
        let mut n = 0;
        for r in &self.m.rules {
            let good = r.members.windows(2).all(|w| {
                let (p, c) = (at[&w[0]], at[&w[1]]);
                if r.row { p.right() <= c.x && p.y < c.bottom() && c.y < p.bottom() } else { p.bottom() <= c.y && p.x < c.right() && c.x < p.right() }
            });
            if !good {
                n += 1;
                let word = if r.row { "row" } else { "column" };
                self.warnings.push(Warning {
                    at: r.at.clone(),
                    text: format!("this {word} couldn't be kept, because lines join elements that aren't neighbours in it or reach inside them"),
                });
            }
        }
        n
    }

    fn scene(&mut self, order: &[At], paths: Vec<Path>) -> Scene {
        let mut boxes = Vec::new();
        for &n in order {
            let Some(e) = self.of(n) else { continue };
            let (r, depth) = (self.rect[n], self.tree[n].depth);
            let cut = match &self.head[n] {
                Some(h) => {
                    boxes.push(h.draw(e, r, depth));
                    h.cut.then(|| Warning { at: e.at.clone(), text: format!("the words on `{}` are too long for a container, so the end is left off", e.path) })
                }
                None => {
                    boxes.push(self.card[n].draw(e, r, depth));
                    self.card[n].cut.map(|c| c.warning(e))
                }
            };
            self.warnings.extend(cut);
        }
        let lines = paths.into_iter().map(|p| Placed { label: p.label, number: self.numbers[p.edge], ..Placed::new(Cow::Borrowed(&self.m.edges[p.edge]), p.points) }).collect();
        scene(
            self.m,
            self.measure,
            Plan { width: self.rect[0].w, height: self.rect[0].h, ground: vec![], boxes, lines, warnings: std::mem::take(&mut self.warnings), plain: false },
        )
    }
}

/// Changes one layout option on a graph and everything inside it.
fn replace(graph: &mut Value, option: &str, to: &str) {
    if let Some(v) = graph.pointer_mut(&format!("/layoutOptions/{option}")) {
        *v = to.into();
    }
    if let Some(kids) = graph.get_mut("children").and_then(Value::as_array_mut) {
        kids.iter_mut().for_each(|k| replace(k, option, to));
    }
}

fn push(list: &mut Value, v: Value) {
    if let Some(l) = list.as_array_mut() {
        l.push(v);
    }
}
