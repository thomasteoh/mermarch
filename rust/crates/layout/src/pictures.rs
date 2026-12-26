//! Which pictures a drawing needs, and room for a logo above it.

use crate::card::{has_icon, vendor};
use crate::{Ground, Image, Measure, Rect, Scene, Warning};
use mermarch_core::{Model, ROOT};
use std::collections::BTreeSet;

const LOGO: f64 = 36.0;
const WIDEST: f64 = 240.0;
const GAP: f64 = 20.0;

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
    lower(s, h + GAP);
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

/// Moves everything down.
fn lower(s: &mut Scene, by: f64) {
    for g in &mut s.ground {
        match g {
            Ground::Band { rect, texts, .. } => {
                rect.y += by;
                texts.iter_mut().for_each(|t| t.y += by);
            }
            Ground::Region { cells, coast, .. } => cells.iter_mut().chain(coast.iter_mut().flatten()).for_each(|p| p.y += by),
            Ground::Title { text, .. } => text.y += by,
            Ground::Rules { lines } => lines.iter_mut().flatten().for_each(|p| p.y += by),
        }
    }
    for b in &mut s.boxes {
        b.rect.y += by;
        b.stop.iter_mut().for_each(|r| r.y += by);
        b.doubt.iter_mut().chain(b.tone.iter_mut().map(|t| &mut t.1)).chain(b.rule.iter_mut().map(|r| &mut r.0)).for_each(|p| p.y += by);
        b.icon.iter_mut().for_each(|i| i.y += by);
        b.picture.iter_mut().map(|p| &mut p.rect).chain(&mut b.patches).for_each(|r| r.y += by);
        b.texts.iter_mut().for_each(|t| t.y += by);
    }
    for r in &mut s.routes {
        r.points.iter_mut().chain(&mut r.doubt).chain(r.marks.iter_mut().map(|m| &mut m.0)).for_each(|p| p.y += by);
        if let Some(t) = &mut r.tag {
            t.rect.y += by;
            t.text.y += by;
        }
    }
    s.key_rule.iter_mut().for_each(|y| *y += by);
    for k in s.key.iter_mut().chain(&mut s.steps) {
        k.centre.y += by;
        k.texts.iter_mut().for_each(|t| t.y += by);
    }
    s.samples.iter_mut().map(|k| (&mut k.at, &mut k.text)).chain(s.swatches.iter_mut().map(|k| (&mut k.at, &mut k.text))).for_each(|(p, t)| {
        p.y += by;
        t.y += by;
    });
    s.sources.iter_mut().flat_map(|k| &mut k.texts).for_each(|t| t.y += by);
    s.height += by;
}
