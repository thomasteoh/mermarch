//! Which pictures a drawing needs, and room for a logo above it.

use crate::card::{has_icon, vendor};
use crate::{Ground, Image, Measure, Point, Rect, Scene, Text, Warning};
use mermarch_core::{Model, ROOT};
use std::collections::BTreeSet;

const LOGO: f64 = 36.0;
const WIDEST: f64 = 240.0;
/// Under the logo.
pub const GAP: f64 = 20.0;

/// The names of every icon, picture and logo a drawing may show, for a
/// renderer to look up before it's asked for their proportions.
pub fn pictures(m: &Model) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = m.ask.logo.iter().map(|l| l.0.clone()).collect();
    for i in m.walk(ROOT) {
        let e = &m[i];
        out.extend(e.picture.iter().filter(|_| e.is_leaf()).map(|p| p.0.clone()));
        out.extend(Some(vendor(e)).filter(|v| !v.is_empty() && has_icon(e)));
    }
    out
}

/// Fits a picture in a space without changing its shape.
pub fn within(ratio: f64, w: f64, h: f64) -> (f64, f64) {
    if w / h > ratio { (h * ratio, h) } else { (w, w / ratio) }
}

/// Puts the logo at the top left and moves the drawing down.
pub fn logo(s: &mut Scene, m: &Model, measure: Measure) {
    let Some((name, _)) = &m.ask.logo else { return };
    let Some(ratio) = measure.picture(name) else { return };
    let (w, h) = within(ratio, WIDEST, LOGO);
    shift(s, 0.0, h + GAP);
    s.height += h + GAP;
    s.width = s.width.max(w + 8.0);
    let alt = m.ask.alt.as_ref().map_or("", |a| &a.0).to_string();
    s.logo = Some(Image { rect: Rect { x: 4.0, y: 4.0, w, h }, name: name.clone(), alt });
}

/// Adds what the pictures show to the description.
pub fn describe(s: &mut Scene) {
    let all = s.logo.iter().chain(s.boxes.iter().filter_map(|b| b.picture.as_ref()));
    for alt in all.map(|i| i.alt.clone()).filter(|a| !a.is_empty()).collect::<Vec<_>>() {
        let gap = if s.description.is_empty() { "" } else { ". " };
        s.description += &format!("{gap}Picture: {alt}");
    }
}

/// Says which pictures a view has no room for.
pub fn left_out(s: &mut Scene, m: &Model, measure: Measure) {
    let mut out = s.boxes.iter().filter(|b| b.picture.is_none()).filter_map(|b| {
        let e = &m[m.find(&b.id)?];
        let (name, at) = e.picture.as_ref().filter(|_| e.is_leaf() && !e.paint.hides("picture"))?;
        measure.picture(name).map(|_| (&e.path, at))
    });
    if let Some((path, at)) = out.next() {
        let (view, more) = (m.ask.view.map_or("flow", |v| v.word()), out.count());
        let which = match more {
            0 => format!("the one on `{path}`"),
            1 => format!("those on `{path}` and 1 other element"),
            _ => format!("those on `{path}` and {more} other elements"),
        };
        let text = format!("`view {view}` has no room for pictures, so it leaves out {which}");
        s.warnings.push(Warning { at: at.clone(), text });
    }
}

/// Moves everything.
pub fn shift(s: &mut Scene, dx: f64, dy: f64) {
    let point = |p: &mut Point| (p.x, p.y) = (p.x + dx, p.y + dy);
    let rect = |r: &mut Rect| (r.x, r.y) = (r.x + dx, r.y + dy);
    let text = |t: &mut Text| (t.x, t.y) = (t.x + dx, t.y + dy);
    if dx != 0.0 && s.key_rule.is_some() {
        let [a, b] = s.key_sides.unwrap_or([4.0, s.width - 4.0]);
        s.key_sides = Some([a + dx, b + dx]);
    }
    s.logo.iter_mut().for_each(|l| rect(&mut l.rect));
    for g in &mut s.ground {
        match g {
            Ground::Band { rect: r, texts, .. } => {
                rect(r);
                texts.iter_mut().for_each(text);
            }
            Ground::Region { cells, coast, .. } => cells.iter_mut().chain(coast.iter_mut().flatten()).for_each(point),
            Ground::Title { text: t, .. } => text(t),
            Ground::Rules { lines } => lines.iter_mut().flatten().for_each(point),
        }
    }
    for b in &mut s.boxes {
        rect(&mut b.rect);
        b.stop.iter_mut().for_each(rect);
        b.doubt.iter_mut().chain(b.tone.iter_mut().map(|t| &mut t.1)).chain(b.rule.iter_mut().map(|r| &mut r.0)).for_each(point);
        b.icon.iter_mut().for_each(|i| (i.x, i.y) = (i.x + dx, i.y + dy));
        b.picture.iter_mut().map(|p| &mut p.rect).chain(&mut b.patches).for_each(rect);
        b.texts.iter_mut().for_each(text);
    }
    for r in &mut s.routes {
        r.points.iter_mut().chain(&mut r.doubt).chain(r.marks.iter_mut().map(|m| &mut m.0)).for_each(point);
        // Only level stretches hop, so these are positions along x.
        r.hops.iter_mut().for_each(|h| (h.from, h.to) = (h.from + dx, h.to + dx));
        if let Some(t) = &mut r.tag {
            rect(&mut t.rect);
            text(&mut t.text);
        }
    }
    s.key_rule.iter_mut().for_each(|y| *y += dy);
    for k in s.key.iter_mut().chain(&mut s.steps) {
        point(&mut k.centre);
        k.texts.iter_mut().for_each(text);
    }
    s.samples.iter_mut().map(|k| (&mut k.at, &mut k.text)).chain(s.swatches.iter_mut().map(|k| (&mut k.at, &mut k.text))).for_each(|(p, t)| {
        point(p);
        text(t);
    });
    s.sources.iter_mut().flat_map(|k| &mut k.texts).for_each(text);
}
