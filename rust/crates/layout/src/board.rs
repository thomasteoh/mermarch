//! Elements in the columns and bands the author named. Lines leave a card
//! sideways, run up or down the gutter between two columns, and cross other
//! columns in the channels between rows or through empty cells.

use crate::card::*;
use crate::cells::{Block, Cells, Link, Margins, Mouth};
use crate::finish::{Placed, Plan, leaves, scene, simplify};
use crate::near::{Near, meets};
use crate::scene::*;
use crate::strands::{self, Strand};
use crate::text::{flat, width};
use crate::{Measure, Style};
use mermarch_core::kinds::*;
use mermarch_core::{Id, Model};
use std::collections::{BTreeMap, BTreeSet};

const STEP: f64 = 6.0; // between lines that run side by side
const PORT: f64 = 8.0; // between lines touching one side of a card
const EDGE: f64 = 9.0; // from a port to the end of a card's side
const BAND_TITLE: f64 = 28.0;
const COLUMN_TITLE: f64 = 20.0;
/// Cards widen until the board is this wide, the most that A4 can hold at a
/// readable size.
const WIDEST: f64 = 604.0 * 14.0 / 8.2;

/// Every line of one style leaving one card.
type Net = (Mouth, Line, End);

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// One gutter.
    Direct,
    /// Along the source's own row, then one gutter.
    Ahead,
    /// One gutter, then along the target's row.
    Late,
    /// Gutter, channel, gutter.
    Channel,
    /// Straight between neighbours in a column.
    Upright { row: usize, col: usize, nth: usize },
}

/// How a line travels. Gutter `g` is left of column `g`.
#[derive(Clone, Copy)]
struct Way {
    how: How,
    g1: usize,
    g2: usize,
    gap: usize,
    /// Which side of each card it uses.
    right1: bool,
    right2: bool,
}

/// Where lines touch a card. Lines join before a card only when each of them
/// goes nowhere else, so a shared arrowhead never suggests a connection that
/// isn't there.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    at: Mouth,
    right: bool,
    out: bool,
    net: Option<Net>,
    line: Line,
    end: End,
}

/// Every level and every upright stretch, each in order across the board, with
/// the line it belongs to.
struct Runs<'a>([Vec<&'a (usize, Rect)>; 2]);

type Run = (usize, Rect);

impl<'a> Runs<'a> {
    fn new(all: &'a [(usize, Rect)]) -> Self {
        let (mut level, mut upright): (Vec<&Run>, Vec<&Run>) = all.iter().partition(|r| r.1.h == 0.0);
        level.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        upright.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        Self([level, upright])
    }

    fn each(&self, r: &Rect, mut see: impl FnMut(usize, &Rect)) {
        for (list, upright) in self.0.iter().zip([false, true]) {
            let at = |o: &Rect| if upright { o.x } else { o.y };
            let end = if upright { r.right() } else { r.bottom() };
            let from = list.partition_point(|o| at(&o.1) <= at(r));
            list[from..].iter().take_while(|o| at(&o.1) < end).filter(|o| meets(r, &o.1, 0.0)).for_each(|o| see(o.0, &o.1));
        }
    }
}

/// How many places for a label are priced at once.
const PART: usize = 32;

struct Port {
    row: usize,
    right: bool,
    out: bool,
    at: Id,
    /// How far up or down its lines go, on average.
    pull: f64,
    lines: f64,
    gutters: BTreeSet<usize>,
    mates: Vec<usize>,
}

impl Port {
    fn lean(&self) -> f64 {
        self.pull / self.lines - self.row as f64
    }
}

/// Everything that's settled before widths are known.
struct Board<'a> {
    m: &'a Model,
    measure: Measure<'a>,
    leaves: Vec<Id>,
    cells: Cells,
    edge: Margins,
    links: Vec<Link<'a>>,
    ways: Vec<Way>,
    ends: Vec<Option<(usize, usize)>>,
    ports: Vec<Port>,
    uprights: BTreeMap<(usize, usize), usize>,
    /// First row of each band, and the end.
    first: Vec<usize>,
    band_of: Vec<usize>,
    /// The band that carries the column names.
    headed: Option<usize>,
    /// Extra height for rows whose ports didn't fit.
    taller: Vec<f64>,
    /// Room for numbers beside a card.
    room_l: Vec<f64>,
    room_r: Vec<f64>,
}

/// A board with its positions.
struct Laid {
    w: f64,
    h: f64,
    gut_x: Vec<f64>,
    col_x: Vec<f64>,
    row_y: Vec<f64>,
    heights: Vec<f64>,
    card_w: f64,
    /// Top and bottom of each band.
    panels: Vec<(f64, f64)>,
    paths: Vec<Vec<Point>>,
    cards: Vec<Card>,
}

fn net(l: &Link) -> Net {
    (l.from, l.edge.line, l.edge.tail)
}

/// The channel strand of a net, and the gutter strand: its gutter, where it
/// came from, and the row it started in.
type Lane = (usize, Net);
type Trunk = (usize, Net, Option<usize>, usize);

pub fn arrange(m: &Model, measure: Measure) -> Scene {
    let mut b = Board::new(m, measure);
    let (narrow, natural) = b.widths();
    let mut laid = b.fit(narrow, natural);
    let mut tags = b.number(&laid, vec![]);
    // A number with no stretch of line to itself gets room beside the card.
    let mut more = false;
    for &i in &tags.tight {
        let w = b.ways[i];
        if matches!(w.how, How::Upright { .. }) {
            continue;
        }
        more = true;
        if w.right2 { b.room_l[w.g2] = 20.0 } else { b.room_r[w.g2] = 20.0 }
    }
    if more {
        let mut kept = Vec::new();
        if laid.card_w == narrow {
            // Placing them all again finds slightly better places, but takes too
            // long on a large board.
            if b.links.len() > 300 {
                kept = std::mem::take(&mut tags.at);
                tags.tight.iter().for_each(|&i| kept[i] = None);
            }
            b.spread(&mut laid, &mut kept);
        } else {
            laid = b.fit(narrow, natural);
        }
        tags = b.number(&laid, kept);
    }
    b.scene(laid, tags)
}

impl<'a> Board<'a> {
    fn new(m: &'a Model, measure: Measure<'a>) -> Self {
        let leaves = leaves(m);
        let cols = m.ask.columns.len().max(1);
        let bands = m.ask.bands.len().max(1);
        // Elements with a column are spread evenly down it. The rest of a band
        // fills the columns from the left, in the order declared.
        let mut in_band: Vec<Vec<Id>> = vec![vec![]; bands];
        for &i in &leaves {
            in_band[m[i].band.unwrap_or(bands - 1).min(bands - 1)].push(i);
        }
        let (mut slots, mut first, mut headed, mut rows) = (Vec::new(), Vec::new(), None, 0);
        for (b, list) in in_band.iter().enumerate() {
            first.push(rows);
            let mut lists = vec![Vec::new(); cols];
            let mut free = Vec::new();
            for &i in list {
                match m[i].column {
                    Some(c) => lists[c.min(cols - 1)].push(i),
                    None => free.push(i),
                }
            }
            let tall = lists.iter().map(Vec::len).max().unwrap_or(0);
            for (c, l) in lists.iter().enumerate() {
                slots.extend(l.iter().enumerate().map(|(i, &n)| (n, rows + (2 * i + 1) * tall / (2 * l.len()), c)));
            }
            if tall > 0 && headed.is_none() {
                headed = Some(b);
            }
            rows += tall;
            slots.extend(free.iter().enumerate().map(|(i, &n)| (n, rows + i / cols, i % cols)));
            rows += free.len().div_ceil(cols);
        }
        first.push(rows);
        let band_of = (0..bands).flat_map(|b| std::iter::repeat_n(b, first[b + 1] - first[b])).collect();
        let mut cells = Cells::new(m, rows, cols, &slots);
        let links = cells.links(m);
        let edge = cells.margins();
        let mut b = Board {
            m,
            measure,
            leaves,
            cells,
            edge,
            links,
            ways: vec![],
            ends: vec![],
            ports: vec![],
            uprights: BTreeMap::new(),
            first,
            band_of,
            headed,
            taller: vec![0.0; rows],
            room_l: vec![0.0; cols + 1],
            room_r: vec![0.0; cols + 1],
        };
        b.plan();
        b.touch();
        b
    }

    /// Whether a row has nothing strictly between two columns.
    fn empty(&self, row: usize, a: usize, b: usize) -> bool {
        (a.min(b) + 1..a.max(b)).all(|c| self.cells.card(row, c).is_none())
    }

    /// A column where one block stands right over the other in one band.
    fn upright(&self, a: Block, b: Block) -> Option<(usize, usize)> {
        let (hi, lo) = if a.r1 < b.r0 {
            (a, b)
        } else if b.r1 < a.r0 {
            (b, a)
        } else {
            return None;
        };
        if self.band_of[hi.r1] != self.band_of[lo.r0] {
            return None;
        }
        let full = |r, c| self.cells.card(r, c).is_some();
        (hi.c0.max(lo.c0)..=hi.c1.min(lo.c1)).find(|&c| full(hi.r1, c) && full(lo.r0, c) && (hi.r1 + 1..lo.r0).all(|r| !full(r, c))).map(|c| (hi.r1, c))
    }

    fn plan(&mut self) {
        let cols = self.cells.cols;
        let mut busy: BTreeMap<usize, usize> = BTreeMap::new();
        let mut taken: BTreeSet<Lane> = BTreeSet::new();
        for l in &self.links {
            let (a, b) = (self.cells.block(l.from.at), self.cells.block(l.to.at));
            if let Some((row, col)) = self.upright(a, b) {
                let n = self.uprights.entry((row, col)).or_default();
                *n += 1;
                self.ways.push(Way { how: How::Upright { row, col, nth: *n - 1 }, g1: 0, g2: 0, gap: 0, right1: false, right2: false });
                continue;
            }
            let (ra, rb) = (a.mid().0, b.mid().0);
            let mut w = Way { how: How::Direct, g1: 0, g2: 0, gap: 0, right1: false, right2: false };
            let mut over = false;
            if a.c1 < b.c0 {
                (w.right1, w.g1, w.g2) = (true, a.c1 + 1, b.c0);
            } else if b.c1 < a.c0 {
                (w.right2, w.g1, w.g2) = (true, a.c0, b.c1 + 1);
            } else {
                // They share a column, so both use the same side.
                over = true;
                let right = a.c1.max(b.c1) < cols - 1 || cols == 1;
                (w.right1, w.right2) = (right, right);
                (w.g1, w.g2) = if right { (a.c1 + 1, b.c1 + 1) } else { (a.c0, b.c0) };
            }
            // The columns that touch the gutters on the way.
            let (ca, cb) = (if w.right1 { a.c1 } else { a.c0 }, if w.right2 { b.c1 } else { b.c0 });
            if w.g1 == w.g2 {
            } else if !over && ra != rb && self.empty(rb, ca, cb) {
                w.how = How::Late;
            } else if !over && self.empty(ra, ca, cb) {
                w.how = How::Ahead;
            } else {
                w.how = How::Channel;
                let (lo, hi) = if ra == rb { (ra, ra + 1) } else { (ra.min(rb) + 1, ra.max(rb)) };
                let mut best = f64::INFINITY;
                for gap in lo..=hi {
                    let cost =
                        if taken.contains(&(gap, net(l))) { -1.0 } else { busy.get(&gap).copied().unwrap_or(0) as f64 + 0.1 * (gap as f64 - (ra + rb + 1) as f64 / 2.0).abs() };
                    if cost < best {
                        (best, w.gap) = (cost, gap);
                    }
                }
                if taken.insert((w.gap, net(l))) {
                    *busy.entry(w.gap).or_default() += 1;
                }
            }
            self.ways.push(w);
        }
    }

    /// Gives every line a port at each end.
    fn touch(&mut self) {
        let mut targets: BTreeMap<Net, BTreeSet<Mouth>> = BTreeMap::new();
        for l in &self.links {
            targets.entry(net(l)).or_default().insert(l.to);
        }
        let mut index: BTreeMap<Key, usize> = BTreeMap::new();
        for (l, w) in self.links.iter().zip(&self.ways) {
            if matches!(w.how, How::Upright { .. }) {
                self.ends.push(None);
                continue;
            }
            let (line, n) = (l.edge.line, net(l));
            let own = targets[&n].len() > 1 || l.edge.tail != End::None;
            let from = Key { at: l.from, right: w.right1, out: true, net: Some(n), line, end: l.edge.tail };
            let to = Key { at: l.to, right: w.right2, out: false, net: own.then_some(n), line, end: l.edge.head };
            let (ra, rb) = (self.cells.block(l.from.at).mid().0, self.cells.block(l.to.at).mid().0);
            let ports = &mut self.ports;
            let mut port = |k: Key, row: usize, far: usize| {
                let i = *index.entry(k).or_insert_with(|| {
                    ports.push(Port { row, right: k.right, out: k.out, at: k.at.at, pull: 0.0, lines: 0.0, gutters: BTreeSet::new(), mates: vec![] });
                    ports.len() - 1
                });
                ports[i].pull += far as f64;
                ports[i].lines += 1.0;
                i
            };
            let (i, j) = (port(from, ra, rb), port(to, rb, ra));
            let between = w.g1.min(w.g2)..=w.g1.max(w.g2);
            self.ports[i].gutters.insert(w.g1);
            self.ports[j].gutters.insert(w.g2);
            self.ports[i].mates.push(j);
            self.ports[j].mates.push(i);
            match w.how {
                How::Ahead => self.ports[i].gutters.extend(between),
                How::Late => self.ports[j].gutters.extend(between),
                _ => {}
            }
            self.ends.push(Some((i, j)));
        }
    }

    /// The narrowest card that keeps words whole, and the width cards would
    /// like.
    fn widths(&self) -> (f64, f64) {
        let (mut narrow, mut natural) = (112.0f64, 112.0f64);
        for &i in &self.leaves {
            let e = &self.m[i];
            let beside = Frame::new(self.measure, e, true).beside();
            // Whole words where possible.
            for w in e.label.split_whitespace() {
                narrow = narrow.max((self.measure.width(Style::Title, w).min(120.0) + beside).ceil());
            }
            natural = natural.max(words_width(self.measure, e, 120.0).min(150.0) + beside).max(list_width(self.m, self.measure, e, true));
        }
        (narrow, natural)
    }

    /// Widens the cards as far as the page allows.
    fn fit(&mut self, narrow: f64, natural: f64) -> Laid {
        let l = self.draw(narrow);
        let spare = (WIDEST - l.w) / self.cells.cols as f64;
        if spare > 4.0 && natural > narrow { self.draw(natural.ceil().min(narrow + spare.min(200.0).floor())) } else { l }
    }

    /// Opens up the room that numbers need, when cards keep their width. Nothing
    /// gets closer together, so numbers with a good place move with their lines.
    fn spread(&self, l: &mut Laid, tags: &mut [Tag]) {
        // Where each piece of room starts, and what's added from there on.
        let mut opens: Vec<(f64, f64)> = Vec::new();
        let mut sum = 0.0;
        for (c, g) in l.gut_x.iter().enumerate() {
            sum += self.room_l[c];
            opens.push((g - 10.0, sum));
            sum += self.room_r[c];
            opens.push((l.col_x.get(c).map_or(f64::INFINITY, |x| x - self.edge.before[c] - 10.0), sum));
        }
        let by = |x: f64| opens[..opens.partition_point(|o| o.0 < x)].last().map_or(0.0, |o| o.1);
        l.paths.iter_mut().flatten().for_each(|p| p.x += by(p.x));
        l.col_x.iter_mut().chain(&mut l.gut_x).for_each(|x| *x += by(*x));
        tags.iter_mut().flatten().for_each(|t| t.0.x += by(t.0.x + t.0.w / 2.0));
        l.w += sum;
    }

    fn draw(&mut self, card_w: f64) -> Laid {
        let cards = cards(self.m, self.measure, &self.leaves, card_w, true);
        let (rows, cols) = (self.cells.rows, self.cells.cols);
        let mut plain = vec![0.0f64; rows];
        for (&i, c) in self.leaves.iter().zip(&cards) {
            let r = self.cells.slot(i).0;
            plain[r] = plain[r].max(c.h);
        }
        let mut crowd: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for p in &self.ports {
            p.gutters.iter().for_each(|&g| *crowd.entry((p.row, g)).or_default() += 1);
        }
        for ((r, _), n) in crowd {
            plain[r] = plain[r].max(PORT * (n - 1) as f64 + 20.0);
        }
        let (heights, port_y) = loop {
            let heights: Vec<f64> = plain.iter().zip(&self.taller).map(|(a, b)| a + b).collect();
            match self.place(&heights) {
                Ok(y) => break (heights, y),
                Err(row) => self.taller[row] += 2.0 * PORT,
            }
        };

        // Channels, measured in gutters until the gutters have widths.
        let mut lanes: Vec<Vec<Strand>> = (0..=rows).map(|_| vec![]).collect();
        let mut lane_of: BTreeMap<Lane, usize> = BTreeMap::new();
        for (l, w) in self.links.iter().zip(&self.ways).filter(|(_, w)| w.how == How::Channel) {
            let i = *lane_of.entry((w.gap, net(l))).or_insert_with(|| {
                lanes[w.gap].push(Strand::default());
                lanes[w.gap].len() - 1
            });
            for (g, at) in [(w.g1, l.from.at), (w.g2, l.to.at)] {
                lanes[w.gap][i].join(g as f64, self.cells.block(at).mid().0 < w.gap);
            }
        }
        let bands = self.first.len() - 1;
        let titles = &self.m.ask;
        let (mut row_y, mut gap_y) = (vec![0.0; rows], vec![0.0; rows + 1]);
        let mut panels = vec![(0.0, 0.0); bands];
        let column_h = COLUMN_TITLE + 14.0 * (self.column_names(card_w).iter().map(Vec::len).max().unwrap_or(1).max(1) - 1) as f64;
        let mut y = 0.0;
        for gap in 0..=rows {
            for s in &mut lanes[gap] {
                (s.lo, s.hi) = (s.lo - 0.4, s.hi + 0.4);
            }
            let room = STEP * strands::arrange(&mut lanes[gap]).saturating_sub(1) as f64;
            if gap > 0 {
                y += self.edge.under[gap - 1];
                gap_y[gap] = y + 9.0;
                y += 18.0 + room;
            }
            if gap == rows {
                if let Some(&b) = self.band_of.last() {
                    panels[b].1 = y;
                }
                break;
            }
            let b = self.band_of[gap];
            if self.first[b] == gap {
                if gap > 0 {
                    panels[self.band_of[gap - 1]].1 = y;
                    y += 8.0;
                }
                panels[b].0 = y;
                if !titles.bands.is_empty() {
                    y += BAND_TITLE;
                }
                if self.headed == Some(b) && !titles.columns.is_empty() {
                    y += column_h;
                }
                if titles.bands.is_empty() && titles.columns.is_empty() {
                    y += 10.0;
                }
            }
            if gap == 0 {
                gap_y[0] = y + 4.0;
                if !lanes[0].is_empty() {
                    y += 14.0 + room;
                }
            }
            y += self.edge.over[gap];
            row_y[gap] = y;
            y += heights[gap];
        }

        // Gutters.
        let mut guts: Vec<Vec<Strand>> = (0..=cols).map(|_| vec![]).collect();
        let mut gut_of: BTreeMap<Trunk, usize> = BTreeMap::new();
        let mut join = |k: Trunk, a: (f64, bool), b: (f64, bool)| {
            let i = *gut_of.entry(k).or_insert_with(|| {
                guts[k.0].push(Strand::default());
                guts[k.0].len() - 1
            });
            guts[k.0][i].join(a.0, a.1);
            guts[k.0][i].join(b.0, b.1);
        };
        let ends: Vec<Option<(f64, f64)>> = self.ends.iter().map(|e| e.map(|(i, j)| (row_y[self.ports[i].row] + port_y[i], row_y[self.ports[j].row] + port_y[j]))).collect();
        let lane_y = |l: &Link, w: &Way| gap_y[w.gap] + STEP * lanes[w.gap][lane_of[&(w.gap, net(l))]].level as f64;
        for ((l, w), e) in self.links.iter().zip(&self.ways).zip(&ends) {
            let Some((y1, y2)) = *e else { continue };
            let (k1, k2) = self.trunks(l, w);
            let onward = w.g1 <= w.g2;
            match w.how {
                How::Direct if y1 != y2 || w.right1 == w.right2 => join(k1, (y1, w.right1), (y2, w.right2)),
                How::Ahead => join(k2, (y1, onward), (y2, w.right2)),
                How::Late => join(k1, (y1, w.right1), (y2, !onward)),
                How::Channel => {
                    let y = lane_y(l, w);
                    join(k1, (y1, w.right1), (y, !onward));
                    join(k2, (y, onward), (y2, w.right2));
                }
                _ => {}
            }
        }
        let mut x = 10.0;
        let (mut gut_x, mut col_x) = (vec![0.0; cols + 1], vec![0.0; cols]);
        for c in 0..=cols {
            if c > 0 {
                x += self.edge.after[c - 1];
            }
            let levels = strands::arrange(&mut guts[c]);
            x += self.room_l[c];
            gut_x[c] = x + 17.0;
            if levels > 0 {
                x += 34.0 + STEP * (levels - 1) as f64;
            } else if c > 0 && c < cols {
                x += 28.0;
            }
            x += self.room_r[c] + self.edge.before[c];
            if c < cols {
                col_x[c] = x;
                x += card_w;
            }
        }

        let rect = |r: usize, c: usize| Rect { x: col_x[c], y: row_y[r], w: card_w, h: heights[r] };
        let p = |x, y| Point { x, y };
        let paths = self
            .links
            .iter()
            .zip(&self.ways)
            .zip(&ends)
            .map(|((l, w), e)| {
                let (a, b) = (self.cells.frame(l.from.at, rect), self.cells.frame(l.to.at, rect));
                if let How::Upright { row, col, nth } = w.how {
                    let n = self.uprights[&(row, col)] as f64;
                    let x = col_x[col] + card_w / 2.0 + ((card_w - 16.0) / n).min(22.0) * (nth as f64 - (n - 1.0) / 2.0);
                    return if a.y < b.y { vec![p(x, a.bottom()), p(x, b.y)] } else { vec![p(x, a.y), p(x, b.bottom())] };
                }
                let Some((y1, y2)) = *e else { return vec![p(a.x, a.y), p(b.x, b.y)] };
                let (x1, x2) = (if w.right1 { a.right() } else { a.x }, if w.right2 { b.right() } else { b.x });
                let (k1, k2) = self.trunks(l, w);
                let at = |k: Trunk| gut_x[k.0] + STEP * guts[k.0][gut_of[&k]].level as f64;
                let mut pts = vec![p(x1, y1)];
                match w.how {
                    How::Direct if y1 == y2 && w.right1 != w.right2 => {}
                    How::Direct | How::Late => pts.extend([p(at(k1), y1), p(at(k1), y2)]),
                    How::Ahead => pts.extend([p(at(k2), y1), p(at(k2), y2)]),
                    _ => {
                        let y = lane_y(l, w);
                        pts.extend([p(at(k1), y1), p(at(k1), y), p(at(k2), y), p(at(k2), y2)]);
                    }
                }
                pts.push(p(x2, y2));
                simplify(&pts)
            })
            .collect();
        Laid { w: x + 10.0, h: y.max(20.0), gut_x, col_x, row_y, heights, card_w, panels, paths, cards }
    }

    /// The gutter strands a line uses.
    fn trunks(&self, l: &Link, w: &Way) -> (Trunk, Trunk) {
        let row = self.cells.block(l.from.at).mid().0;
        ((w.g1, net(l), None, row), (w.g2, net(l), (w.how == How::Channel).then_some(w.gap), row))
    }

    /// Finds a height for every port that keeps lines in one gutter apart, or
    /// names a row that's too short.
    fn place(&self, heights: &[f64]) -> Result<Vec<f64>, usize> {
        let lean: Vec<f64> = self.ports.iter().map(Port::lean).collect();
        let by_lean = |a: &usize, b: &usize| lean[*a].total_cmp(&lean[*b]).then(a.cmp(b));
        let mut order: Vec<usize> = (0..self.ports.len()).collect();
        order.sort_by(|a, b| self.ports[*b].out.cmp(&self.ports[*a].out).then(by_lean(a, b)));
        let mut sides: BTreeMap<(Id, bool), Vec<usize>> = BTreeMap::new();
        for (i, p) in self.ports.iter().enumerate() {
            sides.entry((p.at, p.right)).or_default().push(i);
        }
        let mut share = vec![0.0; self.ports.len()];
        for l in sides.values_mut() {
            l.sort_by(by_lean);
            for (n, &i) in l.iter().enumerate() {
                share[i] = (n + 1) as f64 / (l.len() + 1) as f64;
            }
        }
        let mut y: Vec<Option<f64>> = vec![None; self.ports.len()];
        // Heights in use, by gutter and row, in order down the page.
        let mut claims: BTreeMap<(usize, usize), Vec<(f64, usize)>> = BTreeMap::new();
        for i in order {
            let p = &self.ports[i];
            let h = heights[p.row];
            let want = h * share[i];
            let clash = |v: f64, c: &(f64, usize)| (c.0 - v).abs() < PORT - 0.01 && !(c.0 == v && self.ports[c.1].out != p.out && p.mates.contains(&c.1));
            let fits = |v: f64| {
                (EDGE..=h - EDGE).contains(&v)
                    && p.gutters.iter().all(|&g| {
                        let list = claims.get(&(g, p.row)).map_or(&[][..], Vec::as_slice);
                        let from = list.partition_point(|c| c.0 <= v - PORT);
                        !list[from..].iter().take_while(|c| c.0 < v + PORT).any(|c| clash(v, c))
                    })
            };
            let mate = p.mates.iter().filter(|&&t| self.ports[t].row == p.row).filter_map(|&t| y[t]).find(|&v| fits(v));
            let found = mate.or_else(|| (0..h.ceil() as usize).flat_map(|s| [want + s as f64, want - s as f64]).find(|&v| fits(v))).ok_or(p.row)?;
            y[i] = Some(found);
            for &g in &p.gutters {
                let list = claims.entry((g, p.row)).or_default();
                let at = list.partition_point(|c| c.0 <= found);
                list.insert(at, (found, i));
            }
        }
        Ok(y.into_iter().map(Option::unwrap_or_default).collect())
    }

    fn column_names(&self, card_w: f64) -> Vec<Vec<mermarch_core::Rich>> {
        self.m.ask.columns.iter().map(|c| heading(self.measure, Style::Small, c, card_w, 2)).collect()
    }

    /// Finds a place for every label. Lines with the same words share a number,
    /// so the key stays short. Those in `kept` already have one.
    fn number(&self, l: &Laid, kept: Vec<Tag>) -> Tags {
        let mut out = Tags { at: vec![None; self.links.len()], tight: vec![] };
        if self.links.iter().all(|k| k.edge.label.is_empty()) {
            return out;
        }
        let inline = self.m.ask.labels == Some(Labels::Inline);
        let mut numbers = BTreeMap::new();
        let mut cards = Near::new(l.w, l.h);
        for &i in &self.leaves {
            let (r, c) = self.cells.slot(i);
            cards.add(Rect { x: l.col_x[c], y: l.row_y[r], w: l.card_w, h: l.heights[r] });
        }
        let mut stretches = Vec::new(); // line and rectangle
        for (i, p) in l.paths.iter().enumerate() {
            for s in p.windows(2) {
                let (u, v) = (s[0], s[1]);
                let r = Rect { x: u.x.min(v.x), y: u.y.min(v.y), w: (u.x - v.x).abs(), h: (u.y - v.y).abs() };
                stretches.push((i, r));
            }
        }
        let lines = Runs::new(&stretches);
        let mut done = Near::new(l.w, l.h);
        kept.iter().flatten().for_each(|t| done.add(t.0));
        for (i, k) in self.links.iter().enumerate().filter(|(_, k)| !k.edge.label.is_empty()) {
            let label = &k.edge.label;
            let (w, h) = if inline { (width(self.measure, Style::Small, &flat(label)) + 8.0, 16.0) } else { (2.0 * BADGE_R, 2.0 * BADGE_R) };
            let next = numbers.len() + 1;
            let number = (!inline).then(|| *numbers.entry(label).or_insert(next));
            if let Some(Some(t)) = kept.get(i) {
                out.at[i] = Some(*t);
                continue;
            }
            let mut best: Option<(f64, usize, Rect)> = None; // cost, position along the line, place
            let last = l.paths[i].len().saturating_sub(2);
            let mut start = 0;
            for (n, s) in l.paths[i].windows(2).enumerate() {
                let (a, b) = (s[0], s[1]);
                let long = (a.x - b.x).abs() + (a.y - b.y).abs();
                if long < 20.0 {
                    continue;
                }
                // From the middle outwards, until nothing further can win.
                let steps = ((long - 20.0) / 5.0) as usize + 1;
                let off = |k: usize| 0.02 * (10.0 + 5.0 * k as f64 - long / 2.0).abs();
                let place = |s: f64| Rect { x: a.x + (b.x - a.x) * s / long - w / 2.0, y: a.y + (b.y - a.y) * s / long - h / 2.0, w, h };
                let price = |part: usize| {
                    let (from, count) = (10.0 + 5.0 * (part * PART) as f64, PART.min(steps - part * PART));
                    let (p, q) = (place(from), place(from + 5.0 * (count - 1) as f64));
                    let whole = Rect { x: p.x.min(q.x), y: p.y.min(q.y), w: w + (p.x - q.x).abs(), h: h + (p.y - q.y).abs() };
                    // What each place costs more than the one before it.
                    let mut more = [0i32; PART + 1];
                    let (level, on) = (a.y == b.y, if a.y == b.y { b.x > a.x } else { b.y > a.y });
                    let start = if level { p.x + w / 2.0 } else { p.y + h / 2.0 };
                    // Whatever is along the whole stretch already meets it across.
                    let mut add = |r: &Rect, by: f64, each: i32| {
                        let (lo, hi) = if level { (r.x - by - w / 2.0, r.right() + by + w / 2.0) } else { (r.y - by - h / 2.0, r.bottom() + by + h / 2.0) };
                        let (lo, hi) = if on { (lo - start, hi - start) } else { (start - hi, start - lo) };
                        let most = count as f64;
                        let (lo, hi) = (((lo / 5.0).floor() + 1.0).clamp(0.0, most) as usize, (hi / 5.0).ceil().clamp(0.0, most) as usize);
                        if lo < hi {
                            more[lo] += each;
                            more[hi] -= each;
                        }
                    };
                    let mut visit = |set: &Near, by: f64, each: i32| {
                        set.each(&whole, by, |j| {
                            add(set.rect(j), by, each);
                            true
                        })
                    };
                    visit(&cards, 1.0, 40);
                    visit(&done, 2.0, 30);
                    lines.each(&whole, |j, r| {
                        if j != i {
                            add(r, 0.0, 6);
                            // Right on top of it, the number would be anybody's.
                            let under = if level { r.h > 0.0 || r.y == a.y } else { r.w > 0.0 || r.x == a.x };
                            if under && self.links[j].edge.label != *label {
                                add(&Rect { x: r.x + w / 2.0, y: r.y + h / 2.0, w: r.w - w, h: r.h - h }, 0.001, 60);
                            }
                        }
                    });
                    let mut sum = 0;
                    std::array::from_fn::<i32, PART, _>(|k| {
                        sum += more[k];
                        sum
                    })
                };
                let mut parts = vec![None; steps.div_ceil(PART)];
                let mut up = (((long / 2.0 - 10.0) / 5.0).ceil() as usize).min(steps);
                let mut down = up;
                while down > 0 || up < steps {
                    let k = if down > 0 && (up == steps || off(down - 1) <= off(up)) {
                        down -= 1;
                        down
                    } else {
                        up += 1;
                        up - 1
                    };
                    if best.is_some_and(|b| off(k) > b.0) {
                        break;
                    }
                    let s = 10.0 + 5.0 * k as f64;
                    let part = parts[k / PART].get_or_insert_with(|| price(k / PART));
                    // The end of the line leaves its arrowhead showing.
                    let cost = off(k) + f64::from(part[k % PART]) + if n == last && long - s < 22.0 { 25.0 } else { 0.0 };
                    let q = place(s);
                    // In a tie the place nearest the start wins.
                    if best.is_none_or(|b| cost < b.0 || (cost == b.0 && start + k < b.1)) {
                        best = Some((cost, start + k, q));
                    }
                }
                start += steps;
            }
            // A line too short for its label still says what it is.
            if best.is_none()
                && let (Some(a), Some(b)) = (l.paths[i].first(), l.paths[i].last())
            {
                best = Some((f64::INFINITY, 0, Rect { x: (a.x + b.x - w) / 2.0, y: (a.y + b.y - h) / 2.0, w, h }));
            }
            let Some((cost, _, q)) = best else { continue };
            done.add(q);
            out.at[i] = Some((q, number));
            if cost >= 25.0 {
                out.tight.push(i);
            }
        }
        out
    }

    fn scene(self, l: Laid, tags: Tags) -> Scene {
        let mut ground = Vec::new();
        for (b, &(top, bottom)) in l.panels.iter().enumerate() {
            if self.first[b] == self.first[b + 1] {
                continue;
            }
            let name = self.m.ask.bands.get(b).map(String::as_str);
            let texts = name.map(|s| place(Style::Head, Ink::Ink, Anchor::Start, 12.0, top + 18.0, &s.into())).into_iter().collect();
            ground.push(Ground::Band { rect: Rect { x: 0.0, y: top, w: l.w, h: bottom - top }, layer: String::new(), texts });
            if self.headed == Some(b) {
                let y = top + 14.0 + if name.is_some() { BAND_TITLE - 2.0 } else { 0.0 };
                let names = self.column_names(l.card_w);
                let most = names.iter().map(Vec::len).max().unwrap_or(1);
                for (lines, x) in names.iter().zip(&l.col_x) {
                    for (i, s) in lines.iter().enumerate() {
                        let y = y + 14.0 * (most - lines.len() + i) as f64;
                        ground.push(Ground::Title { text: place(Style::Small, Ink::Muted, Anchor::Middle, x + l.card_w / 2.0, y, s), region: None });
                    }
                }
            }
        }
        let rect = |r: usize, c: usize| Rect { x: l.col_x[c], y: l.row_y[r], w: l.card_w, h: l.heights[r] };
        let mut boxes = self.cells.boxes(self.m, self.measure, rect);
        let mut warnings = Vec::new();
        for (&i, c) in self.leaves.iter().zip(&l.cards) {
            let (r, col) = self.cells.slot(i);
            boxes.push(c.draw(&self.m[i], rect(r, col), 0));
            warnings.extend(c.cut.map(|x| x.warning(&self.m[i])));
        }
        let lines = self
            .links
            .into_iter()
            .zip(l.paths)
            .zip(tags.at)
            .map(|((k, points), tag)| Placed { label: tag.map(|t| t.0), number: tag.and_then(|t| t.1), ..Placed::new(k.edge, points) })
            .collect();
        scene(self.m, self.measure, Plan { width: l.w, height: l.h, ground, boxes, lines, warnings, plain: false })
    }
}

type Tag = Option<(Rect, Option<usize>)>;

struct Tags {
    /// Place and number, by line.
    at: Vec<Tag>,
    /// Lines whose label found no good place.
    tight: Vec<usize>,
}
