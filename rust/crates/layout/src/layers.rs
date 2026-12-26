//! Layers as bands and domains as columns. Lines run in the gaps between rows
//! and columns, so they never pass behind a card.

use crate::card::*;
use crate::cells::{Block, Cells, Link, Mouth, unlabelled};
use crate::finish::{Placed, Plan, leaves, scene, simplify};
use crate::scene::*;
use crate::{Measure, Style};
use mermarch_core::kinds::*;
use mermarch_core::{Element, Id, Model};
use std::collections::{BTreeMap, BTreeSet};

/// Between lines that run side by side.
const STEP: f64 = 6.0;

/// Each layer's name, title and the question it answers, from the top down.
pub const WORDS: [(&str, &str, &str); 6] = [
    ("intent", "Intent", "Why it exists"),
    ("business", "Business", "Who needs it"),
    ("application", "Application", "What does the work"),
    ("data", "Data", "What is known"),
    ("platform", "Platform", "What it runs on"),
    ("governance", "Governance", "What rules apply"),
];

/// Cards by layer and domain, which the layers and map views share.
pub struct Lots<'a> {
    pub domains: Vec<&'a str>,
    /// By layer, then domain.
    pub cells: Vec<Vec<Vec<Id>>>,
}

impl<'a> Lots<'a> {
    pub fn new(m: &'a Model, leaves: &[Id]) -> Self {
        let domain = |e: &'a Element| if e.domain.is_empty() { "Shared" } else { e.domain.as_str() };
        let mut index = BTreeMap::new();
        let mut domains = Vec::new();
        for &i in leaves {
            index.entry(domain(&m[i])).or_insert_with(|| {
                domains.push(domain(&m[i]));
                domains.len() - 1
            });
        }
        let mut cells = vec![vec![Vec::new(); domains.len()]; WORDS.len()];
        for &i in leaves {
            let layer = WORDS.iter().position(|w| w.0 == m[i].layer).unwrap_or(1);
            cells[layer][index[domain(&m[i])]].push(i);
        }
        Self { domains, cells }
    }
}

/// Every line of one style leaving one card. Each net gets its own track in a
/// gap, so different nets never lie on top of each other.
type Net = (Mouth, Line, End);

/// A look a line has where it meets a card. Different looks touch it at
/// different points.
type Touch = (Mouth, bool, Line, End);

/// The top or bottom of a place, by row and column.
type Face = (usize, usize, bool);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Gap {
    /// Above this row.
    Row(usize),
    /// Before this column.
    Col(usize),
}

enum Way {
    /// Straight across between neighbours in a row.
    Flat {
        row: usize,
        col: usize,
        nth: usize,
    },
    Around {
        exit: usize,
        enter: usize,
        side: Option<usize>,
        from: Face,
        to: Face,
    },
}

fn way(a: Block, b: Block, flats: &mut BTreeMap<(usize, usize), usize>) -> Way {
    let (ca, cb) = (a.mid().1, b.mid().1);
    let level = a.r0 <= b.r1 && b.r0 <= a.r1;
    if level && (a.c1 + 1 == b.c0 || b.c1 + 1 == a.c0) {
        let (row, col) = (a.r0.max(b.r0), a.c1.min(b.c1));
        let n = flats.entry((row, col)).or_default();
        *n += 1;
        return Way::Flat { row, col, nth: *n - 1 };
    }
    let up = !level && a.r0 > b.r1;
    let top = !level && a.r1 < b.r0;
    let exit = if up { a.r0 } else { a.r1 + 1 };
    let enter = if top { b.r0 } else { b.r1 + 1 };
    Way::Around {
        exit,
        enter,
        side: (exit != enter).then_some(if ca > cb { cb + 1 } else { cb }),
        from: (if up { a.r0 } else { a.r1 }, ca, up),
        to: (if top { b.r0 } else { b.r1 }, cb, top),
    }
}

/// Where lines touch the tops and bottoms of cards.
struct Ports {
    width: f64,
    touches: BTreeMap<Face, Vec<Touch>>,
    nudge: BTreeMap<(Face, usize), f64>,
}

impl Ports {
    fn index(&self, f: Face, t: &Touch) -> usize {
        self.touches[&f].iter().position(|x| x == t).unwrap_or(0)
    }
    fn at(&self, f: Face, k: usize) -> f64 {
        self.width * (k + 1) as f64 / (self.touches[&f].len() + 1) as f64 + self.nudge.get(&(f, k)).copied().unwrap_or(0.0)
    }
    /// Moves a port to the nearest place in its gap that no other line uses,
    /// on either side.
    fn shift(&mut self, f: Face, k: usize) {
        let (row, col, top) = f;
        let mut used: Vec<f64> = Vec::new();
        let across = if top { row.checked_sub(1).map(|r| (r, col, false)) } else { Some((row + 1, col, true)) };
        for g in [Some(f), across].into_iter().flatten() {
            let n = self.touches.get(&g).map_or(0, Vec::len);
            used.extend((0..n).filter(|&i| (g, i) != (f, k)).map(|i| self.at(g, i)));
        }
        let here = self.at(f, k);
        let free = |x: f64, room: f64| x > 5.0 && x < self.width - 5.0 && used.iter().all(|u| (u - x).abs() >= room);
        let tries = || (1..self.width as usize).flat_map(|i| [i as f64, -(i as f64)]);
        let by = [6.0, 4.0, 2.0].into_iter().find_map(|room| tries().find(|d| d.abs() >= 6.0_f64.min(room + 2.0) && free(here + d, room)));
        *self.nudge.entry((f, k)).or_default() += by.unwrap_or(STEP);
    }
}

/// Orders the tracks in one gap. Where one line comes down to its track and
/// another goes down from its own at the same place, the first has to turn off
/// before the second joins. `above` and `below` hold those places.
fn order(count: usize, above: &[Vec<(usize, f64, Face, usize)>], below: &[Vec<(usize, f64, Face, usize)>], ports: &mut Ports) -> Vec<usize> {
    let mut by_col: BTreeMap<usize, Vec<(f64, usize)>> = BTreeMap::new();
    for (o, list) in above.iter().enumerate() {
        for &(col, x, ..) in list {
            by_col.entry(col).or_default().push((x, o));
        }
    }
    // Who has to come before each track, by the port that says so.
    let mut waits = vec![0usize; count];
    let mut holds: Vec<Vec<usize>> = vec![vec![]; count];
    let mut why: BTreeMap<(usize, usize), Vec<(Face, usize)>> = BTreeMap::new();
    for (t, list) in below.iter().enumerate() {
        for &(col, x, f, k) in list {
            for &(_, o) in by_col.get(&col).into_iter().flatten().filter(|p| p.1 != t && (p.0 - x).abs() < 2.0) {
                let ports = why.entry((t, o)).or_default();
                if ports.is_empty() {
                    waits[t] += 1;
                    holds[o].push(t);
                }
                if !ports.contains(&(f, k)) {
                    ports.push((f, k));
                }
            }
        }
    }
    let mut free: BTreeSet<usize> = (0..count).filter(|&t| waits[t] == 0).collect();
    let mut left: BTreeSet<usize> = (0..count).collect();
    let mut out = Vec::with_capacity(count);
    while let Some(&first) = left.first() {
        let pick = free.pop_first().unwrap_or_else(|| {
            // Every order puts one line on another, so this one moves over.
            let stuck: BTreeSet<(Face, usize)> = why.range((first, 0)..(first + 1, 0)).filter(|(k, _)| left.contains(&k.1)).flat_map(|(_, v)| v.iter().copied()).collect();
            stuck.into_iter().for_each(|(f, k)| ports.shift(f, k));
            first
        });
        left.remove(&pick);
        out.push(pick);
        for &t in &holds[pick] {
            waits[t] -= 1;
            if waits[t] == 0 && left.contains(&t) {
                free.insert(t);
            }
        }
    }
    out
}

pub fn arrange(m: &Model, measure: Measure, small: bool) -> Scene {
    let leaves = leaves(m);
    let lots = Lots::new(m, &leaves);
    let mut card_w = MIN_CARD;
    for &i in &leaves {
        let words = words_width(measure, &m[i], 110.0).min(132.0);
        card_w = card_w.max(snap(words + Frame::new(measure, &m[i], small).beside())).max(snap(list_width(m, measure, &m[i], small)));
    }
    // Two cards side by side per domain, fewer when there are many domains.
    let per = if lots.domains.len() > 4 { 1 } else { 2 };
    let mut first = Vec::new();
    let mut wide = Vec::new();
    let mut cols = 0;
    for d in 0..lots.domains.len() {
        let w = lots.cells.iter().map(|l| l[d].len().min(per)).max().unwrap_or(1).max(1);
        first.push(cols);
        wide.push(w);
        cols += w;
    }
    let mut slots = Vec::new();
    let mut bands = Vec::new(); // layer, first row, row after the last
    let mut rows = 0;
    for (layer, line) in lots.cells.iter().enumerate() {
        let mut tall = 0;
        for (d, list) in line.iter().enumerate() {
            slots.extend(list.iter().enumerate().map(|(i, &n)| (n, rows + i / wide[d], first[d] + i % wide[d])));
            tall = tall.max(list.len().div_ceil(wide[d]));
        }
        if tall > 0 {
            bands.push((layer, rows, rows + tall));
            rows += tall;
        }
    }
    let mut cells = Cells::new(m, rows, cols, &slots);
    let links = cells.links(m);
    let edge = cells.margins();

    let mut tracks: BTreeMap<(Gap, Net), usize> = BTreeMap::new();
    let mut used: BTreeMap<Gap, Vec<Net>> = BTreeMap::new();
    let mut flats = BTreeMap::new();
    let mut ports = Ports { width: card_w, touches: BTreeMap::new(), nudge: BTreeMap::new() };
    let net = |l: &Link| (l.from, l.edge.line, l.edge.tail);
    let ends = |l: &Link| ((l.from, true, l.edge.line, l.edge.tail), (l.to, false, l.edge.line, l.edge.head));
    let ways: Vec<Way> = links
        .iter()
        .map(|l| {
            let w = way(cells.block(l.from.at), cells.block(l.to.at), &mut flats);
            if let Way::Around { exit, enter, side, from, to } = &w {
                let mut lane = |gap: Gap| {
                    tracks.entry((gap, net(l))).or_insert_with(|| {
                        let list = used.entry(gap).or_default();
                        list.push(net(l));
                        list.len() - 1
                    });
                };
                lane(Gap::Row(*exit));
                if let Some(s) = side {
                    lane(Gap::Col(*s));
                    lane(Gap::Row(*enter));
                }
                let (u, v) = ends(l);
                for (f, t) in [(*from, u), (*to, v)] {
                    let list = ports.touches.entry(f).or_default();
                    if !list.contains(&t) {
                        list.push(t);
                    }
                }
            }
            w
        })
        .collect();

    // What reaches each gap from the row above it and the row below it.
    let blank = |r: usize| vec![vec![]; used.get(&Gap::Row(r)).map_or(0, Vec::len)];
    let mut above: Vec<Vec<Vec<_>>> = (0..=rows).map(blank).collect();
    let mut below: Vec<Vec<Vec<_>>> = (0..=rows).map(blank).collect();
    for (l, w) in links.iter().zip(&ways) {
        let Way::Around { exit, enter, from, to, .. } = w else { continue };
        let (u, v) = ends(l);
        for (gap, f, t) in [(*exit, *from, u), (*enter, *to, v)] {
            let k = ports.index(f, &t);
            let list = &mut if f.2 { &mut below } else { &mut above }[gap][tracks[&(Gap::Row(gap), net(l))]];
            let stub = (f.1, ports.at(f, k), f, k);
            if !list.contains(&stub) {
                list.push(stub);
            }
        }
    }
    for gap in 0..=rows {
        let Some(nets) = used.get(&Gap::Row(gap)) else { continue };
        for (i, t) in order(nets.len(), &above[gap], &below[gap], &mut ports).into_iter().enumerate() {
            tracks.insert((Gap::Row(gap), nets[t]), i);
        }
    }
    let count = |g: Gap| used.get(&g).map_or(0, Vec::len);

    let left = bands.iter().fold(0.0f64, |w, b| w.max(measure.width(Style::Head, WORDS[b.0].1)).max(measure.width(Style::Small, WORDS[b.0].2)));
    let left = snap(left + 2.0 * PAD);
    let crossed: BTreeSet<usize> = flats.keys().map(|k| k.1 + 1).collect();
    let mut col_x = Vec::new();
    let mut x = left;
    for c in 0..=cols {
        if c > 0 {
            x += edge.after[c - 1];
        }
        let n = count(Gap::Col(c));
        x += 24.0 + STEP * n.saturating_sub(2) as f64 + edge.before[c];
        if crossed.contains(&c) && n > 0 {
            x += 24.0; // keeps the crossing clear of the arrowhead
        }
        col_x.push(x);
        x += card_w;
    }
    let right = col_x[cols];

    // Long domain names wrap over their own columns.
    let names: Vec<_> = lots
        .domains
        .iter()
        .enumerate()
        .map(|(d, s)| {
            let w = col_x[first[d] + wide[d] - 1] + card_w - col_x[first[d]];
            heading(measure, Style::Head, s, w, 2)
        })
        .collect();
    let extra = TITLE_H * (names.iter().map(Vec::len).max().unwrap_or(1).max(1) - 1) as f64;
    let sheet: BTreeMap<Id, Card> = leaves.iter().copied().zip(cards(m, measure, &leaves, card_w, small)).collect();
    let mut heights = vec![0.0f64; rows];
    for (&i, c) in &sheet {
        let r = cells.slot(i).0;
        heights[r] = heights[r].max(c.h);
    }
    let top = 34.0 + extra;
    let mut y = top;
    let (mut row_y, mut gap_y) = (Vec::new(), Vec::new());
    let starts: BTreeSet<usize> = bands.iter().map(|b| b.1).collect();
    for r in 0..=rows {
        if r > 0 {
            y += edge.under[r - 1];
        }
        let mut track = y + 14.0;
        if starts.contains(&r) || r == rows {
            track += 6.0;
            y += 6.0;
        }
        gap_y.push(track);
        y += 28.0 + STEP * count(Gap::Row(r)).saturating_sub(1) as f64 + edge.over[r];
        row_y.push(y);
        if r < rows {
            y += heights[r];
        }
    }

    let mut ground = Vec::new();
    for (i, &(layer, from, to)) in bands.iter().enumerate() {
        let end = |r: usize| row_y[r] + heights[r] + edge.under[r];
        let y0 = if i == 0 { top } else { end(from - 1) + 4.0 };
        let y1 = if i + 1 < bands.len() { end(to - 1) + 2.0 } else { row_y[rows] };
        ground.push(Ground::Band { rect: Rect { x: 0.0, y: y0, w: right, h: y1 - y0 }, layer: WORDS[layer].0.into(), texts: band_words(layer, row_y[from]) });
    }
    for (d, lines) in names.iter().enumerate() {
        for (i, s) in lines.iter().enumerate() {
            let y = 22.0 + extra - TITLE_H * (lines.len() - 1 - i) as f64;
            ground.push(Ground::Title { text: place(Style::Head, Ink::Muted, Anchor::Start, col_x[first[d]], y, s), region: None });
        }
    }

    let rect = |r: usize, c: usize| Rect { x: col_x[c], y: row_y[r], w: card_w, h: heights[r] };
    let mut boxes = cells.boxes(m, measure, rect);
    boxes.extend(leaves.iter().map(|i| {
        let (r, c) = cells.slot(*i);
        sheet[i].draw(&m[*i], rect(r, c), 0)
    }));
    let p = |x, y| Point { x, y };
    let paths: Vec<Vec<Point>> = links
        .iter()
        .zip(&ways)
        .map(|(l, w)| {
            let (a, b) = (cells.frame(l.from.at, rect), cells.frame(l.to.at, rect));
            match *w {
                Way::Flat { row, col, nth } => {
                    let n = flats[&(row, col)] as f64;
                    let r = rect(row, col);
                    let y = r.y + r.h / 2.0 + ((r.h - 12.0) / n).min(12.0) * (nth as f64 - (n - 1.0) / 2.0);
                    if a.x < b.x { vec![p(a.right(), y), p(b.x, y)] } else { vec![p(a.x, y), p(b.right(), y)] }
                }
                Way::Around { exit, enter, side, from, to } => {
                    let (u, v) = ends(l);
                    let (ax, bx) = (col_x[from.1] + ports.at(from, ports.index(from, &u)), col_x[to.1] + ports.at(to, ports.index(to, &v)));
                    let track = |g: usize| gap_y[g] + STEP * tracks[&(Gap::Row(g), net(l))] as f64;
                    let mut pts = vec![p(ax, if from.2 { a.y } else { a.bottom() }), p(ax, track(exit))];
                    if let Some(s) = side {
                        let gx = col_x[s] - edge.before[s] - if crossed.contains(&s) { 24.0 } else { 12.0 } - STEP * tracks[&(Gap::Col(s), net(l))] as f64;
                        pts.extend([p(gx, track(exit)), p(gx, track(enter))]);
                    }
                    pts.extend([p(bx, track(enter)), p(bx, if to.2 { b.y } else { b.bottom() })]);
                    simplify(&pts)
                }
            }
        })
        .collect();
    let lines = links.into_iter().zip(paths).map(|(l, points)| Placed::new(unlabelled(l.edge), points)).collect();
    let warnings = leaves.iter().filter_map(|i| Some(sheet[i].cut?.warning(&m[*i]))).collect();
    scene(m, measure, Plan { width: right, height: row_y[rows] + 4.0, ground, boxes, lines, warnings, plain: false })
}

/// A layer's title and the question it answers.
pub fn band_words(layer: usize, y: f64) -> Vec<Text> {
    let (_, title, asks) = WORDS[layer];
    vec![place(Style::Head, Ink::Ink, Anchor::Start, PAD, y + 13.0, &title.into()), place(Style::Small, Ink::Muted, Anchor::Start, PAD, y + 30.0, &asks.into())]
}
