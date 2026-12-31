//! Turns a drawing into a page that stands alone: its title, caption, footer,
//! edge and exact proportions.

use crate::card::place;
use crate::pictures::{GAP, shift};
use crate::text::wrap;
use crate::{Anchor, Ink, Measure, Point, Rect, Scene, Sheet, Style, Text};
use mermarch_core::{Model, Rich};

/// What a page has round the drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Page {
    /// The title, caption and footer.
    pub words: bool,
    pub border: bool,
    /// Between the edge and what's inside it.
    pub margin: f64,
    pub sides: Option<Sides>,
}

/// The proportions of a page, in any unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sides {
    pub wide: f64,
    pub high: f64,
    /// Kept clear all round, for a printer.
    pub edge: f64,
    /// Whether it can lie on its side, if the drawing comes out larger.
    pub turns: bool,
}

/// Words are never wrapped tighter than this, however small the drawing.
const LEAST: f64 = 480.0;

struct Words<'a> {
    title: &'a str,
    caption: &'a str,
    footer: String,
    /// Room taken by a logo beside the title.
    logo: f64,
}

/// The words set to a width, with the room they take.
struct Set {
    title: Vec<Rich>,
    caption: Vec<Rich>,
    footer: Vec<Rich>,
    head: f64,
    foot: f64,
}

impl Words<'_> {
    fn set(&self, measure: Measure, wide: f64, tall: f64) -> Set {
        let lines = |style, s: &str, w: f64| if s.trim().is_empty() { vec![] } else { wrap(measure, style, &s.into(), w, 40) };
        let title = lines(Style::Page, self.title, wide - self.logo);
        let caption = lines(Style::Text, self.caption, wide);
        let footer = lines(Style::Small, &self.footer, wide);
        let above = (title.len() as f64 * 26.0).max(tall);
        let rows = |n: usize, before: f64, row: f64| if n == 0 { 0.0 } else { before + n as f64 * row };
        Set { head: if above > 0.0 { above + 16.0 } else { 0.0 }, foot: rows(caption.len(), 14.0, 17.0) + rows(footer.len(), 24.0, 16.0), title, caption, footer }
    }
}

/// The page starts at the top left corner, and the drawing is centred in what
/// the words leave.
pub fn page(s: &mut Scene, m: &Model, measure: Measure, p: &Page) {
    let mut say = Words { title: "", caption: "", footer: String::new(), logo: 0.0 };
    let mut tall = 0.0;
    if p.words {
        (say.title, say.caption, say.footer) = (&m.ask.title, &m.ask.caption, m.ask.footer.join(" \u{b7} "));
        if let Some(l) = s.logo.as_ref().filter(|_| !say.title.trim().is_empty()) {
            // It moves up beside the title.
            (say.logo, tall) = (l.rect.w + 24.0, l.rect.h);
            let up = l.rect.h + GAP;
            shift(s, 0.0, -up);
            s.height -= up;
        }
    }
    let whole = |style, t: &str| measure.width(style, t);
    let words = (whole(Style::Page, say.title) + say.logo).max(whole(Style::Text, say.caption)).max(whole(Style::Small, &say.footer));
    let wide = s.width.max(words.ceil().min(LEAST));
    let mut set = say.set(measure, wide, tall);
    let (mut w, mut h) = (wide + 2.0 * p.margin, set.head + s.height + set.foot + 2.0 * p.margin);
    let mut edge = 0.0;
    if let Some(sides) = p.sides {
        // How much of the drawing goes in one unit of the page.
        let need = |a: f64, b: f64| (w / (a - 2.0 * sides.edge)).max(h / (b - 2.0 * sides.edge));
        let (mut a, mut b) = (sides.wide, sides.high);
        if sides.turns && need(b, a) < need(a, b) {
            (a, b) = (b, a);
        }
        let k = need(a, b);
        edge = sides.edge * k;
        (w, h) = (a * k - 2.0 * edge, b * k - 2.0 * edge);
        // More width can only need fewer lines.
        set = say.set(measure, w - 2.0 * p.margin, tall);
    }
    let (left, top) = (edge + p.margin, edge + p.margin);
    let (right, bottom) = (edge + w - p.margin, edge + h - p.margin);
    let logo = s.logo.take_if(|_| say.logo > 0.0);
    let dy = top + set.head + ((bottom - top - set.head - set.foot - s.height) / 2.0).max(0.0);
    shift(s, left + ((right - left - s.width) / 2.0).max(0.0), dy);
    if let Some(mut l) = logo {
        (l.rect.x, l.rect.y) = (right - l.rect.w, top);
        s.logo = Some(l);
    }
    let mut texts: Vec<Text> = Vec::new();
    let mut put = |style, ink, y: f64, row: f64, lines: &[Rich]| texts.extend(lines.iter().enumerate().map(|(i, l)| place(style, ink, Anchor::Start, left, y + i as f64 * row, l)));
    put(Style::Page, Ink::Ink, top + 19.0, 26.0, &set.title);
    let small = bottom - (set.footer.len() as f64 - 1.0) * 16.0 - 3.0;
    put(Style::Small, Ink::Muted, small, 16.0, &set.footer);
    let above = if set.footer.is_empty() { bottom } else { bottom - 24.0 - set.footer.len() as f64 * 16.0 };
    put(Style::Text, Ink::Ink, above - (set.caption.len() as f64 - 1.0) * 17.0 - 4.0, 17.0, &set.caption);
    let rule = (!set.footer.is_empty()).then(|| [left, right].map(|x| Point { x, y: small - 22.0 }));
    (s.width, s.height) = (w + 2.0 * edge, h + 2.0 * edge);
    s.page = Some(Sheet { border: p.border.then_some(Rect { x: edge, y: edge, w, h }), rule, texts });
}
