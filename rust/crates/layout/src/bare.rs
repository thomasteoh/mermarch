//! Lines meet the edge of a card. An icon with no box round it is smaller than
//! the room it was given, so its lines are drawn on until they reach it.

use crate::finish::{Placed, simplify};
use crate::scene::{self, Point};
use mermarch_core::kinds::Look;
use mermarch_core::{Id, Model};
use std::collections::BTreeMap;

/// Between the end of a line and what it points at.
const CLEAR: f64 = 4.0;

/// Kept straight at the end of a line, so an arrowhead points at its icon.
const HEAD: f64 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Face {
    Left,
    Right,
    Top,
}

/// One end of a line at a face of an icon, and how far along the face it is.
struct Side {
    line: usize,
    last: bool,
    at: f64,
}

pub fn meet(m: &Model, boxes: &[scene::Box], lines: &mut [Placed]) {
    let bare: BTreeMap<&str, &scene::Box> =
        boxes.iter().filter(|b| b.paint.look == Look::Icon && b.icon.is_some() && b.hex.is_none() && b.stop.is_none()).map(|b| (b.id.as_str(), b)).collect();
    if bare.is_empty() {
        return;
    }
    let at = |i: Id| bare.get(m[i].path.as_str()).copied();
    let mut sides: BTreeMap<(&str, Face), Vec<Side>> = BTreeMap::new();
    for (i, l) in lines.iter_mut().enumerate() {
        if l.curved || l.mark.is_some() || l.track.is_some() || l.points.len() < 2 {
            continue;
        }
        for last in [false, true] {
            let Some(b) = at(if last { l.edge.to } else { l.edge.from }) else { continue };
            if last {
                l.points.reverse();
            }
            let (p, q) = (l.points[0], l.points[1]);
            if (p.y - q.y).abs() < 0.5 {
                sides.entry((b.id.as_str(), if q.x > p.x { Face::Right } else { Face::Left })).or_default().push(Side { line: i, last, at: p.y });
            } else if q.y < p.y {
                sides.entry((b.id.as_str(), Face::Top)).or_default().push(Side { line: i, last, at: p.x });
            } else if let Some(i) = &b.icon {
                l.points[0].y = b.texts.iter().fold(i.y + i.size, |y, t| y.max(t.y + 4.0)) + CLEAR;
            }
            if last {
                l.points.reverse();
            }
        }
    }
    for ((id, face), mut ends) in sides {
        let Some((b, i)) = bare.get(id).and_then(|b| Some((b, b.icon.as_ref()?))) else { continue };
        ends.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut ys: Vec<f64> = ends.iter().map(|e| e.at).collect();
        ys.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        let (top, end) = if face == Face::Top { (i.x + 4.0, i.x + i.wide - 4.0) } else { (i.y + 4.0, i.y + i.size - 4.0) };
        let fits = ys.iter().all(|y| (top..=end).contains(y));
        let step = ((end - top) / ys.len() as f64).min(10.0);
        let (stop, edge) = match face {
            Face::Left => (i.x - CLEAR, b.rect.x),
            Face::Right => (i.x + i.wide + CLEAR, b.rect.right()),
            Face::Top => (i.y - CLEAR, b.rect.y),
        };
        for e in ends {
            let nth = ys.iter().position(|y| (y - e.at).abs() < 0.5).unwrap_or(0) as f64;
            let y = if fits { e.at } else { (top + end) / 2.0 + step * (nth - (ys.len() - 1) as f64 / 2.0) };
            let l = &mut lines[e.line];
            if e.last {
                l.points.reverse();
            }
            // From above it's the same with the page turned over.
            let turned = face == Face::Top;
            if turned {
                turn(l);
            }
            draw_on(l, Point { x: stop, y }, edge);
            if turned {
                turn(l);
            }
            if e.last {
                l.points.reverse();
            }
        }
    }
}

fn turn(l: &mut Placed) {
    for p in &mut l.points {
        (p.x, p.y) = (p.y, p.x);
    }
    if let Some(r) = &mut l.label {
        (r.x, r.y, r.w, r.h) = (r.y, r.x, r.h, r.w);
    }
}

/// Takes the first point of a line to `to`. A stretch with a turn at its far
/// end moves up or down with it. A straight line steps at the old edge.
fn draw_on(l: &mut Placed, to: Point, edge: f64) {
    let by = to.y - l.points[0].y;
    if by.abs() < 0.5 {
        l.points[0].x = to.x;
        return;
    }
    let old = l.points[0].y;
    if l.points.len() > 2 {
        l.points[1].y = to.y;
        l.points[0] = to;
        if let Some(r) = l.label.as_mut().filter(|r| r.y < old && old < r.bottom()) {
            r.y += by;
        }
    } else {
        let far = l.points[1].x - to.x;
        let edge = if (edge - to.x).abs() < HEAD { to.x + far.signum() * HEAD.min(far.abs() / 2.0) } else { edge };
        l.points[0] = Point { x: edge, y: old };
        l.points.insert(0, Point { x: edge, y: to.y });
        l.points.insert(0, to);
    }
    l.points = simplify(&l.points);
}
