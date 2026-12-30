//! Moves the legend to the top or a side of a finished drawing, or takes it
//! out. Every view puts it underneath first.

use crate::pictures::shift;
use crate::{Measure, Point, Scene, Style, Text};
use mermarch_core::Model;
use mermarch_core::kinds::LegendAt;

const ROW: f64 = 22.0;
/// Between the drawing and a legend beside it.
const APART: f64 = 32.0;
/// From the start of a sample to its words.
const WORDS: f64 = 36.0;

pub fn place(s: &mut Scene, m: &Model, measure: Measure) {
    let side = m.ask.legend.unwrap_or(LegendAt::Bottom);
    if side == LegendAt::Bottom || s.samples.is_empty() && s.swatches.is_empty() {
        return;
    }
    lift(s);
    if side == LegendAt::None {
        s.samples.clear();
        s.swatches.clear();
        return;
    }
    let wide: Vec<f64> = s.samples.iter().map(|k| &k.text).chain(s.swatches.iter().map(|k| &k.text)).map(|t| WORDS + measure.width(Style::Small, &t.text)).collect();
    // Where each item starts, with the middle of its row.
    let spots: Vec<Point> = if side == LegendAt::Top {
        let most = s.width.max(420.0);
        let mut at = Point { x: 4.0, y: 14.0 };
        let mut out = Vec::new();
        for w in &wide {
            if at.x > 4.0 && at.x + w > most {
                at = Point { x: 4.0, y: at.y + ROW };
            }
            out.push(at);
            s.width = s.width.max(at.x + w + 4.0);
            at.x += w + 24.0;
        }
        let tall = at.y + 22.0;
        shift(s, 0.0, tall);
        s.height += tall;
        out
    } else {
        let column = wide.iter().fold(0.0f64, |a, b| a.max(*b));
        let (mut x, from) = (4.0, s.width);
        if side == LegendAt::Right {
            x = from + APART;
            s.key_sides = s.key_rule.map(|_| [4.0, from - 4.0]);
        } else {
            shift(s, column + APART, 0.0);
        }
        s.width = from + APART + column + 4.0;
        s.height = s.height.max(ROW * wide.len() as f64 + 8.0);
        (0..wide.len()).map(|i| Point { x, y: 14.0 + ROW * i as f64 }).collect()
    };
    let put = |t: &mut Text, p: &Point| (t.x, t.y) = (p.x + WORDS, p.y + 4.0);
    for (k, p) in s.samples.iter_mut().zip(&spots) {
        k.at = *p;
        put(&mut k.text, p);
    }
    for (k, p) in s.swatches.iter_mut().zip(&spots[s.samples.len()..]) {
        k.at = Point { x: p.x + 4.0, y: p.y - 6.0 };
        put(&mut k.text, p);
    }
}

/// Closes the gap that the legend leaves, and gives back the width it needed.
fn lift(s: &mut Scene) {
    let sources = std::mem::take(&mut s.sources);
    let top = crate::finish::under(s);
    s.sources = sources;
    let end = s.sources.first().and_then(|k| k.texts.first()).map_or(s.height, |t| t.y - 20.0);
    s.sources.iter_mut().flat_map(|k| &mut k.texts).for_each(|t| t.y -= end - top);
    s.height -= end - top;
    s.width = s.bare;
}
