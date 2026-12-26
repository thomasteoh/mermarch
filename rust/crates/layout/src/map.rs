//! Domains as landmasses of hexagons. A layer keeps the same latitude
//! everywhere, so north to south always reads from need to platform.

use crate::card::*;
use crate::cells::{merge, unlabelled};
use crate::finish::{Placed, Plan, leaves, scene};
use crate::layers::{Lots, WORDS, band_words};
use crate::pictures::within;
use crate::scene::*;
use crate::text::fit;
use crate::{Measure, Style};
use mermarch_core::{Id, Model, Span};
use std::collections::{BTreeMap, BTreeSet};

const R: f64 = 58.0;
const HALF: f64 = 50.229_473_419_497_44; // half a hexagon's width, R * √3 / 2
const DROP: f64 = 14.0; // from the middle of a cell to its dot
const ICON: f64 = 16.0;
const CLEAR: f64 = 14.0; // how close a line may pass to a dot

/// The corners of a cell from its middle, starting at the top. Fixed numbers,
/// because sines differ between machines in the last digit.
const CORNERS: [(f64, f64); 6] = [(0.0, -R), (HALF, -R / 2.0), (HALF, R / 2.0), (0.0, R), (-HALF, R / 2.0), (-HALF, -R / 2.0)];
/// The cell across each edge, in rows and half widths.
const ACROSS: [(isize, isize); 6] = [(-1, 1), (0, 2), (1, 1), (1, -1), (0, -2), (-1, -1)];

/// Cells by row and by half widths from the left.
struct Land {
    left: f64,
    top: f64,
    wide: usize,
    rows: usize,
    /// The place and its territory.
    cells: Vec<Option<(Id, usize)>>,
}

impl Land {
    fn get(&self, row: isize, half: isize) -> Option<(Id, usize)> {
        let inside = row >= 0 && half >= 0 && (row as usize) < self.rows && (half as usize) < self.wide;
        inside.then(|| self.cells[row as usize * self.wide + half as usize]).flatten()
    }
    fn centre(&self, row: usize, half: usize) -> Point {
        Point { x: self.left + HALF * (half + 1) as f64, y: self.top + R + 1.5 * R * row as f64 }
    }
    fn row(&self, y: f64) -> f64 {
        (y - self.top - R) / (1.5 * R)
    }
    /// The place whose dot a line would touch here, and how far the line can go
    /// before it could touch another. Dots sit in level rows, far enough apart
    /// that only one has to be looked at.
    fn touches(&self, p: Point) -> (Option<Id>, f64) {
        let y = self.row(p.y - DROP);
        let row = y.round();
        let away = (y - row).abs() * 1.5 * R;
        if away > CLEAR {
            return (None, away - CLEAR);
        }
        let odd = row as isize & 1;
        let k = ((p.x - self.left) / HALF - 1.0 - odd as f64) / 2.0;
        let gap = ((k - k.round()).abs() * 2.0 * HALF).hypot(away) - CLEAR;
        let hit = (gap < 0.0).then(|| self.get(row as isize, k.round() as isize * 2 + odd)).flatten();
        (hit.map(|c| c.0), gap)
    }
    /// The territory at a point.
    fn domain(&self, p: Point) -> Option<usize> {
        let r = self.row(p.y).floor() as isize;
        // The nearest middle owns the point, whether or not a place is there.
        let (row, half) = [r, r + 1]
            .into_iter()
            .map(|row| {
                let odd = row.rem_euclid(2);
                let k = ((p.x - self.left) / HALF - 1.0 - odd as f64) / 2.0;
                (row, k.round() as isize * 2 + odd)
            })
            .min_by(|a, b| {
                let far = |c: &(isize, isize)| {
                    let (dx, dy) = (self.left + HALF * (c.1 + 1) as f64 - p.x, self.top + R + 1.5 * R * c.0 as f64 - p.y);
                    dx * dx + dy * dy
                };
                far(a).total_cmp(&far(b))
            })?;
        self.get(row, half).map(|c| c.1)
    }
}

#[derive(Clone, Copy)]
struct Curve(Point, Point, Point);

impl Curve {
    fn bowed(a: Point, b: Point, bow: f64) -> Self {
        Curve(a, Point { x: (a.x + b.x) / 2.0 - (b.y - a.y) * bow, y: (a.y + b.y) / 2.0 + (b.x - a.x) * bow }, b)
    }
    /// The curve's own arithmetic: `at(t, t)` is the point at `t`, and
    /// `at(t, u)` the handle for the part between two points.
    fn at(&self, t: f64, u: f64) -> Point {
        let mix = |a: f64, h: f64, b: f64| (1.0 - t) * (1.0 - u) * a + ((1.0 - t) * u + (1.0 - u) * t) * h + t * u * b;
        Point { x: mix(self.0.x, self.1.x, self.2.x), y: mix(self.0.y, self.1.y, self.2.y) }
    }
    fn part(&self, t: f64, u: f64) -> Vec<Point> {
        vec![self.at(t, t), self.at(t, u), self.at(u, u)]
    }
    /// Never shorter than the curve, so steps taken from it never skip a place.
    fn long(&self) -> f64 {
        (self.1.x - self.0.x).hypot(self.1.y - self.0.y) + (self.2.x - self.1.x).hypot(self.2.y - self.1.y)
    }
}

const BOWS: [f64; 7] = [0.0, 0.16, -0.16, 0.28, -0.28, 0.4, -0.4];

pub fn arrange(m: &Model, measure: Measure) -> Scene {
    let leaves = leaves(m);
    let lots = Lots::new(m, &leaves);
    let wide: Vec<usize> = (0..lots.domains.len())
        .map(|d| {
            let counts = || lots.cells.iter().map(|l| l[d].len());
            let square = (counts().sum::<usize>() as f64).sqrt().ceil() as usize;
            counts().max().unwrap_or(1).max(1).min(square.max(2))
        })
        .collect();
    let left = WORDS.iter().fold(0.0f64, |w, l| w.max(measure.width(Style::Head, l.1)).max(measure.width(Style::Small, l.2))) + 2.0 * PAD + 12.0;

    let mut spots = Vec::new(); // place, territory, row, half widths
    let mut bands = Vec::new(); // layer, first row, rows
    let mut rows = 0;
    for (layer, line) in lots.cells.iter().enumerate() {
        let tall = line.iter().zip(&wide).map(|(l, &w)| l.len().div_ceil(w)).max().unwrap_or(0);
        if tall == 0 {
            continue;
        }
        let mut col = 0;
        for (d, (list, &w)) in line.iter().zip(&wide).enumerate() {
            for (k, &i) in list.iter().enumerate() {
                let in_row = w.min(list.len() - k / w * w);
                let row = rows + k / w;
                spots.push((i, d, row, 2 * (col + (w - in_row) / 2 + k % w) + row % 2));
            }
            col += w + 1;
        }
        bands.push((layer, rows, tall));
        rows += tall;
    }
    // Names wrap to their own territory, so neighbours never run together.
    let mut spans = vec![(usize::MAX, 0); lots.domains.len()];
    for &(_, d, _, h) in &spots {
        spans[d] = (spans[d].0.min(h), spans[d].1.max(h + 2));
    }
    let names: Vec<_> = lots.domains.iter().zip(&spans).map(|(s, &(a, b))| heading(measure, Style::Head, s, (b - a) as f64 * HALF, 3)).collect();
    let extra = TITLE_H * (names.iter().map(Vec::len).max().unwrap_or(1).max(1) - 1) as f64;
    let top = 44.0 + extra;

    let across = spots.iter().map(|s| s.3 + 2).max().unwrap_or(0);
    let mut land = Land { left, top, wide: across, rows, cells: vec![None; across * rows] };
    let mut place_of = BTreeMap::new();
    for &(i, d, row, half) in &spots {
        land.cells[row * across + half] = Some((i, d));
        place_of.insert(i, (land.centre(row, half), d));
    }
    let width = left + HALF * across as f64 + 16.0;
    let height = top + R * (1.5 * (rows.max(1) - 1) as f64 + 2.0) + 16.0;

    let mut ground = Vec::new();
    for &(layer, from, tall) in &bands {
        let y = top + R + 1.5 * R * from as f64;
        let rect = Rect { x: 0.0, y: y - 0.75 * R, w: width, h: 1.5 * R * tall as f64 };
        ground.push(Ground::Band { rect, layer: WORDS[layer].0.into(), texts: band_words(layer, y - 14.0) });
    }
    let mut regions: Vec<(Vec<Point>, Vec<[Point; 2]>)> = vec![Default::default(); lots.domains.len()];
    for &(_, d, row, half) in &spots {
        let c = land.centre(row, half);
        regions[d].0.push(c);
        for (k, (r, h)) in ACROSS.into_iter().enumerate() {
            if land.get(row as isize + r, half as isize + h).is_none_or(|n| n.1 != d) {
                regions[d].1.push([CORNERS[k], CORNERS[(k + 1) % 6]].map(|q| Point { x: c.x + q.0, y: c.y + q.1 }));
            }
        }
    }
    for (index, (cells, coast)) in regions.into_iter().enumerate() {
        ground.push(Ground::Region { index, name: lots.domains[index].into(), radius: R, cells, coast });
        let x = left + HALF * (spans[index].0 + spans[index].1) as f64 / 2.0;
        for (i, s) in names[index].iter().enumerate() {
            let y = 26.0 + extra - TITLE_H * (names[index].len() - 1 - i) as f64;
            ground.push(Ground::Title { text: place(Style::Head, Ink::Ink, Anchor::Middle, x, y, s), region: Some(index) });
        }
    }

    let mut warnings = Vec::new();
    let boxes = spots
        .iter()
        .map(|&(i, d, row, half)| {
            let (e, c) = (&m[i], land.centre(row, half));
            let mut b = blank(e, Rect { x: c.x - HALF, y: c.y - R, w: 2.0 * HALF, h: 2.0 * R }, 0);
            (b.hex, b.region) = (Some(R), Some(d));
            let (lines, cut) = fit(measure, Style::Small, &e.label, 2.0 * HALF - 16.0, 2);
            if cut {
                warnings.push(Warning { at: e.at.clone(), text: format!("the name of `{}` doesn't fit its place on the map, so the end is left off", e.path) });
                if b.tip.is_empty() {
                    b.tip = e.label.to_string();
                }
            }
            for (k, s) in lines.iter().enumerate() {
                b.texts.push(place(Style::Small, Ink::Ink, Anchor::Middle, c.x, c.y - 14.0 * (lines.len() - 1 - k) as f64, s));
            }
            // Above the name, where there's room for one that isn't too wide.
            let (wide, high) = measure.picture(&vendor(e)).map_or((ICON, ICON), |k| within(k, 28.0, ICON));
            let y = c.y - 14.0 * lines.len().max(1) as f64 - 2.0 - high;
            b.icon = icon(e, c.x - wide / 2.0, y, high, wide);
            b
        })
        .collect();

    let size = lots.domains.iter().enumerate().map(|(d, _)| lots.cells.iter().map(|l| l[d].len()).sum()).collect::<Vec<usize>>();
    let frame = Rect { x: 6.0, y: top - 8.0, w: width - 12.0, h: height - top + 2.0 };
    let mut taken: BTreeSet<(Id, Id, i64)> = BTreeSet::new();
    let mut lines = Vec::new();
    for (_, e) in merge(m) {
        let (from, to) = (ends(m, &place_of, &size, e.from), ends(m, &place_of, &size, e.to));
        let a = nearest(&place_of, &from.0, middle(&place_of, &to.0));
        let b = nearest(&place_of, &to.0, place_of[&a].0);
        if a == b {
            continue;
        }
        let dot = |i: Id| Point { y: place_of[&i].0.y + DROP, ..place_of[&i].0 };
        let (p, q) = (dot(a), dot(b));
        // Bow the line until it clears every place it doesn't visit, and every
        // line already drawn between the same two.
        let mut best = (usize::MAX, 0.0);
        let more = [0.08, -0.08, 0.22, -0.22, 0.34, -0.34];
        let mut twins = false;
        for (n, bow) in BOWS.into_iter().chain(more).enumerate() {
            // The rest are only for lines with another between the same two.
            if n >= BOWS.len() && !twins {
                break;
            }
            let key = |bow: f64| {
                let bend = (bow * 100.0).round() as i64;
                if a < b { (a, b, bend) } else { (b, a, -bend) }
            };
            let used = taken.contains(&key(bow));
            twins |= used;
            let hits = if used { 3 } else { 0 } + bumps(&land, &frame, Curve::bowed(p, q, bow), a, b, best.0);
            if hits < best.0 {
                best = (hits, bow);
            }
            if hits == 0 {
                break;
            }
        }
        let bend = (best.1 * 100.0f64).round() as i64;
        taken.insert(if a < b { (a, b, bend) } else { (b, a, -bend) });
        let curve = Curve::bowed(p, q, best.1);
        let (t, u) = trim(&land, curve, from.1, to.1);
        lines.push(Placed { curved: true, ..Placed::new(unlabelled(e), curve.part(t, u)) });
    }
    if lots.domains == ["Shared"] {
        warnings.push(Warning { at: Span::default(), text: "the map has one region, set `domain` on elements to split it".into() });
    }
    scene(m, measure, Plan { width, height, ground, boxes, lines, warnings, plain: true })
}

type Places = BTreeMap<Id, (Point, usize)>;

/// The places inside an element, and the territory it fills when it's a
/// container that has one to itself.
fn ends(m: &Model, at: &Places, size: &[usize], i: Id) -> (Vec<Id>, Option<usize>) {
    let list = m.leaves(i);
    let all = (!m[i].is_leaf()).then(|| at[&list[0]].1).filter(|&d| list.len() == size[d] && list.iter().all(|l| at[l].1 == d));
    (list, all)
}

fn middle(at: &Places, list: &[Id]) -> Point {
    let n = list.len().max(1) as f64;
    let sum = list.iter().fold(Point::default(), |s, i| Point { x: s.x + at[i].0.x, y: s.y + at[i].0.y });
    Point { x: sum.x / n, y: sum.y / n }
}

fn nearest(at: &Places, list: &[Id], to: Point) -> Id {
    let far = |i: &Id| (at[i].0.x - to.x).powi(2) + (at[i].0.y - to.y).powi(2);
    list.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(list[0])
}

/// Counts the places a curve passes over, giving up at `most`. Steps are taken
/// by length, so a long line can't pass over a place unnoticed.
fn bumps(land: &Land, frame: &Rect, c: Curve, a: Id, b: Id, most: usize) -> usize {
    // The fastest the curve moves, so a step is never longer than it looks.
    let speed = 2.0 * (c.1.x - c.0.x).hypot(c.1.y - c.0.y).max((c.2.x - c.1.x).hypot(c.2.y - c.1.y)).max(1.0);
    let mut hits = 0;
    let mut last = None;
    let mut t = 0.0;
    while t < 1.0 {
        let p = c.at(t, t);
        if p.x < frame.x || p.x > frame.right() || p.y < frame.y || p.y > frame.bottom() {
            return 1000; // off the page is worse than over a place
        }
        let (now, free) = land.touches(p);
        let now = now.filter(|&i| i != a && i != b);
        if now.is_some() && now != last {
            hits += 1;
            if hits >= most {
                return hits;
            }
        }
        last = now;
        // Short enough that a line can only miss the very edge of a dot's room.
        t += free.max(9.0) / speed;
    }
    hits
}

/// Where the drawn part starts and stops: beside the dots, or at the coast of a
/// territory that's one container.
fn trim(land: &Land, c: Curve, from: Option<usize>, to: Option<usize>) -> (f64, f64) {
    let gap = (8.0 / (c.2.x - c.0.x).hypot(c.2.y - c.0.y).max(1.0)).min(0.4);
    let steps = (c.long() / 4.0).ceil().clamp(2.0, 100_000.0) as usize;
    let inside = |k: usize, d: usize| land.domain(c.at(k as f64 / steps as f64, k as f64 / steps as f64)) == Some(d);
    // Halves the step that crosses the coast until it's exact.
    let refine = |k: usize, d: usize| {
        let (mut lo, mut hi) = (k as f64 / steps as f64, (k + 1) as f64 / steps as f64);
        let start = inside(k, d);
        for _ in 0..12 {
            let mid = (lo + hi) / 2.0;
            if (land.domain(c.at(mid, mid)) == Some(d)) == start { lo = mid } else { hi = mid }
        }
        hi
    };
    let t = from.and_then(|d| (0..steps).rev().find(|&k| inside(k, d)).map(|k| refine(k, d))).unwrap_or(gap);
    let u = to.and_then(|d| (0..steps).find(|&k| !inside(k, d) && inside(k + 1, d)).map(|k| refine(k, d))).unwrap_or(1.0 - gap);
    // Too short to see, so it runs between the dots.
    if (u - t) * c.long() < 24.0 { (gap, 1.0 - gap) } else { (t, u) }
}
