//! Who connects to whom, as a table. Sources go down the side and targets
//! across the top, with a mark in each cell for each style of line.

use crate::card::{blank, heading, place};
use crate::cells::merge;
use crate::doubt::MARK;
use crate::finish::{Placed, Plan, samples, scene};
use crate::scene::*;
use crate::text::{one_line, widest, width};
use crate::{Measure, Style};
use mermarch_core::kinds::*;
use mermarch_core::{Id, Model, ROOT, Rich, Span};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// The width and height a figure has on A4, in CSS pixels.
const PAGE: (f64, f64) = (604.0, 820.0);
const MOST_NAME: f64 = 190.0;
const MOST_HEAD: f64 = 150.0;
/// Up to this many columns have level headings.
const FEW: usize = 7;
/// Room for a question mark beside the marks.
const DOUBT: f64 = 16.0;

/// A row or a column. A container has one of its own, which heads the elements
/// inside it and holds the marks for lines to the container itself.
struct Slot {
    of: Id,
    name: String,
    head: bool,
}

/// The elements in drawing order, with those in one container together.
fn slots(m: &Model, ends: &BTreeSet<Id>) -> Vec<Slot> {
    let mut groups: BTreeMap<usize, (Id, Vec<Id>)> = BTreeMap::from([(0, (ROOT, vec![]))]);
    let order: BTreeMap<Id, usize> = [ROOT].into_iter().chain(m.walk(ROOT)).enumerate().map(|(k, i)| (i, k)).collect();
    let place = |i: &Id| order.get(i).copied().unwrap_or(0);
    let mut all: Vec<Id> = ends.iter().copied().collect();
    all.sort_by_key(place);
    for i in all {
        let (home, inside) = if m[i].is_leaf() { (m[i].parent.unwrap_or(ROOT), true) } else { (i, false) };
        let list = &mut groups.entry(place(&home)).or_insert((home, vec![])).1;
        if inside {
            list.push(i);
        }
    }
    let name = |i: Id| m[i].label.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    for (home, list) in groups.into_values() {
        if home != ROOT {
            let mut names = vec![name(home)];
            let mut up = m[home].parent;
            while let Some(p) = up.filter(|&p| p != ROOT) {
                names.push(name(p));
                up = m[p].parent;
            }
            names.reverse();
            out.push(Slot { of: home, name: names.join(" / "), head: true });
        }
        out.extend(list.into_iter().map(|i| Slot { of: i, name: name(i), head: false }));
    }
    out
}

/// Room for each further step's number.
pub const STEP_W: f64 = 20.0;

/// `steps` is the most steps of a trace that one line has.
pub fn arrange(m: &Model, measure: Measure, steps: usize) -> Scene {
    // A line with two directions says two things, so it has two marks.
    let mut facts = Vec::new();
    for (_, e) in merge(m) {
        if e.both {
            facts.push(Cow::Owned(mermarch_core::Edge { from: e.to, to: e.from, ..(*e).clone() }));
        }
        facts.push(e);
    }
    let rows = slots(m, &facts.iter().map(|e| e.from).collect());
    let cols = slots(m, &facts.iter().map(|e| e.to).collect());
    let (at_row, at_col) = (places(&rows), places(&cols));
    let unsure = facts.iter().any(|e| e.status == Some(Status::Unconfirmed));

    // Elements get their question mark at the end of their row's name, or by
    // their column's when they have no row.
    let unknown = |s: &Slot| m[s.of].status == Some(Status::Unconfirmed);
    let marked = |s: &Slot| unknown(s) && !at_row.contains_key(&s.of);
    let style = |s: &Slot| if s.head { Style::Badge } else { Style::Small };
    let short = |s: &Slot, most: f64| one_line(measure, style(s), &s.name, most, false);
    let indent = |s: &Slot| if s.head || rows.first().is_some_and(|r| !r.head) && m[s.of].parent == Some(ROOT) { 6.0 } else { 14.0 };
    let names: Vec<String> = rows.iter().map(|s| short(s, MOST_NAME)).collect();
    let left = names.iter().zip(&rows).fold(56.0f64, |w, (n, s)| w.max(indent(s) + measure.width(style(s), n) + 10.0 + if unknown(s) { MARK } else { 0.0 })).ceil();
    let few = cols.len() <= FEW;
    // Every step's number needs room beside the mark.
    let least = if unsure {
        34.0
    } else if cols.iter().any(marked) {
        24.0
    } else {
        16.0f64
    } + 14.0 * steps.min(1) as f64
        + STEP_W * steps.saturating_sub(1) as f64;
    let room = (PAGE.0 - left) / cols.len().max(1) as f64;
    let cell = if few { room.clamp(64.0, 110.0) } else { room.clamp(least, least.max(34.0)) }.floor();
    let tall = if rows.len() > 30 { 18.0 } else { 22.0 };

    let mut ground = Vec::new();
    let heads: Vec<Vec<Rich>> = cols.iter().map(|s| if few { heading(measure, style(s), &s.name, cell - 8.0, 4) } else { vec![short(s, MOST_HEAD).into()] }).collect();
    const TURN: f64 = -60.0;
    let (rise, run) = (0.866_025, 0.5);
    let top = if few {
        heads.iter().zip(&cols).fold(1.0f64, |h, (l, s)| h.max(l.len() as f64 + if marked(s) { MARK / 15.0 } else { 0.0 })) * 15.0 + 12.0
    } else {
        heads.iter().zip(&cols).fold(40.0f64, |h, (l, s)| h.max((widest(measure, style(s), l) + if marked(s) { MARK } else { 0.0 }) * rise + 16.0))
    }
    .max(28.0)
    .ceil();
    let x_of = |c: usize| left + cell * c as f64;
    let y_of = |r: usize| top + tall * r as f64;
    let (right, bottom) = (x_of(cols.len()), y_of(rows.len()));
    let mut wide = right;

    let strip = |rect| Ground::Band { rect, layer: "heading".into(), texts: vec![] };
    ground.extend(cols.iter().enumerate().filter(|s| s.1.head).map(|(c, _)| strip(Rect { x: x_of(c), y: top, w: cell, h: bottom - top })));
    ground.extend(rows.iter().enumerate().filter(|s| s.1.head).map(|(r, _)| strip(Rect { x: 0.0, y: y_of(r), w: right, h: tall })));
    let p = |x: f64, y: f64| Point { x, y };
    let mut lines: Vec<[Point; 2]> = (0..=rows.len()).map(|r| [p(0.0, y_of(r)), p(right, y_of(r))]).collect();
    lines.extend((0..=cols.len()).map(|c| [p(x_of(c), top), p(x_of(c), bottom)]));
    if !cols.is_empty() {
        ground.push(Ground::Rules { lines });
    }
    let mut title = |style, ink, anchor, x, y, turn, s: &Rich| ground.push(Ground::Title { text: Text { turn, ..place(style, ink, anchor, x, y, s) }, region: None });
    for (r, (s, n)) in rows.iter().zip(&names).enumerate() {
        title(style(s), Ink::Ink, Anchor::Start, indent(s), y_of(r) + tall / 2.0 + 4.0, 0.0, &n.as_str().into());
    }
    for (c, (s, l)) in cols.iter().zip(&heads).enumerate() {
        let x = x_of(c) + cell / 2.0;
        if few {
            for (i, t) in l.iter().enumerate() {
                title(style(s), Ink::Ink, Anchor::Middle, x, top - 9.0 - 15.0 * (l.len() - 1 - i) as f64, 0.0, t);
            }
        } else if let Some(t) = l.first() {
            let along = if marked(s) { MARK } else { 0.0 };
            title(style(s), Ink::Ink, Anchor::Start, x + 4.0 + along * run, top - 6.0 - along * rise, TURN, t);
            wide = wide.max(x + 8.0 + along * run + width(measure, style(s), t) * run + 6.0);
        }
    }
    if !facts.is_empty() {
        title(Style::Small, Ink::Muted, Anchor::Start, 6.0, top - 8.0, 0.0, &"From".into());
        title(Style::Small, Ink::Muted, Anchor::End, left - 8.0, top - 8.0, 0.0, &"To".into());
    }

    let mut boxes = Vec::new();
    let mut done = BTreeSet::new();
    let sides = rows.iter().enumerate().map(|(r, s)| (s, Rect { x: 0.0, y: y_of(r), w: left, h: tall }));
    let tops = cols.iter().enumerate().map(|(c, s)| (s, Rect { x: x_of(c), y: top - 24.0, w: cell, h: 24.0 }));
    for (k, (s, rect)) in sides.chain(tops).enumerate() {
        // The words are drawn with the table, so this is only a place to point at.
        if done.insert(s.of) {
            let mut b = blank(&m[s.of], rect, 0);
            (b.paint.look, b.paint.shape, b.paint.texture) = (Look::Plain, Shape::Box, Texture::None);
            b.paint.fill = String::new();
            if b.tip.is_empty() && !names.contains(&s.name) {
                b.tip = s.name.clone();
            }
            if marked(s) {
                let high = if few { 15.0 * heads[k - rows.len()].len() as f64 + 5.0 + MARK / 2.0 } else { 11.0 };
                b.doubt = Some(Point { x: rect.x + rect.w / 2.0, y: top - high });
            }
            boxes.push(b);
        }
    }

    let mut cells: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (i, e) in facts.iter().enumerate() {
        cells.entry((at_row[&e.from], at_col[&e.to])).or_default().push(i);
    }
    let mut marks = vec![(Point::default(), 0.0); facts.len()];
    for ((r, c), mut list) in cells {
        list.sort_by_key(|&i| facts[i].line);
        let doubt = list.iter().any(|&i| facts[i].status == Some(Status::Unconfirmed));
        let w = (cell - if doubt { DOUBT } else { 0.0 }).min(34.0);
        let mid = p(x_of(c) + (cell - if doubt { DOUBT } else { 0.0 }) / 2.0, y_of(r) + tall / 2.0);
        let across = list.len().min(2) as f64;
        let down = list.len().div_ceil(2) as f64;
        let step = (w / across).min(14.0);
        let size = (0.27 * tall / down.max(1.0) * if down > 1.0 { 1.3 } else { 1.0 }).min(step * 0.36);
        for (k, &i) in list.iter().enumerate() {
            let (kx, ky) = ((k % 2) as f64, (k / 2) as f64);
            marks[i] = (p(mid.x + (kx - (across - 1.0) / 2.0) * step, mid.y + (ky - (down - 1.0) / 2.0) * tall * 0.44), size);
        }
    }
    let used: BTreeSet<Line> = facts.iter().map(|e| e.line).collect();
    let lines = facts
        .into_iter()
        .zip(marks)
        .map(|(mut e, (at, size))| {
            if !e.label.is_empty() {
                let tip = if e.tip.is_empty() { e.label.to_string() } else { format!("{}\n{}", e.label, e.tip) };
                e.to_mut().tip = tip.into();
            }
            Placed { mark: Some(size), ..Placed::new(e, vec![at]) }
        })
        .collect();

    let mut warnings = Vec::new();
    let fit = (PAGE.0 / wide).min(PAGE.1 / bottom).max((PAGE.1 / wide).min(PAGE.0 / bottom)).min(1.0);
    if rows.is_empty() {
        warnings.push(Warning { at: Span::default(), text: "there are no lines to show in a matrix".into() });
    } else if fit * 9.0 < 6.0 {
        let text = format!("a matrix of {} by {} prints at {:.1}pt on A4, use `only`, `depth` or `lines` to show less", rows.len(), cols.len(), fit * 9.0);
        warnings.push(Warning { at: Span::default(), text });
    }
    let mut s = scene(m, measure, Plan { width: wide.max(60.0), height: bottom.max(20.0) + 4.0, ground, boxes, lines, warnings, plain: true });
    let items = used.into_iter().map(|l| (l, Part::Mark, l.name().to_string())).collect();
    samples(measure, &mut s, items);
    s
}

fn places(slots: &[Slot]) -> BTreeMap<Id, usize> {
    slots.iter().enumerate().map(|(k, s)| (s.of, k)).collect()
}
