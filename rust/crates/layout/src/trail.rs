//! Named paths through the system, numbered along the lines in order.

use crate::card::{BADGE_R, place};
use crate::doubt::{Taken, around, spots};
use crate::finish::late_key;
use crate::matrix::STEP_W;
use crate::scene::*;
use crate::text::width;
use crate::{Measure, Style};
use mermarch_core::kinds::{Labels, Status, View};
use mermarch_core::{Id, Model, ROOT, Rich, Span};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// One step of a trace: a line, and what happens there.
#[derive(Clone, Debug)]
pub struct Step {
    pub from: Id,
    pub to: Id,
    pub words: Rich,
}

/// A path the source names.
#[derive(Clone, Debug)]
pub struct Trace {
    pub name: String,
    pub label: String,
    pub steps: Vec<Step>,
}

pub fn traces(m: &Model) -> Vec<Trace> {
    let steps = |t: &mermarch_core::Trace| t.steps.iter().map(|s| Step { from: s.from.element, to: s.to.element, words: s.label.clone() }).collect();
    m.traces.iter().map(|t| Trace { name: t.name.clone(), label: if t.label.is_empty() { t.name.clone() } else { t.label.clone() }, steps: steps(t) }).collect()
}

/// Whether labels become numbers, which happens when they're long or many.
pub fn numbered(m: &Model, measure: Measure) -> bool {
    let labels: Vec<_> = m.edges.iter().map(|e| &e.label).filter(|l| !l.is_empty()).collect();
    match m.ask.labels {
        Some(l) => l == Labels::Numbered,
        None => labels.len() > 6 || labels.iter().any(|l| width(measure, Style::Small, l) > 96.0),
    }
}

/// Leaves the numbers to the steps. A line on the trace says what its step
/// says, and labels that would have been numbers move to their tooltips.
pub fn quiet<'a>(m: &'a Model, measure: Measure, steps: &[Step]) -> Cow<'a, Model> {
    if steps.is_empty() || m.edges.iter().all(|e| e.label.is_empty()) {
        return Cow::Borrowed(m);
    }
    // Only a flow has room to spell labels out.
    let hide = match m.ask.view {
        None | Some(View::Flow | View::Entities | View::Meaning | View::Concepts) => numbered(m, measure),
        _ => m.ask.labels != Some(Labels::Inline),
    };
    let mut out = m.clone();
    let on: BTreeSet<(Id, Id)> = steps.iter().map(|s| (s.from, s.to)).collect();
    for e in out.edges.iter_mut().filter(|e| hide || on.contains(&(e.from, e.to))) {
        let label = std::mem::take(&mut e.label);
        if !label.is_empty() {
            e.tip = if e.tip.is_empty() { label } else { format!("{label}\n{}", e.tip).into() };
        }
    }
    Cow::Owned(out)
}

/// The most steps that one line has.
pub fn most(steps: &[Step]) -> usize {
    let mut count: BTreeMap<(Id, Id), usize> = BTreeMap::new();
    steps.iter().for_each(|s| *count.entry((s.from, s.to)).or_default() += 1);
    count.into_values().max().unwrap_or(0)
}

fn free(steps: &[Badge], p: &Point) -> bool {
    steps.iter().all(|b| (b.centre.x - p.x).hypot(b.centre.y - p.y) > 2.0 * BADGE_R)
}

/// Whether a line's mark is the only one in its cell.
fn lone(routes: &[Route], i: usize) -> bool {
    let at = routes[i].points[0];
    routes.iter().enumerate().all(|(k, r)| k == i || r.points.first().is_none_or(|p| (p.x - at.x).hypot(p.y - at.y) > 14.0))
}

/// Whether a point is on a line that has only level and upright parts.
fn on(r: &Route, p: &Point) -> bool {
    r.points.windows(2).any(|w| (w[0].x.min(w[1].x) - 1.0..=w[0].x.max(w[1].x) + 1.0).contains(&p.x) && (w[0].y.min(w[1].y) - 1.0..=w[0].y.max(w[1].y) + 1.0).contains(&p.y))
}

/// Places for a number, best first. A line that a number would cover from end
/// to end has it at its side.
fn seats(r: &Route) -> Vec<Point> {
    let long = r.points.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).fold(0.0, f64::max);
    let (Some(a), Some(b)) = (r.points.first(), r.points.last()) else { return vec![] };
    if r.curved || long > 4.5 * BADGE_R {
        return spots(&r.points, r.curved);
    }
    let (x, y, by) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, BADGE_R + 6.0);
    let side = if (a.x - b.x).abs() < (a.y - b.y).abs() { [(by, 0.0), (-by, 0.0)] } else { [(0.0, -by), (0.0, by)] };
    let out: Vec<Point> = side.iter().map(|d| Point { x: x + d.0, y: y + d.1 }).collect();
    out.into_iter().chain(spots(&r.points, false)).collect()
}

/// Numbers the steps along the lines, with what they say in the key.
pub fn mark(s: &mut Scene, m: &Model, measure: Measure, steps: &[Step]) {
    if steps.is_empty() {
        return;
    }
    let mut by: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for (i, r) in s.routes.iter().enumerate() {
        by.entry((&r.from, &r.to)).or_insert(i);
    }
    // A line to a container carries what goes to anything inside it.
    let up = |i: Id| std::iter::successors(Some(i), |&i| m[i].parent).take_while(|&i| i != ROOT);
    let find = |a: Id, b: Id| up(a).find_map(|a| up(b).find_map(|b| by.get(&(m[a].path.as_str(), m[b].path.as_str()))));
    let hits: Vec<Option<usize>> = steps.iter().map(|k| find(k.from, k.to).or_else(|| find(k.to, k.from)).copied()).collect();

    if hits.iter().all(Option::is_none) {
        s.warnings.push(Warning { at: Span::default(), text: "nothing in this view shows the trace, so its steps aren't numbered".into() });
        return;
    }

    // Everything else stays, faded, so the path stands out where it runs.
    let ends: BTreeSet<Id> = steps.iter().flat_map(|k| [k.from, k.to]).collect();
    let above: BTreeSet<Id> = ends.iter().flat_map(|&i| up(i)).collect();
    let on_it = |i: Id| above.contains(&i) || up(i).any(|i| ends.contains(&i));
    let clear: BTreeSet<&str> = m.walk(ROOT).into_iter().filter(|&i| on_it(i)).map(|i| m[i].path.as_str()).collect();
    s.boxes.iter_mut().filter(|b| !b.container).for_each(|b| b.faint = !clear.contains(b.id.as_str()));
    let kept: BTreeSet<usize> = hits.iter().flatten().copied().collect();
    s.routes.iter_mut().enumerate().for_each(|(i, r)| r.faint = !kept.contains(&i));

    let mut firm = Taken::default();
    s.boxes.iter().filter(|b| !b.container && b.hex.is_none() && b.stop.is_none()).for_each(|b| firm.add(b.rect));
    s.boxes.iter().flat_map(|b| &b.patches).for_each(|r| firm.add(*r));
    s.boxes.iter().filter_map(|b| b.stop).for_each(|r| firm.add(r));
    s.routes.iter().filter_map(|r| r.tag.as_ref()).for_each(|t| firm.add(t.rect));
    // Other lines are only in the way when there's somewhere better. Level
    // ones are apart from the rest, to tell crossing from running alongside.
    let mut lines = [Taken::default(), Taken::default()];
    for w in s.routes.iter().filter(|r| !r.curved).flat_map(|r| r.points.windows(2)) {
        if w[0].x == w[1].x || w[0].y == w[1].y {
            lines[usize::from(w[0].y != w[1].y)].add(Rect { x: w[0].x.min(w[1].x), y: w[0].y.min(w[1].y), w: (w[0].x - w[1].x).abs(), h: (w[0].y - w[1].y).abs() });
        }
    }
    let labels: BTreeMap<(Id, Id), &Rich> = m.edges.iter().filter(|e| !e.label.is_empty()).map(|e| ((e.from, e.to), &e.label)).collect();
    let size = 2.0 * BADGE_R + 3.0;
    let mut words: Vec<(usize, Rich)> = Vec::new();
    // In a matrix, a mark and its numbers share the middle of the cell.
    let mut shares: BTreeMap<usize, usize> = BTreeMap::new();
    hits.iter().flatten().filter(|&&i| s.routes[i].mark.is_some()).for_each(|&i| *shares.entry(i).or_default() += 1);
    let alone: Vec<_> = shares.into_iter().filter(|h| lone(&s.routes, h.0)).collect();
    alone.into_iter().for_each(|(i, n)| s.routes[i].points[0].x -= 8.0 + STEP_W / 2.0 * (n - 1) as f64);
    for (n, (k, hit)) in steps.iter().zip(&hits).enumerate() {
        let plain = || format!("{} to {}", m[k.from].label, m[k.to].label).split_whitespace().collect::<Vec<_>>().join(" ").into();
        let Some(i) = *hit else {
            let text = format!("step {} of the trace goes from `{}` to `{}`, but no line shows that", n + 1, m[k.from].path, m[k.to].path);
            s.warnings.push(Warning { at: Span::default(), text });
            continue;
        };
        words.push((n + 1, if k.words.is_empty() { labels.get(&(k.from, k.to)).map_or_else(plain, |l| (*l).clone()) } else { k.words.clone() }));
        let r = &s.routes[i];
        let all = if r.mark.is_some() {
            // An unconfirmed line's question mark comes first.
            let by = if r.status == Some(Status::Unconfirmed) { 32.0 } else { 16.0 };
            let nth = hits[..n].iter().filter(|h| **h == Some(i)).count();
            vec![Point { x: r.points[0].x + by + STEP_W * nth as f64, ..r.points[0] }]
        } else {
            seats(r)
        };
        let clear = |p: &&Point| !firm.hit(&around(**p, 2.0 * BADGE_R, 2.0 * BADGE_R));
        let busy = |p: &Point| {
            let far = size / 2.0;
            let beside = [(far, 0.0), (-far, 0.0), (0.0, far), (0.0, -far)].map(|(x, y)| Point { x: p.x + x, y: p.y + y });
            let near = beside.iter().any(|q| !on(r, q) && lines.iter().any(|l| l.hit(&around(*q, 3.0, 3.0))));
            let level = on(r, &beside[0]) || on(r, &beside[1]);
            let across = if level { lines[1].hit(&around(*p, size, 2.0)) } else { lines[0].hit(&around(*p, 2.0, size)) };
            if r.curved { 0 } else { usize::from(near) + 2 * usize::from(across) }
        };
        let found = all.iter().filter(clear).min_by_key(|p| busy(p)).copied();
        // With nowhere free, it goes beside whatever is there.
        let beside = || (0..20).map(|k| Point { x: all[0].x + size * f64::from(k), ..all[0] }).find(|p| free(&s.steps, p)).unwrap_or(all[0]);
        let p = found.unwrap_or_else(beside);
        firm.add(around(p, size, size));
        let text = place(Style::Badge, Ink::Badge, Anchor::Middle, p.x, p.y + 3.8, &(n + 1).to_string().into());
        s.steps.push(Badge { centre: p, number: n + 1, texts: vec![text] });
    }
    // A badge says enough about the direction where it sits.
    for r in &mut s.routes {
        r.marks.retain(|k| !s.steps.iter().any(|b| (b.centre.x - k.0.x).hypot(b.centre.y - k.0.y) < BADGE_R + 6.0));
    }
    late_key(m, measure, s, words.iter().map(|(i, w)| (*i, w)).collect());
}
