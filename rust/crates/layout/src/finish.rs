//! Turns placed cards and lines into a scene: bridges, marks, labels, and
//! everything under the drawing. Every view ends here.

use crate::card::{BADGE_R, place};
use crate::near::Near;
use crate::scene::{self, *};
use crate::text::{flat, shorten, widest, width, wrap};
use crate::{Measure, Style};
use mermarch_core::kinds::*;
use mermarch_core::{Edge, Id, Model, ROOT, Rich};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// A line with its place settled. Its words come from `edge`.
pub struct Placed<'a> {
    pub edge: Cow<'a, Edge>,
    pub points: Vec<Point>,
    pub curved: bool,
    pub label: Option<Rect>,
    pub number: Option<usize>,
    /// How a matrix or a transit map draws it.
    pub mark: Option<f64>,
    pub track: Option<usize>,
}

impl<'a> Placed<'a> {
    pub fn new(edge: Cow<'a, Edge>, points: Vec<Point>) -> Self {
        Self { edge, points, curved: false, label: None, number: None, mark: None, track: None }
    }
    /// Drawn as a line with square turns, a head and a tail.
    fn plain(&self) -> bool {
        !self.curved && self.mark.is_none() && self.track.is_none()
    }
}

/// A drawing before the parts that follow from it.
#[derive(Default)]
pub struct Plan<'a> {
    pub width: f64,
    pub height: f64,
    pub ground: Vec<Ground>,
    pub boxes: Vec<scene::Box>,
    pub lines: Vec<Placed<'a>>,
    pub warnings: Vec<Warning>,
    /// Elements don't show their styles here, so the legend leaves those out.
    pub plain: bool,
}

pub fn scene(m: &Model, measure: Measure, plan: Plan) -> Scene {
    let Plan { width, height, ground, boxes, mut lines, warnings, plain } = plan;
    crate::bare::meet(m, &boxes, &mut lines);
    let hops = crossings(&lines, width, height);
    let most = lines.iter().fold(0.0f64, |v, l| v.max(l.edge.volume));
    let containers: Vec<&scene::Box> = boxes.iter().filter(|b| b.container).collect();
    let panels: Vec<&Rect> = ground
        .iter()
        .filter_map(|g| match g {
            Ground::Band { rect, layer, .. } if layer.is_empty() => Some(rect),
            _ => None,
        })
        .collect();
    let mut done = Near::new(width, height);
    let mut routes = Vec::new();
    for (l, hops) in lines.iter().zip(hops) {
        let e = &*l.edge;
        let marks = if e.both || e.head == End::None || !(l.curved || l.plain()) { vec![] } else { marks(l, &hops, &containers, &mut done) };
        let tag = l.label.map(|r| {
            let on = containers.iter().filter(|b| b.rect.holds(&r)).map(|b| b.depth).max();
            // A plain panel has the colour of an outermost container.
            let on = on.or_else(|| panels.iter().any(|p| p.holds(&r)).then_some(0));
            let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            let text = match l.number {
                Some(n) => place(Style::Badge, Ink::Badge, Anchor::Middle, x, y + 3.8, &n.to_string().into()),
                None => place(Style::Small, Ink::Ink, Anchor::Middle, x, y + 4.0, &flat(&e.label)),
            };
            Tag { rect: r, on, text, number: l.number }
        });
        routes.push(Route {
            from: m[e.from].path.clone(),
            to: m[e.to].path.clone(),
            line: e.line,
            head: e.head,
            tail: e.tail,
            both: e.both,
            weight: e.weight,
            share: if most > 0.0 { e.volume / most } else { 0.0 },
            status: e.status,
            faint: false,
            doubt: None,
            points: l.points.clone(),
            curved: l.curved,
            mark: l.mark,
            track: l.track,
            hops,
            marks,
            tag,
            tip: e.tip.to_string(),
        });
    }
    let mut s = Scene {
        format: SCENE_FORMAT,
        title: m.ask.title.clone(),
        description: describe(m),
        width,
        bare: width,
        page: None,
        key_sides: None,
        height,
        logo: None,
        ground,
        boxes,
        routes,
        key_rule: None,
        key: vec![],
        samples: vec![],
        swatches: vec![],
        sources: vec![],
        steps: vec![],
        warnings,
    };
    let mut seen = BTreeSet::new();
    let items = lines.iter().filter_map(|l| Some((l.number?, &l.edge.label))).filter(|i| seen.insert(i.0)).collect();
    key(measure, &mut s, items);
    legend(measure, &mut s, &lines);
    if !plain {
        swatches(m, measure, &mut s);
    }
    sources(m, measure, &mut s);
    s
}

/// The connections as sentences, for screen readers.
fn describe(m: &Model) -> String {
    let mut say: Vec<String> = m
        .edges
        .iter()
        .map(|e| {
            let s = format!("{} to {}", m[e.from].label, m[e.to].label);
            if e.label.is_empty() { s } else { format!("{s}: {}", e.label) }
        })
        .collect();
    if say.is_empty() {
        say = m.walk(ROOT).into_iter().map(|i| m[i].label.to_string()).collect();
    }
    say.join(". ")
}

/// The cards of a drawing, in order.
pub fn leaves(m: &Model) -> Vec<Id> {
    m.walk(ROOT).into_iter().filter(|&i| m[i].is_leaf()).collect()
}

/// Lists numbered labels under the drawing, reading down each column.
fn key(measure: Measure, s: &mut Scene, mut items: Vec<(usize, &Rich)>) {
    if items.is_empty() {
        return;
    }
    items.sort_by_key(|i| i.0);
    s.width = s.width.max(420.0);
    let w = s.width;
    let wide = items.iter().fold(0.0f64, |w, i| w.max(width(measure, Style::Text, i.1)));
    let mut cols = 1;
    if items.len() > 3 {
        cols = (((w + 16.0) / (wide + 62.0)) as usize).clamp(1, 4);
        if w >= 560.0 {
            cols = cols.max(2);
        }
    }
    let cw = (w - 8.0 - 24.0 * (cols - 1) as f64) / cols as f64;
    s.bare = w;
    s.key_rule = Some(s.height + 6.0);
    let top = s.height + 16.0;
    let mut bottom = top;
    for (c, col) in items.chunks(items.len().div_ceil(cols)).enumerate() {
        let (mut y, x) = (top, 4.0 + c as f64 * (cw + 24.0));
        for (number, label) in col {
            let centre = Point { x: x + BADGE_R + 1.0, y: y + BADGE_R + 1.0 };
            let mut texts = vec![place(Style::Badge, Ink::Badge, Anchor::Middle, centre.x, centre.y + 3.8, &number.to_string().into())];
            for (i, line) in wrap(measure, Style::Text, label, cw - 30.0, usize::MAX).iter().enumerate() {
                if i > 0 {
                    y += 15.0;
                }
                texts.push(place(Style::Text, Ink::Ink, Anchor::Start, x + 28.0, y + 14.0, line));
            }
            s.key.push(Badge { centre, number: *number, texts });
            y += 25.0;
        }
        bottom = bottom.max(y);
    }
    s.height = bottom;
}

/// Where the legend starts.
pub fn under(s: &Scene) -> f64 {
    let tops = s.samples.iter().map(|k| k.at.y - if k.share > 0.0 { 14.0 } else { 18.0 }).chain(s.swatches.iter().map(|k| k.at.y - 8.0));
    tops.chain(s.sources.iter().filter_map(|k| k.texts.first()).map(|t| t.y - 20.0)).fold(s.height, f64::min)
}

/// Adds a numbered key to a finished drawing, above its legend, and any
/// sources that only the key cites.
pub fn late_key(m: &Model, measure: Measure, s: &mut Scene, items: Vec<(usize, &Rich)>) {
    if let Some(t) = s.sources.first().and_then(|k| k.texts.first()) {
        s.height = t.y - 20.0;
        s.sources.clear();
    }
    let (top, old) = (under(s), s.height);
    s.height = top;
    key(measure, s, items);
    let tall = s.height - top;
    s.height = old;
    room(s, tall);
    sources(m, measure, s);
}

/// Pushes the legend and the sources down, and says where the room starts.
pub fn room(s: &mut Scene, tall: f64) -> f64 {
    let top = under(s);
    for k in &mut s.samples {
        k.at.y += tall;
        k.text.y += tall;
    }
    for k in &mut s.swatches {
        k.at.y += tall;
        k.text.y += tall;
    }
    s.sources.iter_mut().flat_map(|k| &mut k.texts).for_each(|t| t.y += tall);
    s.height += tall;
    top
}

/// Rows of samples above the rest of the legend, as many as they need.
pub fn samples(measure: Measure, s: &mut Scene, items: Vec<(Line, Part, String)>) {
    let most = s.width.max(420.0);
    let mut spots = Vec::new();
    let (mut x, mut rows) = (4.0, 0);
    for i in &items {
        let w = 36.0 + measure.width(Style::Small, &i.2);
        if x > 4.0 && x + w > most {
            (x, rows) = (4.0, rows + 1);
        }
        spots.push((x, rows));
        x += w + 24.0;
        s.width = s.width.max(x - 20.0);
    }
    if items.is_empty() {
        return;
    }
    let top = room(s, 30.0 + 22.0 * rows as f64);
    let new = items.into_iter().zip(spots).map(|((line, part, text), (x, row))| {
        let y = top + 18.0 + 22.0 * row as f64;
        let text = place(Style::Small, Ink::Muted, Anchor::Start, x + 36.0, y + 4.0, &text.into());
        Sample { at: Point { x, y }, line, part, share: 0.0, status: None, text }
    });
    s.samples.splice(0..0, new);
}

fn legend(measure: Measure, s: &mut Scene, lines: &[Placed]) {
    let mut row = |up: f64, tall: f64, items: Vec<(Line, f64, String)>| {
        let (y, mut x) = (s.height + up, 4.0);
        for (line, share, text) in items {
            let w = measure.width(Style::Small, &text);
            let text = place(Style::Small, Ink::Muted, Anchor::Start, x + 36.0, y + 4.0, &text.into());
            s.samples.push(Sample { at: Point { x, y }, line, part: Part::Whole, share, status: None, text });
            x += 36.0 + w + 24.0;
        }
        s.width = s.width.max(x - 20.0);
        s.height += tall;
    };
    let used: Vec<Line> = Line::ALL.into_iter().filter(|l| lines.iter().any(|p| p.edge.line == *l && (p.curved || p.plain()))).collect();
    if used.len() > 1 {
        row(18.0, 30.0, used.into_iter().map(|l| (l, 0.0, l.name().to_string())).collect());
    }
    let mut sized: Vec<&Edge> = lines.iter().filter(|l| l.curved || l.plain()).map(|l| &*l.edge).filter(|e| e.volume > 0.0).collect();
    sized.sort_by(|a, b| a.volume.total_cmp(&b.volume));
    if let (Some(a), Some(b)) = (sized.first(), sized.last())
        && b.volume > a.volume
    {
        row(14.0, 28.0, [a, b].map(|e| (e.line, e.volume / b.volume, mermarch_core::eval::say_amount(e.volume, &e.unit))).to_vec());
    }
}

/// The styles the legend explains, across as many rows as they need.
fn swatches(m: &Model, measure: Measure, s: &mut Scene) {
    if m.keys.is_empty() {
        return;
    }
    let (mut x, mut y) = (4.0, s.height + 8.0);
    for k in &m.keys {
        let wide = 28.0 + measure.width(Style::Small, &k.label) + 20.0;
        if x > 4.0 && x + wide > s.width.max(420.0) {
            (x, y) = (4.0, y + 22.0);
            s.height += 22.0;
        }
        let text = place(Style::Small, Ink::Muted, Anchor::Start, x + 28.0, y + 10.0, &k.label.as_str().into());
        s.swatches.push(Swatch { at: Point { x, y }, paint: k.paint.clone(), text });
        x += wide;
        s.width = s.width.max(x - 20.0);
    }
    s.height += 28.0;
}

/// Lists the sources whose marks can be seen, so a mark that a view leaves out
/// takes its source with it.
fn sources(m: &Model, measure: Measure, s: &mut Scene) {
    let texts = s.boxes.iter().flat_map(|b| &b.texts).chain(s.routes.iter().filter_map(|r| Some(&r.tag.as_ref()?.text))).chain(s.key.iter().flat_map(|k| &k.texts));
    let cited: BTreeSet<&str> = texts.flat_map(|t| &t.runs).filter_map(|r| r.cite.as_deref()).collect();
    let room = s.width.max(420.0) - 26.0;
    let mut out = Vec::new();
    let mut y = s.height + 10.0;
    for r in m.refs.iter().filter(|r| cited.contains(r.key.as_str())) {
        let mut texts = vec![place(Style::Small, Ink::Ink, Anchor::Start, 4.0, y + 10.0, &r.letter.as_str().into())];
        let lines = wrap(measure, Style::Small, &r.label, room, 20);
        for (i, l) in lines.iter().enumerate() {
            if i > 0 {
                y += 16.0;
            }
            texts.push(place(Style::Small, Ink::Muted, Anchor::Start, 22.0, y + 10.0, l));
        }
        let mut far = 22.0 + widest(measure, Style::Small, &lines) + 4.0;
        if !r.link.is_empty() {
            let link = shorten(measure, Style::Small, &r.link, room);
            let w = measure.width(Style::Small, &link);
            let mut x = 22.0;
            if let Some(l) = lines.last() {
                x += width(measure, Style::Small, l) + 8.0;
                if x + w > room + 22.0 {
                    (x, y) = (22.0, y + 16.0);
                }
            }
            far = far.max(x + w + 4.0);
            texts.push(place(Style::Small, Ink::Ink, Anchor::Start, x, y + 10.0, &link.into()));
        }
        (s.width, s.bare) = (s.width.max(far), s.bare.max(far));
        out.push(Source { key: r.key.clone(), link: r.link.clone(), texts });
        y += 19.0;
    }
    if !out.is_empty() {
        s.height = y + 4.0;
        s.sources = out;
    }
}

/// Drops points that don't turn a line.
pub fn simplify(pts: &[Point]) -> Vec<Point> {
    let same = |a: f64, b: f64| (a - b).abs() < 0.5;
    let mut out: Vec<Point> = Vec::new();
    for &p in pts {
        match out[..] {
            [.., b] if same(b.x, p.x) && same(b.y, p.y) => continue,
            [.., a, b] if (same(a.x, b.x) && same(b.x, p.x)) || (same(a.y, b.y) && same(b.y, p.y)) => {
                out.pop();
            }
            _ => {}
        }
        out.push(p);
    }
    out
}

const HOP: f64 = 5.0;
/// Past this many crossings a drawing is a solid block of lines, and nobody
/// could pick out a hop.
const MOST_CROSSINGS: usize = 5_000_000;

/// The horizontal line hops over the vertical one, everywhere, so a hop always
/// means "these aren't connected". Upright stretches are looked up by position.
fn crossings(lines: &[Placed], width: f64, height: f64) -> Vec<Vec<Hop>> {
    let mut near = Near::new(width, height);
    let mut upright: Vec<(f64, f64, f64, usize)> = Vec::new();
    for (j, p) in lines.iter().enumerate().filter(|l| l.1.plain()) {
        for s in p.points.windows(2) {
            if (s[0].x - s[1].x).abs() <= 0.5 {
                let (top, bottom) = (s[0].y.min(s[1].y), s[0].y.max(s[1].y));
                upright.push((s[0].x, top, bottom, j));
                near.add(Rect { x: s[0].x, y: top, w: 0.0, h: bottom - top });
            }
        }
    }
    let mut over: Vec<f64> = Vec::new();
    let mut left = MOST_CROSSINGS;
    let all = lines
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut out: Vec<Hop> = Vec::new();
            if !p.plain() {
                return out;
            }
            for (k, s) in p.points.windows(2).enumerate() {
                if (s[0].y - s[1].y).abs() > 0.5 {
                    continue;
                }
                let (lo, hi) = (s[0].x.min(s[1].x) + HOP, s[0].x.max(s[1].x) - HOP);
                over.clear();
                if left == 0 {
                    return out;
                }
                near.each(&Rect { x: lo, y: s[0].y, w: (hi - lo).max(0.0), h: 0.0 }, 0.0, |u| {
                    left -= 1;
                    let u = upright[u];
                    if u.3 != i && u.0 > lo && u.0 < hi && u.1 < s[0].y - 2.0 && u.2 > s[0].y + 2.0 {
                        over.push(u.0);
                    }
                    left > 0
                });
                over.sort_by(f64::total_cmp);
                for &x in &over {
                    match out.last_mut() {
                        // Lines packed close together share one longer bridge.
                        Some(h) if h.segment == k && x - h.to < 2.0 * HOP + 2.0 => h.to = x,
                        _ => out.push(Hop { segment: k, from: x, to: x }),
                    }
                }
            }
            out
        })
        .collect();
    // A few lines that hop and others that don't would say the wrong thing.
    if left == 0 { vec![vec![]; lines.len()] } else { all }
}

/// Repeats the direction partway along long lines, and on every curve, which
/// has no room for an arrowhead.
fn marks(l: &Placed, hops: &[Hop], containers: &[&scene::Box], done: &mut Near) -> Vec<(Point, f64)> {
    let mut out = Vec::new();
    let mut put = |at: Point, turn: f64| {
        let spot = Rect { x: at.x, y: at.y, w: 0.0, h: 0.0 };
        let mut clear = !l.label.is_some_and(|l| (l.x + l.w / 2.0 - at.x).hypot(l.y + l.h / 2.0 - at.y) < l.w / 2.0 + 14.0);
        done.each(&spot, 40.0, |i| {
            let q = done.rect(i);
            clear &= (q.x - at.x).hypot(q.y - at.y) >= 40.0;
            clear
        });
        if clear {
            done.add(spot);
            out.push((at, turn));
        }
    };
    if let (true, [a, h, b]) = (l.curved, &l.points[..]) {
        let turn = (b.y - a.y).atan2(b.x - a.x).to_degrees();
        // Rounded, because machines can differ in the last digit.
        put(Point { x: (a.x + 2.0 * h.x + b.x) / 4.0, y: (a.y + 2.0 * h.y + b.y) / 4.0 }, (turn * 100.0).round() / 100.0);
        return out;
    }
    for (k, s) in l.points.windows(2).enumerate() {
        let (a, b) = (s[0], s[1]);
        if (a.x - b.x).abs() + (a.y - b.y).abs() < 200.0 {
            continue;
        }
        let at = Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 };
        let clear = !hops.iter().any(|h| h.segment == k && at.x >= h.from - 14.0 && at.x <= h.to + 14.0)
            && !containers.iter().any(|b| at.x > b.rect.x && at.x < b.rect.right() && (at.y - b.rect.y - 20.0).abs() < 16.0);
        if clear {
            // Lines are square, so the angle is one of four.
            put(
                at,
                if (a.y - b.y).abs() < 0.5 {
                    if b.x > a.x { 0.0 } else { 180.0 }
                } else if b.y > a.y {
                    90.0
                } else {
                    -90.0
                },
            );
        }
    }
    out
}
