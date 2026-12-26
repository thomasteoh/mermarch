//! Lays out a source without help from the parts of the language it tests.
#![allow(dead_code)]

use mermarch_core::kinds::{Line, View};
use mermarch_core::{Id, Model, ROOT, compile, view};
use mermarch_layout::{Point, Rect, Scene, arrange};
use mermarch_render::Faces;

pub fn load(p: &str) -> Option<String> {
    std::fs::read_to_string(format!("{}/../../../examples/{p}", env!("CARGO_MANIFEST_DIR"))).ok()
}

fn quoted(s: &str) -> Vec<String> {
    s.split('"').skip(1).step_by(2).map(String::from).collect()
}

/// Reads a source and settles `view`, `columns`, `bands` and `at` here, by
/// passing `at` through the compiler as tags.
pub fn model(src: &str) -> Model {
    let (mut kind, mut columns, mut bands) = (None, vec![], vec![]);
    let mut rest = String::new();
    for l in src.lines() {
        match l.split_once(' ') {
            Some(("view", w)) => kind = View::read(w.trim()),
            Some(("columns", w)) => columns = quoted(w),
            Some(("bands", w)) => bands = quoted(w),
            _ => rest += &(l.replace("{ at \"", "{ tag \"").replace("  at \"", "  tag \"") + "\n"),
        }
    }
    let c = compile("t.mermarch", &rest, &load);
    assert!(!c.failed(), "{:?}\n{rest}", c.problems);
    let mut m = view::view(&c.model, c.model.ask.depth);
    (m.ask.view, m.ask.columns, m.ask.bands) = (kind, columns, bands);
    seat(&mut m);
    m
}

/// Works out each element's column and band the way the compiler does.
pub fn seat(m: &mut Model) {
    let mut lost = false;
    for i in m.walk(ROOT) {
        let up = m[i].parent.filter(|&p| p != ROOT);
        let (mut c, mut b) = up.map_or((None, None), |p| (m[p].column, m[p].band));
        for t in m[i].tags.clone() {
            c = m.ask.columns.iter().position(|x| *x == t).or(c);
            b = m.ask.bands.iter().position(|x| *x == t).or(b);
        }
        lost |= m[i].is_leaf() && b.is_none();
        (m[i].column, m[i].band) = (c, b);
    }
    if lost && !m.ask.bands.is_empty() {
        m.ask.bands.push("Other".into());
        let last = m.ask.bands.len() - 1;
        for i in m.walk(ROOT) {
            m[i].band.get_or_insert(last);
        }
    }
}

pub fn draw(m: &Model, compact: bool) -> Scene {
    arrange(m, &Faces::default(), compact).unwrap()
}

pub fn lay(src: &str) -> Scene {
    draw(&model(src), false)
}

/// A small fixed generator, so a failure can be repeated.
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed * 7919 + 17)
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

fn segments(p: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    p.windows(2).map(|w| (w[0], w[1]))
}

/// Two lines may share a stretch only when they're one style and meet at one
/// element, which reads as a line splitting or joining.
pub fn overlaps(s: &Scene) -> Vec<String> {
    let mut out = vec![];
    for (i, a) in s.routes.iter().enumerate() {
        for b in &s.routes[i + 1..] {
            if a.line == b.line && (a.from == b.from || a.to == b.to) {
                continue;
            }
            let hit = segments(&a.points).any(|(p, q)| {
                segments(&b.points).any(|(u, v)| {
                    let along = |a0: f64, a1: f64, b0: f64, b1: f64| a0.max(a1).min(b0.max(b1)) - a0.min(a1).max(b0.min(b1)) > 1.0;
                    (p.y == q.y && u.y == v.y && (p.y - u.y).abs() < 1.0 && along(p.x, q.x, u.x, v.x))
                        || (p.x == q.x && u.x == v.x && (p.x - u.x).abs() < 1.0 && along(p.y, q.y, u.y, v.y))
                })
            });
            if hit {
                out.push(format!("{}>{} {} on {}>{} {}", a.from, a.to, a.line.name(), b.from, b.to, b.line.name()));
            }
        }
    }
    out
}

/// Lines that run through a card, and lines that aren't square.
pub fn through(s: &Scene) -> Vec<String> {
    let hits = |r: &Rect, p: Point, q: Point| p.x.min(q.x) < r.right() - 1.0 && p.x.max(q.x) > r.x + 1.0 && p.y.min(q.y) < r.bottom() - 1.0 && p.y.max(q.y) > r.y + 1.0;
    let mut out = vec![];
    for l in &s.routes {
        for (p, q) in segments(&l.points) {
            if (p.x - q.x).abs() > 0.01 && (p.y - q.y).abs() > 0.01 {
                out.push(format!("{}>{} slants", l.from, l.to));
            }
            out.extend(s.boxes.iter().filter(|b| !b.container && hits(&b.rect, p, q)).map(|b| format!("{}>{} runs through {}", l.from, l.to, b.id)));
        }
    }
    out
}

pub fn touching(s: &Scene) -> Vec<String> {
    let cards: Vec<_> = s.boxes.iter().filter(|b| !b.container).collect();
    let mut out = vec![];
    for (i, a) in cards.iter().enumerate() {
        for b in &cards[i + 1..] {
            let (p, q) = (&a.rect, &b.rect);
            if p.x < q.right() && q.x < p.right() && p.y < q.bottom() && q.y < p.bottom() {
                out.push(format!("{} overlaps {}", a.id, b.id));
            }
        }
    }
    out
}

/// Lines whose ends don't touch what they're about, or run off the page.
pub fn adrift(m: &Model, s: &Scene) -> Vec<String> {
    let mut out = vec![];
    let on = |r: &Rect, p: &Point| {
        let near = |a: f64, b: f64| (a - b).abs() < 0.6;
        let (x, y) = (p.x > r.x - 0.6 && p.x < r.right() + 0.6, p.y > r.y - 0.6 && p.y < r.bottom() + 0.6);
        (y && (near(p.x, r.x) || near(p.x, r.right()))) || (x && (near(p.y, r.y) || near(p.y, r.bottom())))
    };
    for l in &s.routes {
        for (id, p) in [(&l.from, &l.points[0]), (&l.to, &l.points[l.points.len() - 1])] {
            let i: Id = m.find(id).unwrap();
            let good = match s.boxes.iter().find(|b| b.id == *id) {
                Some(b) => on(&b.rect, p),
                // A container with no outline: the line ends at one of its cards.
                None => m.leaves(i).iter().any(|c| s.boxes.iter().any(|b| b.id == m[*c].path && on(&b.rect, p))),
            };
            if !good {
                out.push(format!("{}>{} misses {id}", l.from, l.to));
            }
        }
        if l.points.iter().any(|p| p.x < 0.0 || p.y < 0.0 || p.x > s.width || p.y > s.height) {
            out.push(format!("{}>{} leaves the page", l.from, l.to));
        }
    }
    out
}

/// Every fault these checks know.
pub fn faults(m: &Model, s: &Scene) -> Vec<String> {
    [overlaps(s), through(s), touching(s), adrift(m, s)].concat()
}

/// Lines between these two elements.
pub fn between(s: &Scene, from: &str, to: &str, line: Line) -> usize {
    s.routes.iter().filter(|r| r.from == from && r.to == to && r.line == line).count()
}

/// Lines that run along a container's border, and ends too close to a corner.
pub fn hugging(s: &Scene) -> Vec<String> {
    const CLOSE: f64 = 4.0;
    const SHORT: f64 = 12.0;
    const CORNER: f64 = 10.0;
    let shared = |a0: f64, a1: f64, lo: f64, hi: f64| a0.max(a1).min(hi) - a0.min(a1).max(lo);
    let mut out = vec![];
    for l in &s.routes {
        for b in s.boxes.iter().filter(|b| b.container) {
            let r = &b.rect;
            for (p, q) in segments(&l.points) {
                let beside = |v: f64, a: f64, b: f64| (v - a).abs() < CLOSE || (v - b).abs() < CLOSE;
                let along = if p.x == q.x && beside(p.x, r.x, r.right()) {
                    shared(p.y, q.y, r.y, r.bottom())
                } else if p.y == q.y && beside(p.y, r.y, r.bottom()) {
                    shared(p.x, q.x, r.x, r.right())
                } else {
                    0.0
                };
                if along > SHORT {
                    out.push(format!("{}>{} runs {along} along the border of {}", l.from, l.to, b.id));
                }
            }
            for (id, p) in [(&l.from, l.points[0]), (&l.to, l.points[l.points.len() - 1])] {
                let inset = (p.x - r.x).min(r.right() - p.x).max((p.y - r.y).min(r.bottom() - p.y));
                if *id == b.id && inset < CORNER {
                    out.push(format!("{}>{} meets {id} {inset} from its corner", l.from, l.to));
                }
            }
        }
    }
    out
}
