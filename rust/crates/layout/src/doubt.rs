//! Places a question mark on whatever nobody has confirmed, and explains it in
//! the legend, beside planned lines. It runs on a finished scene, so every view
//! does this alike.

use crate::finish::room;
use crate::{Anchor, Ink, Measure, OTHERS, Part, Point, Rect, Sample, Scene, Style, Text};
use mermarch_core::kinds::{Dash, Line, Look, Status, View};
use mermarch_core::{Model, ROOT};
use std::collections::{BTreeMap, BTreeSet};

/// Room a question mark needs, edge included.
pub const MARK: f64 = 16.0;

/// What's already drawn near the lines, looked up by position.
#[derive(Default)]
pub struct Taken(BTreeMap<(i64, i64), Vec<Rect>>);

impl Taken {
    fn cells(r: &Rect) -> impl Iterator<Item = (i64, i64)> {
        const CELL: f64 = 64.0;
        let at = |v: f64| (v / CELL).floor() as i64;
        let (x0, x1, y0, y1) = (at(r.x), at(r.right()), at(r.y), at(r.bottom()));
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y)))
    }
    pub fn add(&mut self, r: Rect) {
        for c in Self::cells(&r) {
            self.0.entry(c).or_default().push(r);
        }
    }
    pub fn hit(&self, r: &Rect) -> bool {
        let meets = |o: &Rect| o.x < r.right() && r.x < o.right() && o.y < r.bottom() && r.y < o.bottom();
        Self::cells(r).any(|c| self.0.get(&c).is_some_and(|l| l.iter().any(meets)))
    }
}

pub fn around(p: Point, w: f64, h: f64) -> Rect {
    Rect { x: p.x - w / 2.0, y: p.y - h / 2.0, w, h }
}

pub fn mark(s: &mut Scene, m: &Model, measure: Measure) {
    let unsure: BTreeSet<&str> = m.walk(ROOT).into_iter().filter(|&i| m[i].status == Some(Status::Unconfirmed)).map(|i| m[i].path.as_str()).collect();
    let lines = s.routes.iter().any(|r| r.status == Some(Status::Unconfirmed));
    let mut any = lines;
    for b in s.boxes.iter_mut().filter(|b| unsure.contains(b.id.as_str())) {
        any = true;
        // A name in a table has no edge.
        b.unconfirmed = m.ask.view != Some(View::Matrix);
        b.doubt = b.doubt.or(Some(match b.hex {
            Some(_) => Point { x: b.rect.x + b.rect.w / 2.0 + 14.0, y: b.rect.y + b.rect.h / 2.0 + 14.0 },
            None if b.rect.h < 40.0 => Point { x: b.rect.right() - 10.0, y: b.rect.y + b.rect.h / 2.0 },
            // On the bottom edge, clear of the words and the tone.
            None => Point { x: b.rect.right() - 14.0, y: b.rect.bottom() - 3.0 },
        }));
    }
    if lines {
        routes(s);
    }
    let cards = planned(s);
    if let Some(part) = cards {
        legend(s, measure, Status::Planned, (Line::Request, part), "Planned");
    }
    if let Some(r) = s.routes.iter().find(|r| r.status == Some(Status::Planned)) {
        let part = if r.mark.is_some() { Part::Mark } else { r.track.map_or(Part::Whole, |_| Part::Track(OTHERS)) };
        let line = if r.mark.is_some() { r.line } else { Line::Request };
        legend(s, measure, Status::Planned, (line, part), if cards.is_some() { "Planned line" } else { "Planned" });
    }
    if any {
        legend(s, measure, Status::Unconfirmed, (Line::Request, Part::Whole), "Not confirmed");
    }
}

/// How this view shows a planned element, when it holds one. A style can give
/// it an edge of its own, and an entry that says so.
fn planned(s: &Scene) -> Option<Part> {
    if s.swatches.iter().any(|k| k.text.text.eq_ignore_ascii_case("planned")) {
        return None;
    }
    s.boxes.iter().filter(|b| b.planned && !b.unconfirmed).find_map(|b| match (b.hex, b.stop) {
        (Some(_), _) => Some(Part::Place),
        (_, Some(_)) => Some(Part::Stop),
        _ => (b.container || !matches!(b.paint.look, Look::Plain | Look::Icon) && !b.root).then_some(Part::Card).filter(|_| b.paint.dash == Dash::Solid),
    })
}

fn routes(s: &mut Scene) {
    let mut taken = Taken::default();
    s.steps.iter().for_each(|k| taken.add(around(k.centre, 20.0, 20.0)));
    for r in &s.routes {
        r.tag.iter().for_each(|t| taken.add(t.rect));
        r.marks.iter().for_each(|m| taken.add(around(m.0, 10.0, 10.0)));
        for h in &r.hops {
            if let Some(p) = r.points.get(h.segment) {
                taken.add(Rect { x: h.from - 5.0, y: p.y - 5.0, w: h.to - h.from + 10.0, h: 10.0 });
            }
        }
    }
    for r in s.routes.iter_mut().filter(|r| r.status == Some(Status::Unconfirmed)) {
        if let (Some(_), [p, ..]) = (r.mark, &r.points[..]) {
            r.doubt = Some(Point { x: p.x + 14.0, y: p.y });
            continue;
        }
        let spots = spots(&r.points, r.curved);
        let free = spots.iter().copied().find(|p| !taken.hit(&around(*p, MARK, MARK)));
        r.doubt = free.or(spots.first().copied());
        if let Some(p) = r.doubt {
            taken.add(around(p, MARK, MARK));
        }
    }
}

/// Places along a line, best first: near the middle of its longest stretch.
pub fn spots(p: &[Point], curved: bool) -> Vec<Point> {
    const PARTS: [f64; 9] = [0.5, 0.4, 0.6, 0.3, 0.7, 0.2, 0.8, 0.15, 0.85];
    if let (true, [a, h, b]) = (curved, p) {
        let on = |t: f64| {
            let u = 1.0 - t;
            Point { x: u * u * a.x + 2.0 * u * t * h.x + t * t * b.x, y: u * u * a.y + 2.0 * u * t * h.y + t * t * b.y }
        };
        return PARTS.map(on).to_vec();
    }
    let mut parts: Vec<(f64, Point, Point)> = p.windows(2).map(|w| ((w[1].x - w[0].x).hypot(w[1].y - w[0].y), w[0], w[1])).collect();
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    parts.iter().flat_map(|(_, a, b)| PARTS.map(|t| Point { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t })).collect()
}

/// Joins the row of line styles, or makes a row above the rest of the legend.
fn legend(s: &mut Scene, measure: Measure, status: Status, (line, part): (Line, Part), label: &str) {
    let row = s.samples.iter().rev().find(|k| k.share == 0.0);
    let (x, y) = if let Some(k) = row {
        (k.text.x + measure.width(Style::Small, &k.text.text) + 24.0, k.at.y)
    } else {
        let top = room(s, 30.0);
        (4.0, top + 18.0)
    };
    let text = Text { style: Style::Small, ink: Ink::Muted, anchor: Anchor::Start, x: x + 36.0, y: y + 4.0, turn: 0.0, text: label.into(), runs: vec![] };
    s.samples.push(Sample { at: Point { x, y }, line, part, share: 0.0, status: Some(status), text });
    s.width = s.width.max(x + 36.0 + measure.width(Style::Small, label) + 4.0);
}
