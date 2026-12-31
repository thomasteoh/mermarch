//! What goes on a card and where, shared by every view.

use crate::pictures::within;
use crate::scene::{self, *};
use crate::text::{fit, flat, one_line, widest, width, wrap, wrap_id};
use crate::{Measure, Style};
use mermarch_core::kinds::*;
use mermarch_core::{Element, Id, Model, Rich};

pub const PAD: f64 = 16.0; // inside a container
pub const TITLE_H: f64 = 17.0;
pub const DETAIL_H: f64 = 15.0;
pub const ROW_H: f64 = 16.0;
pub const ROW_GAP: f64 = 8.0;
pub const MIN_CARD: f64 = 128.0;
pub const MAX_ROW: f64 = 236.0;
pub const BADGE_R: f64 = 9.0;
/// Between a picture and the words under it.
const ART_GAP: f64 = 8.0;
/// A container's words stop here, so a long name can't stretch the drawing.
const MAX_HEAD: f64 = 320.0;
const MAX_HEAD_META: f64 = 240.0;

pub fn snap(v: f64) -> f64 {
    (v / 8.0).ceil() * 8.0
}

/// The room around the words on a card.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub pad: f64,
    pub top: f64,
    pub icon: f64,
    /// How wide the icon's slot is.
    pub wide: f64,
    pub gap: f64,
    /// Icon above centred words.
    pub tile: bool,
    /// No box, so what's spare goes under the words and the icon stays on top.
    pub bare: bool,
}

impl Frame {
    pub fn new(measure: Measure, e: &Element, small: bool) -> Self {
        let (mut pad, mut icon, mut gap) = if small { (8.0, 20.0, 7.0) } else { (12.0, 24.0, 10.0) };
        if small && e.paint.look == Look::Bar {
            pad += 2.0;
        }
        let bare = e.paint.look == Look::Icon;
        let tile = bare || e.paint.look == Look::Tile;
        if bare {
            (pad, icon, gap) = (4.0, icon + if small { 12.0 } else { 16.0 }, 4.0);
        } else if tile {
            (icon, gap) = (icon + 6.0, 6.0);
        }
        if !has_icon(e) {
            (icon, gap) = (0.0, 0.0);
        }
        // Words start below the rim of a cylinder.
        let top = pad + if e.paint.shape == Shape::Cylinder { 6.0 } else { 0.0 };
        Self { pad, top, icon, wide: slot(measure, e, icon), gap, tile, bare }
    }
    /// The width a card needs beside its words.
    pub fn beside(&self) -> f64 {
        2.0 * self.pad + if self.tile { 0.0 } else { self.wide + self.gap }
    }
}

/// The width of an icon's slot. A wide logo gets a wider one, up to four times
/// its height.
fn slot(measure: Measure, e: &Element, tall: f64) -> f64 {
    let name = vendor(e);
    let ratio = if name.is_empty() || tall == 0.0 { None } else { measure.picture(&name) };
    (ratio.unwrap_or(1.0).clamp(1.0, 4.0) * tall).round()
}

/// One line of a card's list.
pub struct Row {
    pub left: Rich,
    pub right: Rich,
    pub style: Style,
}

#[derive(Default)]
pub struct Card {
    pub w: f64,
    pub h: f64,
    pub rows: Vec<Row>,
    title: Vec<Rich>,
    meta: Vec<Rich>,
    detail: Vec<Rich>,
    head: f64,
    small: bool,
    frame: Frame,
    art: Option<Image>,
    /// The first line of each thing in the list, which can take several.
    first: Vec<usize>,
    /// Words were left out, from the end of the text or the middle of its ID.
    pub cut: Option<Cut>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    End,
    Middle,
}

impl Cut {
    pub fn warning(self, e: &Element) -> Warning {
        let text = match self {
            Cut::End => format!("the text on `{}` doesn't fit its card, so the end is left off", e.path),
            Cut::Middle => format!("the `meta` on `{}` doesn't fit its card, so the middle is left out", e.path),
        };
        Warning { at: e.at.clone(), text }
    }
}

pub fn has_icon(e: &Element) -> bool {
    !e.paint.hides("icon") && (!e.icon.is_empty() || !e.glyph().is_empty())
}

/// The columns or the formula a card shows.
pub fn list(m: &Model, n: &Element) -> Vec<Row> {
    let mut out = Vec::new();
    let all = m.ask.show.contains(&Show::Columns);
    if n.is_leaf() && (all || m.ask.show.contains(&Show::Keys)) {
        for f in &n.fields {
            if !all && !f.key && f.entity.is_empty() {
                continue;
            }
            let mut right = f.kind.split('(').next().unwrap_or("").to_string();
            if m.ask.path {
                // There, how a column is made says more than its unit or class.
                for word in [f.how.as_str(), if f.maybe { "perhaps" } else { "" }].into_iter().filter(|w| !w.is_empty()) {
                    right += if right.is_empty() { "" } else { ", " };
                    right += word;
                }
            } else if f.key {
                right += if right.is_empty() { "key" } else { ", key" };
            } else if !f.entity.is_empty() {
                right += &format!(" → {}", m.entity(&f.entity).map_or(f.entity.as_str(), |e| &e.label));
            } else if !f.unit.is_empty() {
                right += &format!(", {}", f.unit);
            }
            for c in f.classes.iter().filter(|_| !m.ask.path) {
                right += if right.is_empty() { "" } else { ", " };
                right += &c.class;
            }
            out.push(Row { left: f.name.as_str().into(), right: right.into(), style: if f.key { Style::Head } else { Style::Text } });
        }
    }
    if n.is_leaf() && !n.formula.is_empty() && m.ask.show.contains(&Show::Formulas) {
        out.push(Row { left: n.formula.as_str().into(), right: "".into(), style: Style::Mono });
        if !n.unit.is_empty() {
            out.push(Row { left: "Unit".into(), right: n.unit.as_str().into(), style: Style::Text });
        }
    }
    out
}

/// How wide a card has to be for its rows, or 0 without any.
pub fn list_width(m: &Model, measure: Measure, n: &Element, small: bool) -> f64 {
    let wide = list(m, n).iter().fold(0.0f64, |w, r| {
        let right = if r.right.is_empty() { 0.0 } else { 14.0 + width(measure, Style::Text, &r.right) };
        w.max((width(measure, r.style, &r.left) + right).min(MAX_ROW))
    });
    if wide > 0.0 { wide.ceil() + 2.0 * Frame::new(measure, n, small).pad } else { 0.0 }
}

/// The widest of a card's words, with the detail counted up to a limit.
pub fn words_width(measure: Measure, n: &Element, detail: f64) -> f64 {
    let mut w = width(measure, Style::Title, &n.label);
    if !n.paint.hides("meta") {
        w = w.max(measure.width(Style::Mono, &n.meta));
    }
    if !n.paint.hides("detail") {
        w = w.max(width(measure, Style::Text, &n.under()).min(detail));
    }
    w
}

impl Card {
    /// Wraps a card's words to a width and works out its height.
    pub fn new(m: &Model, measure: Measure, e: &Element, w: f64, small: bool) -> Self {
        let mut f = Frame::new(measure, e, small);
        // Words need their share of a narrow card.
        const LEAST: f64 = 72.0;
        if f.wide > f.icon {
            let need = words_width(measure, e, LEAST).min(LEAST);
            f.wide = f.wide.min((f.wide + w - f.beside() - need).max(f.icon));
        }
        let tw = w - f.beside();
        let mut ends = false;
        let mut lines = |style, s: &Rich, most, room| {
            let (l, c) = fit(measure, style, s, room, most);
            ends |= c;
            l
        };
        let title = lines(Style::Title, &e.label, 3, tw);
        let detail = if e.paint.hides("detail") { vec![] } else { lines(Style::Text, &e.under(), 4, tw) };
        let room = w - 2.0 * f.pad;
        let (mut rows, mut first) = (Vec::new(), Vec::new());
        for r in list(m, e) {
            first.push(rows.len());
            let left = lines(r.style, &r.left, 12, room);
            let beside = left.len() == 1 && width(measure, r.style, &left[0]) + 14.0 + width(measure, Style::Text, &r.right) <= room;
            rows.extend(left.into_iter().map(|l| Row { left: l, right: "".into(), style: r.style }));
            if !beside {
                rows.extend(lines(Style::Text, &r.right, 2, room).into_iter().map(|s| Row { left: "".into(), right: s, style: Style::Text }));
            } else if let Some(l) = rows.last_mut() {
                l.right = r.right;
            }
        }
        let (meta, middle) = if e.paint.hides("meta") { (vec![], false) } else { wrap_id(measure, Style::Mono, &e.meta, tw, 2) };
        let cut = if ends { Some(Cut::End) } else { middle.then_some(Cut::Middle) };
        let art = art(measure, e, w - 2.0 * f.pad, if small { 72.0 } else { 112.0 });
        let mut c = Card { w, title, meta, detail, rows, first, small, cut, frame: f, art, ..Card::default() };
        c.head = c.words();
        if f.tile {
            c.head += f.icon + f.gap;
        }
        c.head = c.head.max(f.icon);
        let mut h = c.head + f.top + f.pad;
        if !c.rows.is_empty() {
            h += 2.0 * ROW_GAP + c.rows.len() as f64 * ROW_H;
        }
        c.h = snap(h + c.art.as_ref().map_or(0.0, |a| a.rect.h + ART_GAP));
        c
    }

    /// How wide a bare icon is and where it ends, less a little so lines meet
    /// its side and not its corner.
    pub fn icon_end(&self) -> (f64, f64) {
        (self.frame.wide - 8.0, self.frame.top + self.frame.icon - 4.0)
    }

    /// How far down the middle of something in the list is, or of the title.
    pub fn row(&self, k: Option<usize>) -> f64 {
        let art = self.art.as_ref().map_or(0.0, |a| a.rect.h + ART_GAP);
        match k.and_then(|k| self.first.get(k)) {
            Some(&n) => art + self.frame.top + self.head + 2.0 * ROW_GAP + (n as f64 + 0.5) * ROW_H,
            None => art + self.frame.top + self.head / 2.0,
        }
    }

    /// Without a list or a picture, which make a card taller than the others.
    pub fn is_plain(&self) -> bool {
        self.rows.is_empty() && self.art.is_none()
    }

    fn words(&self) -> f64 {
        self.title.len() as f64 * TITLE_H + (self.meta.len() + self.detail.len()) as f64 * DETAIL_H
    }

    /// Places the words, icon and list inside `r`.
    pub fn draw(&self, e: &Element, r: Rect, depth: usize) -> scene::Box {
        let mut b = blank(e, r, depth);
        let f = self.frame;
        let mut r = r;
        if let Some(a) = &self.art {
            // The rest of the card carries on below the picture.
            let at = Rect { x: r.x + (r.w - a.rect.w) / 2.0, y: r.y + f.top, ..a.rect };
            b.picture = Some(Image { rect: at, ..a.clone() });
            (r.y, r.h) = (r.y + at.h + ART_GAP, r.h - at.h - ART_GAP);
        }
        let h = if self.rows.is_empty() { r.h } else { self.head + f.top + f.pad };
        let mut anchor = Anchor::Start;
        let mut x = r.x + f.pad;
        // A card can be taller than its words, to match its neighbours.
        let slack = (h - f.top - f.pad - self.head).max(0.0) / 2.0;
        let mut y = r.y + f.top + (h - f.top - f.pad - self.words()) / 2.0;
        if f.tile {
            y = r.y + f.top;
            if !f.bare {
                y += (h - f.top - f.pad - self.words() - f.icon - f.gap) / 2.0;
            }
            b.icon = icon(e, r.x + (r.w - f.wide) / 2.0, y, f.icon, f.wide);
            y += f.icon + f.gap;
            (x, anchor) = (r.x + r.w / 2.0, Anchor::Middle);
        } else if f.icon > 0.0 {
            let mut iy = r.y + f.top + (h - f.top - f.pad - f.icon) / 2.0;
            if self.words() > 32.0 && !self.small {
                // Beside a few lines, the icon goes with the first. Titles
                // stay level with a neighbour's that has a line more.
                if slack < DETAIL_H {
                    y = r.y + f.top;
                }
                iy = y;
            }
            b.icon = icon(e, x, iy, f.icon, f.wide);
            x += f.wide + f.gap;
        }
        for s in &self.title {
            b.texts.push(place(Style::Title, Ink::Ink, anchor, x, y + 13.0, s));
            y += TITLE_H;
        }
        for s in &self.meta {
            b.texts.push(place(Style::Mono, Ink::Muted, anchor, x, y + 11.0, s));
            y += DETAIL_H;
        }
        for s in &self.detail {
            b.texts.push(place(Style::Text, Ink::Muted, anchor, x, y + 11.5, s));
            y += DETAIL_H;
        }
        let fold = if e.paint.shape == Shape::Fold { 8.0 } else { 0.0 };
        b.tone = e.tone.map(|t| (t, Point { x: r.right() - f.pad - fold, y: r.y + f.pad.max(11.0) + f.top - f.pad }));
        if !self.rows.is_empty() {
            let mut y = r.y + f.top + self.head + ROW_GAP;
            b.rule = Some((Point { x: r.x + f.pad, y: y.round() + 0.5 }, r.w - 2.0 * f.pad));
            y += ROW_GAP;
            for row in &self.rows {
                if !row.left.is_empty() {
                    b.texts.push(place(row.style, Ink::Ink, Anchor::Start, r.x + f.pad, y + 11.5, &row.left));
                }
                if !row.right.is_empty() {
                    b.texts.push(place(Style::Text, Ink::Muted, Anchor::End, r.right() - f.pad, y + 11.5, &row.right));
                }
                y += ROW_H;
            }
        }
        if self.cut == Some(Cut::Middle) {
            // The whole ID is still there for a pointer.
            b.tip = if b.tip.is_empty() { e.meta.clone() } else { format!("{}\n{}", b.tip, e.meta) };
        }
        b
    }
}

/// The words at the top of a container. A long name takes two lines.
pub struct Header {
    title: Vec<Rich>,
    meta: String,
    detail: Rich,
    title_w: f64,
    meta_w: f64,
    detail_w: f64,
    /// How wide the icon's slot is, or 0 without one.
    icon: f64,
    pub cut: bool,
}

impl Header {
    pub fn new(measure: Measure, e: &Element) -> Self {
        let (title, mut cut) = fit(measure, Style::Head, &e.label, MAX_HEAD, 2);
        let meta = if e.paint.hides("meta") { String::new() } else { one_line(measure, Style::Mono, &e.meta, MAX_HEAD_META, true) };
        let mut detail = if e.paint.hides("detail") { Rich::default() } else { e.under() };
        // A container's detail has one line to itself, so breaks become spaces.
        if detail.contains('\n') || width(measure, Style::Text, &detail) > MAX_HEAD {
            let (lines, more) = fit(measure, Style::Text, &flat(&detail), MAX_HEAD, 1);
            cut |= more;
            detail = lines.into_iter().next().unwrap_or_default();
        }
        let (title_w, meta_w, detail_w) = (widest(measure, Style::Head, &title), measure.width(Style::Mono, &meta), width(measure, Style::Text, &detail));
        Self { title, meta, detail, title_w, meta_w, detail_w, icon: if has_icon(e) { slot(measure, e, 16.0) } else { 0.0 }, cut }
    }
    /// The height a second line of the name adds.
    pub fn extra(&self) -> f64 {
        self.title.len().saturating_sub(1) as f64 * TITLE_H
    }
    /// The narrowest container that holds the words on its top row.
    pub fn width(&self) -> f64 {
        let mut w = 2.0 * PAD + self.title_w;
        if self.icon > 0.0 {
            w += self.icon + 8.0;
        }
        if !self.meta.is_empty() {
            w += 12.0 + self.meta_w;
        }
        if !self.detail.is_empty() {
            w += 16.0 + self.detail_w;
        }
        snap(w)
    }
    pub fn draw(&self, e: &Element, r: Rect, depth: usize) -> scene::Box {
        let mut b = blank(e, r, depth);
        b.container = true;
        let (mut x, y) = (r.x + PAD, r.y + 24.5);
        let mut w = self.title_w;
        b.icon = icon(e, x, r.y + 12.0, 16.0, self.icon);
        if b.icon.is_some() {
            w += self.icon + 8.0;
            x += self.icon + 8.0;
        }
        for (i, s) in self.title.iter().enumerate() {
            b.texts.push(place(Style::Head, Ink::Ink, Anchor::Start, x, y + i as f64 * TITLE_H, s));
        }
        if !self.meta.is_empty() {
            w += 12.0 + self.meta_w;
            b.texts.push(place(Style::Mono, Ink::Muted, Anchor::Start, x + self.title_w + 12.0, y, &self.meta.as_str().into()));
            if self.meta != e.meta && b.tip.is_empty() {
                b.tip = e.meta.clone();
            }
        }
        b.patches.push(Rect { x: r.x + PAD - 4.0, y: r.y + 11.0, w: w + 8.0, h: 18.0 + self.extra() });
        if !self.detail.is_empty() {
            let right = r.right() - PAD;
            b.patches.push(Rect { x: right - self.detail_w - 4.0, y: r.y + 11.0, w: self.detail_w + 8.0, h: 18.0 });
            b.texts.push(place(Style::Text, Ink::Muted, Anchor::End, right, y, &self.detail));
        }
        b
    }
}

/// An element with nothing on it yet.
pub fn blank(e: &Element, rect: Rect, depth: usize) -> scene::Box {
    scene::Box {
        id: e.path.clone(),
        rect,
        container: false,
        depth,
        planned: e.status == Some(Status::Planned),
        tone: None,
        icon: None,
        picture: None,
        rule: None,
        patches: vec![],
        texts: vec![],
        tip: e.tip.to_string(),
        paint: e.paint.clone(),
        hex: None,
        stop: None,
        region: None,
        root: e.root,
        unconfirmed: false,
        faint: false,
        doubt: None,
    }
}

/// The picture across a card, as large as the card has room for.
fn art(measure: Measure, e: &Element, w: f64, tallest: f64) -> Option<Image> {
    let (name, _) = e.picture.as_ref()?;
    let (w, h) = within(measure.picture(name)?, w, tallest);
    let alt = e.alt.as_ref().map_or("", |a| &a.0).to_string();
    Some(Image { rect: Rect { x: 0.0, y: 0.0, w, h }, name: name.clone(), alt })
}

/// The name of an element's own icon, or of the one its kind has in a pack.
pub fn vendor(e: &Element) -> String {
    let usual = kind(&e.kind).map_or("", |k| k.vendor);
    match e.kind.split_once('.') {
        _ if e.icon.contains('/') => e.icon.clone(),
        Some((pack, _)) if e.icon.is_empty() && !usual.is_empty() => format!("{pack}/{usual}"),
        _ => String::new(),
    }
}

pub fn icon(e: &Element, x: f64, y: f64, size: f64, wide: f64) -> Option<Icon> {
    has_icon(e).then(|| {
        let glyph = if e.icon.is_empty() || e.icon.contains('/') { e.glyph().to_string() } else { e.icon.clone() };
        Icon { x, y, size, wide, glyph, vendor: vendor(e) }
    })
}

pub fn place(style: Style, ink: Ink, anchor: Anchor, x: f64, y: f64, s: &Rich) -> Text {
    Text { style, ink, anchor, x, y, turn: 0.0, text: s.plain.clone(), runs: s.runs.clone() }
}

/// Sizes the cards of a view that gives every card one width.
pub fn cards(m: &Model, measure: Measure, leaves: &[Id], w: f64, small: bool) -> Vec<Card> {
    leaves.iter().map(|&i| Card::new(m, measure, &m[i], w, small)).collect()
}

/// Wraps a heading to a width, for names above columns and territories.
pub fn heading(measure: Measure, style: Style, s: &str, w: f64, most: usize) -> Vec<Rich> {
    let mut lines = wrap(measure, style, &s.into(), w, most);
    if lines.len() > most {
        lines.truncate(most);
        if let Some(l) = lines.last_mut() {
            *l = one_line(measure, style, &format!("{l}…"), w, false).into();
        }
    }
    lines
}
