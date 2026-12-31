use crate::colour::{contrast, mix};
use crate::fonts::{self, Faces, Used, setting};
use crate::glyphs::glyph;
use crate::pictures::{Held, Icons};
use base64::{Engine, prelude::BASE64_STANDARD};
use mermarch_core::kinds::{Dash, End, Line, Look, Shape, Status, Texture, Tone};
use mermarch_core::theme::Tint;
use mermarch_core::{Paint, Run, Theme};
use mermarch_layout::{Anchor, Fonts, Ground, Image, Ink, OTHERS, Part, Point, Rect, Route, Sample, Scene, Style, Text};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

const HOP: f64 = 5.0;
/// Lines wider than this stop short, and a bigger arrowhead covers the gap.
const BROAD: f64 = 2.5;
const HEAD_BACK: f64 = 8.0;
/// Nobody has confirmed it. A long dash and two dots, which no line style or
/// status uses.
const DOUBT: [f64; 6] = [9.0, 3.5, 1.5, 3.5, 1.5, 3.5];

/// Up to two decimals, with no trailing zeros. Going through a whole number
/// is much faster than formatting a float, and never prints `-0`.
pub(crate) struct N(pub f64);

impl std::fmt::Display for N {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let v = (self.0 * 100.0).round() as i64;
        let (sign, v) = (if v < 0 { "-" } else { "" }, v.unsigned_abs());
        match (v / 100, v % 100) {
            (a, 0) => write!(f, "{sign}{a}"),
            (a, b) if b % 10 == 0 => write!(f, "{sign}{a}.{}", b / 10),
            (a, b) => write!(f, "{sign}{a}.{b:02}"),
        }
    }
}

pub(crate) struct Esc<'a>(pub &'a str);

impl std::fmt::Display for Esc<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for c in self.0.chars() {
            match c {
                '&' => f.write_str("&amp;")?,
                '<' => f.write_str("&lt;")?,
                '>' => f.write_str("&gt;")?,
                '"' => f.write_str("&quot;")?,
                // XML can't hold these at all.
                '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {}
                c => f.write_char(c)?,
            }
        }
        Ok(())
    }
}

/// `write!` to a String can't fail.
macro_rules! w {
    ($out:expr, $($a:tt)*) => { let _ = write!($out, $($a)*); };
}

/// How a scene is drawn.
#[derive(Clone, Copy)]
pub struct Setup<'a> {
    pub theme: &'a Theme,
    pub faces: &'a Faces,
    pub icons: &'a dyn Icons,
    /// Goes before every id, so several drawings can share a page.
    pub prefix: &'a str,
    /// Embeds the fonts. Without them the page has to supply them.
    pub fonts: bool,
    /// For an interactive page, which has its own styles, legend, sources and
    /// tooltips. Lines carry what the page needs to redraw their hops.
    pub page: bool,
    /// How large it comes out in CSS pixels, when that isn't its own size.
    pub size: Option<(f64, f64)>,
}

impl<'a> Setup<'a> {
    pub fn new(theme: &'a Theme, faces: &'a Faces, icons: &'a dyn Icons) -> Self {
        Self { theme, faces, icons, prefix: "", fonts: true, page: false, size: None }
    }
}

/// Something a drawing went without.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Missing {
    /// The name of the picture, when that's what it is.
    pub picture: Option<String>,
    pub text: String,
    /// It's drawn all the same, but may not look as it should.
    pub shown: bool,
}

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

pub struct Drawn {
    pub svg: String,
    pub width: f64,
    pub height: f64,
    /// Pictures that weren't found, and characters no font has.
    pub missing: Vec<Missing>,
}

fn dashes(d: Dash) -> &'static str {
    match d {
        Dash::Solid => "",
        Dash::Dashed => r#" stroke-dasharray="6 4""#,
        Dash::Dotted => r#" stroke-dasharray="1.5 3.5" stroke-linecap="round""#,
        Dash::Long => r#" stroke-dasharray="12 5""#,
    }
}

/// The edge of a planned card.
const PLANNED: &str = r#" stroke-dasharray="5 4""#;

/// A planned line is two thin ones with a gap, as maps draw a road that isn't
/// built. Dashes still say which line style it is.
const GAP: f64 = 2.0;
/// A transit line that's planned.
const LAID: &str = r#" stroke-dasharray="9 8""#;

/// The edge of a planned station.
const LATER: &str = r#" stroke-dasharray="3 2""#;

/// How far apart the outsides of a planned line are.
fn rails(wide: f64) -> f64 {
    GAP + 2.0 * (wide * 0.7).clamp(1.1, 2.5)
}

/// Round dots would run together on a line this wide.
fn rail_dash(d: Dash) -> &'static str {
    if d == Dash::Dotted { r#" stroke-dasharray="2 3""# } else { dashes(d) }
}

/// The width of a line with everything that belongs to it, and the width its
/// arrowheads are drawn for. A planned line is wide but light.
fn whole_width(t: &Theme, r: &Route) -> (f64, f64) {
    let w = width(t, r.line, r.weight, r.share);
    if r.status == Some(Status::Planned) { (rails(w), rails(w) * 0.7) } else { (w, w) }
}

fn doubtful(wide: f64) -> String {
    let k = (wide / 2.0).max(1.0);
    format!(r#" stroke-dasharray="{}""#, DOUBT.map(|d| N(d * k).to_string()).join(" "))
}

/// The dash of a card's or container's edge.
fn rim(b: &mermarch_layout::Box, wide: f64) -> String {
    if b.unconfirmed {
        doubtful(wide)
    } else if b.planned && b.paint.dash == Dash::Solid {
        PLANNED.into()
    } else {
        dashes(b.paint.dash).into()
    }
}

/// Volumes use a square root, so a hundredfold difference stays on the page.
fn width(t: &Theme, l: Line, weight: u8, share: f64) -> f64 {
    const MOST: f64 = 5.0;
    let b = t.line(l).width;
    let w = if share > 0.0 {
        1.25 + (MOST - 1.25) * share.sqrt()
    } else {
        match weight {
            1 => (b * 0.6).max(0.75),
            3.. => b + (MOST - b) * (weight - 2) as f64 / 3.0,
            _ => return b,
        }
    };
    (w * 4.0).round() / 4.0
}

fn head_scale(w: f64) -> f64 {
    (w / 2.6).max(1.0)
}

fn marker_id(l: Line, e: End, w: f64) -> Option<String> {
    (e != End::None).then(|| {
        let id = format!("{}-{}", e.word(), l.name().to_lowercase());
        if w > BROAD { format!("{id}-{}", (w * 100.0) as u32) } else { id }
    })
}

fn marker(id: &str, e: End, colour: &str, paper: &str, w: f64) -> String {
    let solid = format!(r#"fill="{colour}""#);
    let hollow = format!(r#"fill="{paper}" stroke="{colour}" stroke-width="1.4" stroke-linejoin="round""#);
    let line = format!(r#"fill="none" stroke="{colour}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round""#);
    let body = match e {
        End::None => return String::new(),
        End::Arrow => format!(r#"<path d="M2 2L11 6L2 10Z" {solid}/>"#),
        End::Open => format!(r#"<path d="M4 1.5L11 6L4 10.5" {line}/>"#),
        End::Hollow => format!(r#"<path d="M2 2L11 6L2 10Z" {hollow}/>"#),
        End::Diamond => format!(r#"<path d="M0 6L5.5 2.5L11 6L5.5 9.5Z" {solid}/>"#),
        End::Circle => format!(r#"<circle cx="7.5" cy="6" r="3.5" {hollow}/>"#),
        End::Bar => format!(r#"<path d="M7 1.5V10.5" {line}/>"#),
        End::Many => format!(r#"<path d="M3 6L11 1.5M3 6L11 10.5" {line}/>"#),
    };
    let (size, tip) = if w > BROAD { (12.0 * head_scale(w), 11.0 - HEAD_BACK) } else { (12.0, 11.0) };
    let size = N(size);
    format!(
        r#"<marker id="{id}" viewBox="0 0 12 12" refX="{}" refY="6" markerWidth="{size}" markerHeight="{size}" markerUnits="userSpaceOnUse" orient="auto-start-reverse">{body}</marker>"#,
        N(tip)
    ) + "\n"
}

fn tone(t: Tone) -> &'static str {
    match t {
        Tone::Bronze => "#A8642A",
        Tone::Silver => "#8C98A4",
        Tone::Gold => "#C99A1B",
        Tone::Good => "#2E8555",
        Tone::Warn => "#C77700",
        Tone::Bad => "#C0362C",
    }
}

/// The path of a card's edge.
fn outline(shape: Shape, r: &Rect, radius: f64) -> String {
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    match shape {
        Shape::Cut => format!("M{} {}h{}l8 8v{}l-8 8h{}l-8 -8v{}Z", N(x + 8.0), N(y), N(w - 16.0), N(h - 16.0), N(16.0 - w), N(16.0 - h)),
        Shape::Fold => format!("M{} {}h{}l10 10v{}h{}Z", N(x), N(y), N(w - 10.0), N(h - 10.0), N(-w)),
        Shape::Cylinder => {
            let half = N(w / 2.0);
            format!("M{} {}a{half} 5 0 0 1 {} 0v{}a{half} 5 0 0 1 {} 0Z", N(x), N(y + 5.0), N(w), N(h - 10.0), N(-w))
        }
        Shape::Box | Shape::Round => {
            let k = corner(shape, r, radius);
            let n = N(k);
            format!(
                "M{} {}h{}a{n} {n} 0 0 1 {n} {n}v{}a{n} {n} 0 0 1 -{n} {n}h{}a{n} {n} 0 0 1 -{n} -{n}v{}a{n} {n} 0 0 1 {n} -{n}Z",
                N(x + k),
                N(y),
                N(w - 2.0 * k),
                N(h - 2.0 * k),
                N(2.0 * k - w),
                N(2.0 * k - h)
            )
        }
    }
}

fn corner(shape: Shape, r: &Rect, radius: f64) -> f64 {
    if shape == Shape::Round { 16.0f64.min(r.h / 2.0) } else { radius }
}

/// The fill's own see-through part. Words and edges stay solid.
fn clear(p: &Paint) -> String {
    if p.fill.is_empty() || p.opacity >= 1.0 || p.opacity <= 0.0 { String::new() } else { format!(r#" fill-opacity="{}""#, N(p.opacity)) }
}

/// The colour of a fold, a rim or a rule, visible on any fill.
fn seam(p: &Paint) -> &str {
    if !p.fill.is_empty() && contrast(&p.border, &p.fill) < 1.4 { &p.ink } else { &p.border }
}

/// Only web addresses become links, so nothing runs when one is followed.
fn web(link: &str) -> bool {
    let low = link.get(..8).unwrap_or(link).to_ascii_lowercase();
    low.starts_with("https://") || low.starts_with("http://")
}

/// Draws the scene as one SVG file.
pub fn svg(s: &Scene, o: &Setup) -> Drawn {
    let mut sheet = Sheet::new(o);
    let body = sheet.body(s);
    let title = if s.title.is_empty() { "Diagram" } else { &s.title };
    let height = if o.page { legend_top(s).unwrap_or(s.height) } else { s.height };
    let (wd, h) = (N(s.width), N(height));
    let (out_w, out_h) = o.size.map_or((N(s.width), N(height)), |z| (N(z.0), N(z.1)));
    let mut out = String::with_capacity(body.len() + 60_000);
    w!(out, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{out_w}" height="{out_h}" viewBox="0 0 {wd} {h}" role="img" aria-label="{}">"#, Esc(title));
    out.push('\n');
    if !o.page {
        w!(out, "<title>{}</title>\n<desc>{}</desc>\n<style>\n{}</style>\n", Esc(title), Esc(&s.description), sheet.style());
    }
    w!(out, "<defs>\n{}</defs>\n", sheet.defs());
    if !o.theme.clear || o.page {
        w!(out, "<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>\n", o.theme.paper);
    }
    out.push_str(&body);
    out.push_str("</svg>\n");
    Drawn { svg: out, width: s.width, height, missing: sheet.missing() }
}

/// Where the legend and the sources begin, below everything else.
fn legend_top(s: &Scene) -> Option<f64> {
    let samples = s.samples.iter().map(|k| k.at.y - if k.share > 0.0 { 14.0 } else { 18.0 });
    let swatches = s.swatches.iter().map(|k| k.at.y - 8.0);
    let sources = s.sources.iter().filter_map(|k| k.texts.first()).map(|t| t.y - 20.0);
    samples.chain(swatches).chain(sources).min_by(f64::total_cmp)
}

/// Dash, colour and width of a line style, for a page's own legend.
pub fn stroke(t: &Theme, l: Line) -> String {
    let k = t.line(l);
    format!(r#"fill="none" stroke="{}" stroke-width="{}"{}"#, k.colour, N(k.width), dashes(k.dash))
}

/// Draws scenes, or parts of them, and keeps track of the fonts, arrowheads,
/// textures and pictures they share. A page draws each card with this once.
pub struct Sheet<'a> {
    out: String,
    o: Setup<'a>,
    t: &'a Theme,
    used: Used,
    ends: BTreeSet<(Line, End, u32)>,
    textures: BTreeMap<String, String>,
    /// By name, and none when it can't be used.
    pictures: BTreeMap<String, Option<Shared>>,
    missing: BTreeSet<Missing>,
    /// The colour behind the words of each open container, by depth.
    behind: Vec<String>,
    /// It holds the title of a page.
    titled: bool,
}

/// A picture drawn once, 24 pixels tall, and reused by its id.
struct Shared {
    id: String,
    held: Arc<Held>,
}

impl Shared {
    /// Its place in `defs`, turned the way it was taken.
    fn define(&self) -> String {
        let h = &self.held;
        let (w, t) = (24.0 * h.ratio, 24.0);
        let (a, b) = if h.turn > 4 { (t, w) } else { (w, t) };
        let turn = match h.turn {
            2 => format!("-1 0 0 1 {} 0", N(w)),
            3 => format!("-1 0 0 -1 {} {}", N(w), N(t)),
            4 => format!("1 0 0 -1 0 {}", N(t)),
            5 => "0 1 1 0 0 0".into(),
            6 => format!("0 1 -1 0 {} 0", N(w)),
            7 => format!("0 -1 -1 0 {} {}", N(w), N(t)),
            8 => format!("0 -1 1 0 0 {}", N(t)),
            _ => String::new(),
        };
        let turn = if turn.is_empty() { turn } else { format!(r#" transform="matrix({turn})""#) };
        format!(r#"<image id="{}" width="{}" height="{}"{turn} href="{}"/>"#, self.id, N(a), N(b), h.data)
    }
}

impl<'a> Sheet<'a> {
    pub fn new(o: &Setup<'a>) -> Self {
        Self {
            out: String::new(),
            o: *o,
            t: o.theme,
            used: Used::default(),
            ends: BTreeSet::new(),
            textures: BTreeMap::new(),
            pictures: BTreeMap::new(),
            missing: BTreeSet::new(),
            behind: Vec::new(),
            titled: false,
        }
    }

    /// Everything inside the `<svg>` element but the paper, styles and what's
    /// in `defs`.
    pub fn body(&mut self, s: &Scene) -> String {
        self.out.reserve(4096 + s.boxes.len() * 900);
        self.draw(s);
        std::mem::take(&mut self.out)
    }

    /// Characters a page shows outside its drawings.
    pub fn also(&mut self, text: &str) {
        for s in [Style::Text, Style::Head, Style::Mono] {
            self.used.text(self.o.faces, s, text);
        }
    }

    /// Adds what another sheet used, for drawing on several threads.
    pub fn absorb(&mut self, o: Sheet) {
        self.used.add(&o.used);
        self.ends.extend(o.ends);
        self.textures.extend(o.textures);
        self.pictures.extend(o.pictures);
        self.missing.extend(o.missing);
    }

    /// Font files and type styles, for a `<style>` element.
    pub fn style(&self) -> String {
        let (f, mut out) = (self.o.faces, String::with_capacity(60_000));
        let files = f.files(&self.used);
        if self.o.fonts {
            for k in &files {
                let slant = if k.italic { "font-style:italic;" } else { "" };
                w!(out, "@font-face{{font-family:\"{}\";font-weight:{};{slant}src:url(data:font/ttf;base64,{})}}\n", k.family, k.weight, BASE64_STANDARD.encode(&k.data));
            }
        }
        let (sans, mono) = (f.sans(), f.mono_for(&self.used));
        for (k, st) in [("title", Style::Title), ("head", Style::Head), ("text", Style::Text), ("small", Style::Small), ("mono", Style::Mono), ("badge", Style::Badge)] {
            let (size, weight, code) = fonts::style(st);
            w!(out, ".{k}{{font-family:{};font-size:{}px;font-weight:{weight}}}\n", if code { &mono } else { &sans }, N(size));
        }
        if self.titled {
            let (size, weight, _) = fonts::style(Style::Page);
            w!(out, ".page{{font-family:{sans};font-size:{}px;font-weight:{weight}}}\n", N(size));
        }
        if self.used.slanted() {
            w!(out, ".slant{{font-family:{};font-style:italic;font-weight:400}}\n", f.italic());
        }
        if self.used.coded() {
            w!(out, ".code{{font-family:{mono};font-weight:400}}\n");
        }
        out
    }

    /// Arrowheads, textures and shared pictures, for a `<defs>` element.
    pub fn defs(&self) -> String {
        let (mut out, mut done) = (String::new(), BTreeSet::new());
        for &(l, e, w) in &self.ends {
            let w = w as f64 / 100.0;
            if let Some(id) = marker_id(l, e, w)
                && done.insert(id.clone())
            {
                out.push_str(&marker(&format!("{}{id}", self.o.prefix), e, &self.t.line(l).colour, &self.t.paper, w));
            }
        }
        self.textures.values().for_each(|d| out.push_str(d));
        for p in self.pictures.values().flatten() {
            out.push_str(&p.define());
            out.push('\n');
        }
        out
    }

    /// Pictures that weren't found, and characters no font has.
    pub fn missing(&self) -> Vec<Missing> {
        let known = self.o.faces.lost().map(|(n, why)| Missing { picture: Some(n.clone()), text: why.clone(), shown: false });
        let wordy = self.pictures.iter().filter(|p| p.1.as_ref().is_some_and(|p| p.held.words)).map(|(n, _)| {
            let text = format!("words in the picture `{n}` are missing from PNG and PDF, and SVG shows them in each reader's own fonts, so convert its text to outlines");
            Missing { picture: Some(n.clone()), text, shown: true }
        });
        let mut out: Vec<Missing> = self.missing.iter().cloned().chain(known).chain(wordy).collect::<BTreeSet<_>>().into_iter().collect();
        let lost = &self.used.lost;
        if !lost.is_empty() {
            const MOST: usize = 12;
            let names: Vec<String> = lost.iter().take(MOST).map(|c| if c.is_control() { format!("U+{:04X}", *c as u32) } else { format!("`{c}`") }).collect();
            let more = if lost.len() > MOST { format!(" and {} more", lost.len() - MOST) } else { String::new() };
            out.push(Missing { picture: None, text: format!("no font here has {}{more}, so they'll look different on each machine", names.join(", ")), shown: true });
        }
        out
    }

    /// How a planned element looks, for the legend.
    pub fn planned(&mut self, part: Part, c: Point) -> String {
        let before = std::mem::take(&mut self.out);
        self.later(part, c);
        std::mem::replace(&mut self.out, before)
    }

    fn later(&mut self, part: Part, c: Point) {
        let t = self.t;
        match part {
            Part::Place => self.dot(c, true),
            Part::Stop => {
                w!(self.out, r#"<circle cx="{}" cy="{}" r="5.5" fill="{}" stroke="{}" stroke-width="2.5"{LATER}/>"#, N(c.x), N(c.y), t.paper, t.ink);
                self.out.push('\n');
            }
            _ => {
                w!(self.out, r#"<rect x="{}" y="{}" width="24" height="14" rx="2" fill="{}" stroke="{}"{PLANNED}/>"#, N(c.x - 12.0), N(c.y - 7.0), t.card, t.border);
                self.out.push('\n');
            }
        }
    }

    /// The style's legend swatch, 20 by 13 pixels.
    pub fn swatch(&mut self, p: &Paint, at: Point) -> String {
        let before = std::mem::take(&mut self.out);
        self.sample_of(p, at);
        std::mem::replace(&mut self.out, before)
    }

    /// How the legend shows a line that isn't there yet, or isn't confirmed.
    pub fn status(&mut self, status: Status, at: Point) -> String {
        let text = Text { style: Style::Small, ink: Ink::Muted, anchor: Anchor::Start, x: 0.0, y: 0.0, text: String::new(), runs: vec![], turn: 0.0 };
        let before = std::mem::take(&mut self.out);
        self.sample(&Sample { status: Some(status), at, line: Line::Request, share: 0.0, text, part: Part::Whole });
        std::mem::replace(&mut self.out, before)
    }

    /// One line of a legend, for a view that has its own.
    pub fn explain(&mut self, k: &Sample) -> String {
        let before = std::mem::take(&mut self.out);
        self.sample(k);
        std::mem::replace(&mut self.out, before)
    }

    /// The logo in a space this high, and how wide it is.
    pub fn logo(&mut self, name: &str, high: f64) -> Option<(f64, String)> {
        let wide = |c: &Self| (high * c.pictures.get(name)?.as_ref()?.held.ratio).min(high * 8.0).into();
        let before = std::mem::take(&mut self.out);
        self.show(name, &Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });
        self.out.clear();
        let w: Option<f64> = wide(self);
        self.show(name, &Rect { x: 0.0, y: 0.0, w: w.unwrap_or(1.0), h: high });
        Some((w?, std::mem::replace(&mut self.out, before)))
    }

    fn draw(&mut self, s: &Scene) {
        let (o, t) = (self.o, self.t);
        if let Some(l) = &s.logo {
            self.image(l);
        }
        self.ground(&s.ground);
        let backs = self.backs(s);
        for (b, back) in s.boxes.iter().zip(&backs) {
            if b.container {
                self.open(&b.id, &b.tip);
                self.container(b);
                self.out.push_str("</g>\n");
            } else if let Some(r) = b.hex {
                self.open(&b.id, &b.tip);
                let points: Vec<String> = hexagon(centre(&b.rect), r).iter().map(|q| format!("{},{}", N(q.x), N(q.y))).collect();
                w!(self.out, r#"<polygon class="face" points="{}" fill="{}" stroke="{}" stroke-width="1.5"/>"#, points.join(" "), back, t.paper);
                self.out.push_str("\n</g>\n");
            }
        }
        for g in &s.ground {
            let Ground::Region { index, coast, .. } = g else { continue };
            let mut d = String::with_capacity(coast.len() * 32);
            for [a, b] in coast {
                w!(d, "M{} {}L{} {}", N(a.x), N(a.y), N(b.x), N(b.y));
            }
            w!(self.out, r#"<path class="coast" d="{d}" fill="none" stroke="{}" stroke-width="2.2" stroke-linecap="round"/>"#, self.region(*index).ink);
            self.out.push('\n');
        }
        let uprights = if o.page { Uprights::new(&s.routes) } else { Uprights::default() };
        // Faded lines go first, so they never cover one that matters.
        for pale in [true, false] {
            for (i, r) in s.routes.iter().enumerate().filter(|(_, r)| r.faint == pale) {
                self.fade(pale);
                self.route(r, i, &uprights);
                self.unfade(pale);
            }
        }
        for r in s.routes.iter().filter(|r| !r.marks.is_empty()) {
            self.fade(r.faint);
            for (p, turn) in &r.marks {
                self.line(r, "ln");
                w!(
                    self.out,
                    r#"<path transform="translate({} {}) rotate({})" d="M-4 -4.5L4 0L-4 4.5Z" fill="{}"/></g>"#,
                    N(p.x),
                    N(p.y),
                    N(*turn),
                    if r.track.is_some() { &t.ink } else { &t.line(r.line).colour }
                );
                self.out.push('\n');
            }
            self.unfade(r.faint);
        }
        for (b, back) in s.boxes.iter().zip(&backs) {
            self.fade(b.faint);
            self.open(&b.id, &b.tip);
            if b.hex.is_some() {
                self.town(b, back);
            } else if let Some(r) = b.stop {
                self.station(b, &r);
            } else {
                self.words(b, back, &s.sources);
            }
            if let Some(p) = b.doubt {
                self.query(p);
            }
            self.out.push_str("</g>\n");
            self.unfade(b.faint);
        }
        let floor = Floors::new(s, &backs);
        for r in s.routes.iter().filter(|r| r.tag.is_some() || r.doubt.is_some()) {
            self.fade(r.faint);
            if let Some(l) = &r.tag {
                self.line(r, "ln tag");
                if l.number.is_some() {
                    self.badge(Point { x: l.text.x, y: l.rect.y + l.rect.h / 2.0 });
                } else {
                    let fill = l.on.map_or(&t.paper, |d| floor.under(&l.rect, d).unwrap_or(&t.surfaces[d % 2]));
                    w!(self.out, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="4" fill="{fill}"/>"#, N(l.rect.x), N(l.rect.y), N(l.rect.w), N(l.rect.h));
                }
                self.texts(std::slice::from_ref(&l.text), &s.sources);
                self.out.push_str("</g>\n");
            }
            if let Some(p) = r.doubt {
                self.line(r, "ln tag");
                self.query(p);
                self.out.push_str("</g>\n");
            }
            self.unfade(r.faint);
        }
        for k in &s.steps {
            self.badge(k.centre);
            self.texts(&k.texts, &[]);
        }
        if let Some(y) = s.key_rule {
            let [a, b] = s.key_sides.unwrap_or([4.0, s.width - 4.0]);
            w!(self.out, r#"<path d="M{} {}H{}" stroke="{}"/>"#, N(a), N(y), N(b), t.border);
            self.out.push('\n');
        }
        for k in &s.key {
            self.badge(k.centre);
            self.texts(&k.texts, &s.sources);
        }
        for r in s.routes.iter().filter(|r| !r.curved && r.mark.is_none() && r.track.is_none()) {
            let w = (whole_width(t, r).1 * 100.0) as u32;
            self.ends.extend([(r.line, r.head, w), (r.line, r.tail, w)]);
        }
        if !o.page {
            self.legend(s);
        }
        if let Some(p) = &s.page {
            self.sheet(p);
        }
    }

    /// The words and the edge of a page.
    fn sheet(&mut self, p: &mermarch_layout::Sheet) {
        let (t, f) = (self.t, &self.t.frame);
        if let Some(r) = &p.border {
            // All of the line is inside the edge.
            let (w, colour) = (f.width, if f.border.is_empty() { &t.border } else { &f.border });
            w!(
                self.out,
                r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="{colour}" stroke-width="{}"/>"#,
                N(r.x + w / 2.0),
                N(r.y + w / 2.0),
                N(r.w - w),
                N(r.h - w),
                N(f.radius),
                N(w)
            );
            self.out.push('\n');
        }
        if let Some([a, b]) = p.rule {
            w!(self.out, r#"<path d="M{} {}H{}" stroke="{}"/>"#, N(a.x), N(a.y), N(b.x), t.border);
            self.out.push('\n');
        }
        self.titled |= p.texts.iter().any(|t| t.style == Style::Page);
        self.texts(&p.texts, &[]);
    }

    /// A line of a legend, 28 pixels long, with its words.
    fn sample(&mut self, k: &Sample) {
        let t = self.t;
        let wide = width(t, k.line, 0, k.share);
        let unsure = k.status == Some(Status::Unconfirmed);
        match k.part {
            Part::Card | Part::Place | Part::Stop => {
                self.later(k.part, Point { x: k.at.x + 14.0, y: k.at.y });
                self.texts(std::slice::from_ref(&k.text), &[]);
                return;
            }
            Part::Mark => {
                self.mark(k.line, Point { x: k.at.x + 22.0, y: k.at.y }, 5.0, k.status == Some(Status::Planned));
                self.texts(std::slice::from_ref(&k.text), &[]);
                return;
            }
            Part::Track(i) => {
                self.track(&format!("M{} {}h28", N(k.at.x), N(k.at.y)), i, if k.status == Some(Status::Planned) { LAID } else { "" });
                self.texts(std::slice::from_ref(&k.text), &[]);
                return;
            }
            Part::Whole | Part::End(_) => {}
        }
        if k.status == Some(Status::Planned) {
            let (x, y, wide) = (N(k.at.x), N(k.at.y), N(rails(wide)));
            w!(
                self.out,
                r#"<path d="M{x} {y}h28" fill="none" stroke="{}" stroke-width="{wide}"/><path d="M{x} {y}h28" fill="none" stroke="{}" stroke-width="{GAP}"/>"#,
                t.line(k.line).colour,
                t.paper
            );
            self.out.push('\n');
            self.texts(std::slice::from_ref(&k.text), &[]);
            return;
        }
        let end = if let Part::End(e) = k.part { e } else { k.line.head() };
        let dash = if unsure { doubtful(wide) } else { dashes(t.line(k.line).dash).into() };
        w!(self.out, r#"<path d="M{} {}h28" fill="none" stroke="{}" stroke-width="{}"{dash}"#, N(k.at.x), N(k.at.y), t.line(k.line).colour, N(wide));
        if k.share == 0.0
            && !unsure
            && let Some(id) = marker_id(k.line, end, 0.0)
        {
            w!(self.out, r#" marker-end="url(#{}{id})""#, self.o.prefix);
            self.ends.insert((k.line, end, 0));
        }
        self.out.push_str("/>\n");
        if unsure {
            self.query(Point { x: k.at.x + 14.0, y: k.at.y });
        }
        self.texts(std::slice::from_ref(&k.text), &[]);
    }

    fn legend(&mut self, s: &Scene) {
        let t = self.t;
        s.samples.iter().for_each(|k| self.sample(k));
        for k in &s.swatches {
            self.sample_of(&k.paint, k.at);
            self.texts(std::slice::from_ref(&k.text), &[]);
        }
        for k in &s.sources {
            let Some((last, rest)) = k.texts.split_last().filter(|_| web(&k.link)) else {
                self.texts(&k.texts, &[]);
                continue;
            };
            self.texts(rest, &[]);
            self.link(&k.link, last, |c| c.words_in(std::slice::from_ref(last), &t.line(Line::Data).colour, &t.line(Line::Data).colour));
        }
    }

    /// A link the whole height of its words. The PDF takes its links from the
    /// same rectangle.
    fn link(&mut self, link: &str, words: &Text, draw: impl FnOnce(&mut Self)) {
        let r = self.extent(words);
        self.anchor(link, &r, &words.text);
        draw(self);
        self.out.push_str("</a>\n");
    }

    fn anchor(&mut self, link: &str, r: &Rect, label: &str) {
        w!(
            self.out,
            r#"<a href="{}" target="_blank" rel="noopener" aria-label="{}"><rect x="{}" y="{}" width="{}" height="{}" fill="none" pointer-events="all"/>"#,
            Esc(link),
            Esc(label),
            N(r.x),
            N(r.y),
            N(r.w),
            N(r.h)
        );
    }

    fn extent(&self, t: &Text) -> Rect {
        let f = self.o.faces;
        let w = if t.runs.is_empty() { f.width(t.style, &t.text) } else { t.runs.iter().map(|r| f.run(t.style, r)).sum() };
        let size = fonts::style(t.style).0;
        let x = match t.anchor {
            Anchor::Start => t.x,
            Anchor::Middle => t.x - w / 2.0,
            Anchor::End => t.x - w,
        };
        Rect { x, y: t.y - size, w, h: size * 1.3 }
    }

    fn sample_of(&mut self, p: &Paint, at: Point) {
        let (x, y) = (N(at.x), N(at.y));
        if p.look == Look::Bar {
            w!(self.out, r#"<path d="M{x} {y}h20v13h-20Z" fill="{}" stroke="{}"/><path d="M{x} {y}h4v13h-4Z" fill="{}"/>"#, p.fill, p.border, p.accent);
        } else {
            let shape = if p.shape == Shape::Cylinder { p.shape } else { Shape::Box };
            let fill = if p.fill.is_empty() { "none" } else { &p.fill };
            let line = if matches!(p.look, Look::Plain | Look::Icon) { "none" } else { &p.border };
            let path = outline(shape, &Rect { x: at.x, y: at.y, w: 20.0, h: 13.0 }, 2.0);
            w!(self.out, r#"<path d="{path}" fill="{fill}" stroke="{line}"{}{}/>"#, dashes(p.dash), clear(p));
        }
        self.out.push('\n');
        if let Some(u) = self.texture(p) {
            w!(self.out, r#"<path d="M{x} {y}h20v13h-20Z" fill="{u}"/>"#);
            self.out.push('\n');
        }
    }

    fn open(&mut self, id: &str, tip: &str) {
        w!(self.out, r#"<g class="el" data-id="{}">"#, Esc(id));
        if !tip.is_empty() && !self.o.page {
            w!(self.out, "<title>{}</title>", Esc(tip));
        }
        self.out.push('\n');
    }
    fn line(&mut self, r: &Route, class: &str) {
        w!(self.out, r#"<g class="{class}" data-line="{}" data-from="{}" data-to="{}">"#, r.line.name(), Esc(&r.from), Esc(&r.to));
    }

    /// The colour behind the words of each container or place. One that lets
    /// what's behind show through is worked out from there. Containers come
    /// before what they hold.
    fn backs(&mut self, s: &Scene) -> Vec<String> {
        let t = self.t;
        self.behind.clear();
        s.boxes
            .iter()
            .map(|b| {
                if b.hex.is_some() {
                    return self.region(b.region.unwrap_or(0)).fill.clone();
                }
                if !b.container {
                    return String::new();
                }
                self.behind.truncate(b.depth);
                let p = &b.paint;
                let fill = match p.fill.as_str() {
                    "" => t.surfaces[b.depth % 2].clone(),
                    f if p.opacity < 1.0 => mix(self.behind.last().unwrap_or(&t.paper), f, p.opacity),
                    f => f.into(),
                };
                self.behind.push(fill.clone());
                fill
            })
            .collect()
    }

    fn region(&self, i: usize) -> &'a Tint {
        static PLAIN: std::sync::LazyLock<Tint> = std::sync::LazyLock::new(|| Tint { fill: "#E9EDF1".into(), ink: "#566472".into() });
        match self.t.regions.len() {
            0 => &PLAIN,
            n => &self.t.regions[i % n],
        }
    }

    /// What lies behind everything else.
    fn ground(&mut self, ground: &[Ground]) {
        let t = self.t;
        let map = ground.iter().any(|g| matches!(g, Ground::Region { .. }));
        let mut first = true;
        for g in ground {
            match g {
                Ground::Band { rect: q, layer, texts } => {
                    let tint = t.bands.get(layer);
                    if layer.is_empty() {
                        w!(
                            self.out,
                            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}" stroke="{}"/>"#,
                            N(q.x + 0.5),
                            N(q.y + 0.5),
                            N(q.w - 1.0),
                            N(q.h - 1.0),
                            N(t.radius * 4.0 / 3.0),
                            t.surfaces[0],
                            t.border
                        );
                        self.out.push('\n');
                    } else if !map {
                        w!(self.out, r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#, N(q.x), N(q.y), N(q.w), N(q.h), tint.map_or(&t.surfaces[0], |t| &t.fill));
                        self.out.push('\n');
                    } else if !first {
                        // Land lies across the layers, so only a line parts them.
                        w!(self.out, r#"<path d="M{} {}H{}" stroke="{}" stroke-dasharray="2 5"/>"#, N(texts.first().map_or(q.x, |t| t.x)), N(q.y), N(q.w - 8.0), t.border);
                        self.out.push('\n');
                    }
                    first = false;
                    self.words_in(texts, tint.map_or(&t.ink, |t| &t.ink), &t.muted);
                }
                Ground::Title { text, region } => {
                    let ink = region.map(|i| &self.region(i).ink);
                    self.words_in(std::slice::from_ref(text), ink.unwrap_or(&t.ink), ink.unwrap_or(&t.muted));
                }
                Ground::Rules { lines } => {
                    let mut d = String::with_capacity(lines.len() * 24);
                    for [a, b] in lines {
                        w!(d, "M{} {}L{} {}", N(a.x), N(a.y), N(b.x), N(b.y));
                    }
                    w!(self.out, r#"<path d="{d}" fill="none" stroke="{}" stroke-width="0.75"/>"#, t.border);
                    self.out.push('\n');
                }
                Ground::Region { .. } => {}
            }
        }
    }

    fn container(&mut self, b: &mermarch_layout::Box) {
        let p = &b.paint;
        let fill = if p.fill.is_empty() { &self.t.surfaces[b.depth % 2] } else { &p.fill };
        let r = Rect { x: b.rect.x + 0.5, y: b.rect.y + 0.5, w: b.rect.w - 1.0, h: b.rect.h - 1.0 };
        let round = self.t.radius * 4.0 / 3.0;
        self.rect(&r, round, fill, if b.unconfirmed { &p.muted } else { &p.border }, &(rim(b, 1.0) + &clear(p)));
        if let Some(u) = self.texture(p) {
            w!(self.out, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{u}" pointer-events="none"/>"#, N(r.x), N(r.y), N(r.w), N(r.h), N(round));
            self.out.push('\n');
        }
    }

    fn rect(&mut self, r: &Rect, round: f64, fill: &str, line: &str, extra: &str) {
        w!(self.out, r#"<rect class="face" x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{fill}" stroke="{line}"{extra}/>"#, N(r.x), N(r.y), N(r.w), N(r.h), N(round));
        self.out.push('\n');
    }

    /// The card itself, without its words.
    /// Starts a group for what's off the trace being followed.
    fn fade(&mut self, faint: bool) {
        if faint {
            self.out.push_str("<g opacity=\"0.35\">");
        }
    }
    fn unfade(&mut self, faint: bool) {
        if faint {
            self.out.push_str("</g>\n");
        }
    }

    fn card(&mut self, b: &mermarch_layout::Box) {
        let (t, p, q) = (self.t, &b.paint, &b.rect);
        let fill = if p.fill.is_empty() { "none" } else { &p.fill };
        let (line, wide) = match p.look {
            _ if b.root => (t.ink.as_str(), 2.5),
            _ if b.unconfirmed => (p.muted.as_str(), 1.25), // a pale edge would lose its dots
            Look::Plain | Look::Icon => ("none", 1.0),
            Look::Outline => (p.border.as_str(), 1.5),
            _ => (p.border.as_str(), 1.0),
        };
        let mut extra = if b.root && !b.unconfirmed { String::new() } else { rim(b, wide) };
        if fill == "none" {
            extra += r#" pointer-events="all""#;
        }
        extra += &clear(p);
        if wide != 1.0 {
            w!(extra, r#" stroke-width="{}""#, N(wide));
        }
        // A line down its middle keeps every edge inside the card's own room.
        let r = Rect { x: q.x + 0.5, y: q.y + 0.5, w: q.w - 1.0, h: q.h - 1.0 };
        let texture = self.texture(p);
        if matches!(p.shape, Shape::Box | Shape::Round) {
            self.rect(&r, corner(p.shape, &r, t.radius), fill, line, &extra);
        } else {
            w!(self.out, r#"<path d="{}" class="face" fill="{fill}" stroke="{line}"{extra}/>"#, outline(p.shape, &r, t.radius));
            self.out.push('\n');
        }
        if let Some(u) = texture {
            w!(self.out, r#"<path d="{}" fill="{u}" pointer-events="none"/>"#, outline(p.shape, &r, t.radius));
            self.out.push('\n');
        }
        if p.look == Look::Bar {
            if matches!(p.shape, Shape::Box | Shape::Fold) {
                let k = if p.shape == Shape::Fold { 0.0 } else { t.radius.min(q.h / 2.0) };
                let (a, e) = (k.max(4.0), k.max(0.01));
                w!(
                    self.out,
                    r#"<path d="M{} {}a{} {} 0 0 0 {} {}v{}a{} {} 0 0 0 {} {}Z" fill="{}"/>"#,
                    N(q.x + a),
                    N(q.y),
                    N(a),
                    N(e),
                    N(-a),
                    N(k),
                    N(q.h - 2.0 * k),
                    N(a),
                    N(e),
                    N(a),
                    N(k),
                    p.accent
                );
            } else {
                // A stripe down the straight part of the side.
                w!(self.out, r#"<path d="M{} {}v{}" stroke="{}" stroke-width="4" stroke-linecap="round"/>"#, N(q.x + 5.0), N(q.y + 13.0), N((q.h - 26.0).max(0.0)), p.accent);
            }
            self.out.push('\n');
        }
        match p.shape {
            Shape::Cylinder => {
                w!(self.out, r#"<path d="M{} {}a{} 5 0 0 0 {} 0" fill="none" stroke="{}"/>"#, N(q.x + 0.5), N(q.y + 5.5), N(q.w / 2.0 - 0.5), N(q.w - 1.0), seam(p));
                self.out.push('\n');
            }
            Shape::Fold => {
                w!(self.out, r#"<path d="M{} {}v10h10" fill="none" stroke="{}"/>"#, N(q.right() - 10.5), N(q.y + 0.5), seam(p));
                self.out.push('\n');
            }
            _ => {}
        }
    }

    /// A card, or the words of a container, which sit above the lines.
    fn words(&mut self, b: &mermarch_layout::Box, back: &str, sources: &[mermarch_layout::Source]) {
        let p = &b.paint;
        if !b.container {
            self.card(b);
        }
        let behind = if b.container { back } else { &p.fill };
        for q in b.patches.iter().filter(|_| !behind.is_empty()) {
            w!(self.out, r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{behind}"/>"#, N(q.x), N(q.y), N(q.w), N(q.h));
            self.out.push('\n');
        }
        if let Some(i) = &b.picture {
            self.image(i);
        }
        if let Some(i) = &b.icon {
            self.icon(i, &p.glyph);
        }
        if let Some((k, at)) = b.tone {
            let ring = if !p.fill.is_empty() && contrast(tone(k), &p.fill) < 2.0 { format!(r#" stroke="{}""#, p.ink) } else { String::new() };
            w!(self.out, r#"<circle cx="{}" cy="{}" r="4" fill="{}"{ring}/>"#, N(at.x), N(at.y), tone(k));
        }
        if let Some((q, long)) = b.rule {
            w!(self.out, r#"<path d="M{} {}h{}" stroke="{}"/>"#, N(q.x), N(q.y), N(long), seam(p));
        }
        self.words_in(&b.texts, &p.ink, &p.muted);
        self.cited(&b.texts, sources);
    }

    /// A place on the map, with its name above the dot. A pale outline keeps
    /// the name clear of the lines behind it.
    fn town(&mut self, b: &mermarch_layout::Box, land: &str) {
        let t = self.t;
        for x in &b.texts {
            let words = if x.runs.is_empty() { x.text.clone() } else { x.runs.iter().map(|r| r.text.as_str()).collect() };
            w!(
                self.out,
                r#"<text class="small halo" x="{}" y="{}" text-anchor="middle" stroke="{land}" stroke-width="3.5" stroke-linejoin="round" aria-hidden="true">{}</text>"#,
                N(x.x),
                N(x.y),
                Esc(&words)
            );
            self.out.push('\n');
        }
        if let Some(i) = &b.icon {
            // Lines pass behind the icon, as they do behind the name.
            w!(self.out, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="3" fill="{land}"/>"#, N(i.x - 2.0), N(i.y - 2.0), N(i.wide + 4.0), N(i.size + 4.0));
            self.icon(i, &t.ink);
        }
        self.words_in(&b.texts, &t.ink, &t.muted);
        let c = centre(&b.rect);
        self.dot(Point { x: c.x, y: c.y + 14.0 }, b.planned);
    }

    fn dot(&mut self, c: Point, planned: bool) {
        let t = self.t;
        let (fill, line) = if planned { (&t.paper, &t.ink) } else { (&t.ink, &t.paper) };
        w!(
            self.out,
            r#"<circle class="dot" cx="{}" cy="{}" r="4.5" fill="{fill}" stroke="{line}" stroke-width="1.5"{}/>"#,
            N(c.x),
            N(c.y),
            if planned { r#" stroke-dasharray="2.5 1.5""# } else { "" }
        );
        self.out.push('\n');
    }

    /// A station on a transit map, with its name beside it.
    fn station(&mut self, b: &mermarch_layout::Box, r: &Rect) {
        let t = self.t;
        self.words_in(&b.texts, &t.ink, &t.muted);
        let dash = if b.planned { LATER } else { "" };
        w!(
            self.out,
            r#"<rect class="face" x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}" stroke="{}" stroke-width="2.5"{dash}/>"#,
            N(r.x),
            N(r.y),
            N(r.w),
            N(r.h),
            N(r.w.min(r.h) / 2.0),
            t.paper,
            t.ink
        );
        if let Some((k, at)) = b.tone {
            w!(self.out, r#"<circle cx="{}" cy="{}" r="3" fill="{}"/>"#, N(at.x), N(at.y), tone(k));
        }
        self.out.push('\n');
    }

    /// The mark for a line in a matrix. Each style has a shape as well as a
    /// colour, and a planned one is hollow.
    fn mark(&mut self, l: Line, p: Point, r: f64, planned: bool) {
        let colour = &self.t.line(l).colour;
        let fill = if planned { &self.t.paper } else { colour };
        let d = match l {
            Line::Request => format!("M{} {}h{r}v{r}h-{r}Z", N(p.x - r * 0.85), N(p.y - r * 0.85), r = N(r * 1.7)),
            Line::Data => format!("M{} {}a{r} {r} 0 1 0 {} 0a{r} {r} 0 1 0 -{} 0Z", N(p.x - r), N(p.y), N(2.0 * r), N(2.0 * r), r = N(r)),
            Line::Access => {
                let k = r * 1.2;
                format!("M{} {}l{k} {k}l-{k} {k}l-{k} -{k}Z", N(p.x), N(p.y - k), k = N(k))
            }
            Line::Operations => format!("M{} {}l{} {}h-{}Z", N(p.x), N(p.y - r * 1.1), N(r * 1.1), N(r * 2.0), N(r * 2.2)),
        };
        w!(self.out, r#"<path d="{d}" fill="{fill}" stroke="{colour}" stroke-width="1.2" stroke-linejoin="round"/>"#);
        self.out.push('\n');
    }

    /// A coloured line on a transit map. When the theme's colours run out they
    /// start again with a pale stripe down the middle.
    fn track(&mut self, d: &str, index: usize, extra: &str) {
        let (t, n) = (self.t, self.t.regions.len().max(1));
        let ink = if index == OTHERS { &t.muted } else { &self.region(index).ink };
        w!(self.out, r#"<path d="{d}" fill="none" stroke="{ink}" stroke-width="5" stroke-linecap="round"{extra}/>"#);
        if index != OTHERS && index / n % 2 == 1 {
            w!(self.out, r#"<path d="{d}" fill="none" stroke="{}" stroke-width="1.75"/>"#, t.paper);
        }
        self.out.push('\n');
    }

    fn texts(&mut self, texts: &[Text], sources: &[mermarch_layout::Source]) {
        let t = self.t;
        self.words_in(texts, &t.ink, &t.muted);
        self.cited(texts, sources);
    }

    fn words_in(&mut self, texts: &[Text], ink: &str, muted: &str) {
        for t in texts {
            let class = match t.style {
                Style::Page => "page",
                Style::Title => "title",
                Style::Head => "head",
                Style::Text => "text",
                Style::Small => "small",
                Style::Mono => "mono",
                Style::Badge => "badge",
            };
            let ink = match t.ink {
                Ink::Ink => ink,
                Ink::Muted => muted,
                Ink::Badge => &self.t.on_badge,
            };
            let (mut x, mut anchor) = (t.x, t.anchor);
            if !t.runs.is_empty() {
                (x, anchor) = (self.extent(t).x, Anchor::Start);
            }
            let anchor = match anchor {
                Anchor::Start => "",
                Anchor::Middle => r#" text-anchor="middle""#,
                Anchor::End => r#" text-anchor="end""#,
            };
            w!(self.out, r#"<text class="{class}" x="{}" y="{}" fill="{ink}"{anchor}"#, N(x), N(t.y));
            if t.turn != 0.0 {
                w!(self.out, r#" transform="rotate({} {} {})""#, N(t.turn), N(t.x), N(t.y));
            }
            if t.runs.is_empty() {
                self.used.text(self.o.faces, t.style, &t.text);
                w!(self.out, ">{}</text>", Esc(&t.text));
            } else {
                self.out.push_str(r#" xml:space="preserve">"#);
                self.runs(t.style, &t.runs, x);
                self.out.push_str("</text>");
            }
            self.out.push('\n');
        }
    }

    /// Every stretch says where it starts. It keeps to the place it was measured
    /// for, and the PNG converter otherwise sets some of them in the wrong font.
    fn runs(&mut self, style: Style, runs: &[Run], mut x: f64) {
        let usual = fonts::style(style).0;
        let (mut level, mut noted) = (0.0, false);
        for r in runs {
            let k = setting(style, r);
            self.used.set(self.o.faces, k.slot, &r.text);
            w!(self.out, r#"<tspan x="{}""#, N(x));
            x += self.o.faces.run(style, r);
            if r.code {
                self.used.code();
                self.out.push_str(r#" class="code""#);
            } else if r.bold {
                self.out.push_str(r#" font-weight="600""#);
            } else if r.italic {
                self.used.slant();
                self.out.push_str(r#" class="slant""#);
            }
            if k.size != usual {
                w!(self.out, r#" style="font-size:{}px""#, N(k.size));
            }
            if k.down != level {
                w!(self.out, r#" dy="{}""#, N(k.down - level));
                level = k.down;
            }
            // Two letters side by side would read as one.
            let comma = if noted && r.cite.is_some() { "," } else { "" };
            if !comma.is_empty() {
                self.used.set(self.o.faces, k.slot, comma);
                x += self.o.faces.run(style, &Run { text: comma.into(), ..r.clone() });
            }
            w!(self.out, ">{comma}{}</tspan>", Esc(&r.text));
            noted = r.cite.is_some();
        }
    }

    /// Puts a link over each citation letter whose source has an address.
    fn cited(&mut self, texts: &[Text], sources: &[mermarch_layout::Source]) {
        if self.o.page || sources.is_empty() {
            return;
        }
        for t in texts.iter().filter(|t| t.runs.iter().any(|r| r.cite.is_some())) {
            let mut all = self.extent(t);
            for r in &t.runs {
                let w = self.o.faces.run(t.style, r);
                let link = r.cite.as_ref().and_then(|c| sources.iter().find(|s| s.key == *c)).map(|s| &s.link);
                if let Some(link) = link.filter(|l| web(l)) {
                    // Larger than the letter, which is a hard thing to hit.
                    self.anchor(link, &Rect { x: all.x - 2.0, y: all.y - 3.0, w: w + 4.0, h: all.h }, &format!("Source {}", r.text));
                    self.out.push_str("</a>\n");
                }
                all.x += w;
            }
        }
    }

    fn badge(&mut self, p: Point) {
        w!(self.out, r#"<circle cx="{}" cy="{}" r="9" fill="{}" stroke="{}" stroke-width="1.5"/>"#, N(p.x), N(p.y), self.t.badge, self.t.paper);
    }

    /// Marks what nobody has confirmed. Hollow, so it isn't taken for a step.
    fn query(&mut self, p: Point) {
        let t = self.t;
        self.used.text(self.o.faces, Style::Badge, "?");
        w!(
            self.out,
            r#"<circle cx="{}" cy="{}" r="7" fill="{}" stroke="{}" stroke-width="1.25"/><text class="badge" x="{}" y="{}" fill="{}" text-anchor="middle">?</text>"#,
            N(p.x),
            N(p.y),
            t.paper,
            t.ink,
            N(p.x),
            N(p.y + 3.8),
            t.ink
        );
        self.out.push('\n');
    }

    /// A small tile, repeated over the fill. Each pairing of texture and
    /// colour is stored once.
    fn texture(&mut self, p: &Paint) -> Option<String> {
        let line = format!(r#"stroke="{}" stroke-width="1""#, p.mark);
        let body = match p.texture {
            _ if p.mark.is_empty() => return None,
            Texture::None => return None,
            Texture::Hatch => format!(r#"<path d="M-1 1L1 -1M0 7L7 0M6 8L8 6" {line}/>"#),
            Texture::Crosshatch => format!(r#"<path d="M-1 1L1 -1M0 7L7 0M6 8L8 6M-1 6L1 8M0 0L7 7M6 -1L8 1" {line}/>"#),
            Texture::Lines => format!(r#"<path d="M0 3.5H7" {line}/>"#),
            Texture::Dots => format!(r#"<circle cx="3.5" cy="3.5" r="1.1" fill="{}"/>"#, p.mark),
        };
        let id = format!("{}{}-{}", self.o.prefix, p.texture.word(), p.mark.trim_start_matches('#'));
        let url = format!("url(#{id})");
        self.textures.entry(id).or_insert_with_key(|id| format!(r#"<pattern id="{id}" width="7" height="7" patternUnits="userSpaceOnUse">{body}</pattern>"#) + "\n");
        Some(url)
    }

    fn icon(&mut self, i: &mermarch_layout::Icon, colour: &str) {
        if !i.vendor.is_empty() && self.show(&i.vendor, &Rect { x: i.x, y: i.y, w: i.wide, h: i.size }) {
            return;
        }
        w!(
            self.out,
            r#"<g transform="translate({} {}) scale({})" fill="none" stroke="{colour}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{}</g>"#,
            N(i.x),
            N(i.y),
            N(i.size / 24.0),
            glyph(&i.glyph)
        );
        self.out.push('\n');
    }

    /// A logo, or the picture on a card.
    fn image(&mut self, i: &Image) {
        if i.alt.is_empty() {
            self.show(&i.name, &i.rect);
            return;
        }
        w!(self.out, r#"<g role="img" aria-label="{}">"#, Esc(&i.alt));
        self.show(&i.name, &i.rect);
        self.out.push_str("</g>\n");
    }

    /// Draws a picture in the middle of a space, in its own proportions. False
    /// when there's no such picture.
    fn show(&mut self, name: &str, r: &Rect) -> bool {
        if !self.pictures.contains_key(name) {
            let found = self.picture(name);
            self.pictures.insert(name.into(), found);
        }
        let Some(Some(p)) = self.pictures.get(name) else { return false };
        let wide = 24.0 * p.held.ratio;
        let k = (r.w / wide).min(r.h / 24.0);
        // Four places, as a picture can be fifty times the size of its unit.
        let scale = (k * 10_000.0).round() / 10_000.0;
        w!(self.out, r##"<use href="#{}" transform="translate({} {}) scale({scale})"/>"##, p.id, N(r.x + (r.w - wide * k) / 2.0), N(r.y + (r.h - 24.0 * k) / 2.0));
        self.out.push('\n');
        true
    }

    fn picture(&mut self, name: &str) -> Option<Shared> {
        let looked;
        let found = match self.o.faces.picture(name) {
            Some(p) => p,
            None => {
                looked = fonts::find(name, self.o.icons);
                &looked
            }
        };
        match found {
            Ok(held) => {
                // Every name gets an id of its own, whatever is in it.
                let id: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_string() } else { format!("_{:x}_", c as u32) }).collect();
                Some(Shared { id: format!("{}icon-{id}", self.o.prefix), held: held.clone() })
            }
            Err(why) => {
                self.missing.insert(Missing { picture: Some(name.into()), text: why.clone(), shown: false });
                None
            }
        }
    }

    fn route(&mut self, r: &Route, index: usize, uprights: &Uprights) {
        let (t, prefix) = (self.t, self.o.prefix);
        if let (Some(size), [p, ..]) = (r.mark, &r.points[..]) {
            self.line(r, "ln");
            if !r.tip.is_empty() && !self.o.page {
                w!(self.out, "<title>{}</title>", Esc(&r.tip));
            }
            self.mark(r.line, *p, size, r.status == Some(Status::Planned));
            self.out.push_str("</g>\n");
            return;
        }
        if r.points.len() < 2 {
            return;
        }
        let (wide, tip) = whole_width(t, r);
        let planned = r.status == Some(Status::Planned);
        let mut p = r.points.clone();
        // The map has no room for arrowheads, so marks show the way instead.
        if tip > BROAD && !r.curved && r.track.is_none() {
            let mut pull = |a: usize, b: usize| {
                let (dx, dy) = (p[b].x - p[a].x, p[b].y - p[a].y);
                let long = dx.hypot(dy);
                let by = (HEAD_BACK * head_scale(tip)).min(long - 1.0);
                if by > 0.0 {
                    p[a] = Point { x: p[a].x + dx / long * by, y: p[a].y + dy / long * by };
                }
            };
            let n = r.points.len();
            if r.head != End::None {
                pull(n - 1, n - 2);
            }
            if r.tail != End::None {
                pull(0, 1);
            }
        }
        let mut d = format!("M{} {}", N(p[0].x), N(p[0].y));
        let tagged = if let (true, [_, h, z]) = (r.curved, &p[..]) {
            w!(d, "Q{} {} {} {}", N(h.x), N(h.y), N(z.x), N(z.y));
            None
        } else {
            square(&mut d, r, &p, self.o.page.then_some((uprights, index)))
        };
        self.out.push_str(r#"<g class="ln""#);
        w!(self.out, r#" data-line="{}" data-from="{}" data-to="{}""#, r.line.name(), Esc(&r.from), Esc(&r.to));
        if self.o.page && r.head == End::None && r.tail == End::None {
            self.out.push_str(r#" data-way="none""#);
        } else if self.o.page && r.both {
            self.out.push_str(r#" data-way="both""#);
        }
        self.out.push('>');
        if !r.tip.is_empty() && !self.o.page {
            w!(self.out, "<title>{}</title>", Esc(&r.tip));
        }
        if let Some(i) = r.track {
            let dash = match r.status {
                Some(Status::Unconfirmed) => doubtful(5.0),
                Some(Status::Planned) => LAID.into(),
                _ => String::new(),
            };
            self.track(&d, i, &dash);
            self.out.push_str("</g>\n");
            return;
        }
        self.out.push_str("<path");
        if let Some(tagged) = tagged {
            w!(self.out, r#" data-d="{tagged}""#);
        }
        let dash = match r.status {
            Some(Status::Unconfirmed) => doubtful(wide),
            Some(Status::Planned) => rail_dash(t.line(r.line).dash).into(),
            _ => dashes(t.line(r.line).dash).into(),
        };
        w!(self.out, r#" d="{d}" fill="none" stroke="{}" stroke-width="{}"{dash}"#, t.line(r.line).colour, N(wide));
        if planned {
            w!(self.out, r#"/><path d="{d}" fill="none" stroke="{}" stroke-width="{}""#, t.paper, N(GAP));
        }
        for (at, e) in [("end", r.head), ("start", r.tail)] {
            if let Some(id) = marker_id(r.line, e, tip).filter(|_| !r.curved) {
                w!(self.out, r#" marker-{at}="url(#{prefix}{id})""#);
            }
        }
        self.out.push_str("/></g>\n");
    }
}

/// Writes a line of square turns with its hops. For a page it returns the same
/// path again with each hop as `{Data,Request:...}`, naming what's under it.
fn square(d: &mut String, r: &Route, p: &[Point], page: Option<(&Uprights, usize)>) -> Option<String> {
    let mut tagged: Option<String> = page.map(|_| d.clone());
    let mut hopped = false;
    let mut start = d.len();
    for i in 1..p.len() {
        let (a, b) = (p[i - 1], p[i]);
        let back = b.x < a.x;
        let (dir, sweep) = if back { (-1.0, 0) } else { (1.0, 1) };
        let mut over: Vec<_> = r.hops.iter().filter(|h| h.segment == i - 1).collect();
        if back {
            over.reverse();
        }
        for h in over {
            // No room for a hop beside a wide arrowhead.
            if (i == 1 || i == p.len() - 1) && (h.from - HOP < a.x.min(b.x) || h.to + HOP > a.x.max(b.x)) {
                continue;
            }
            let (x, y) = if back { (h.to, h.from) } else { (h.from, h.to) };
            let from = d.len();
            w!(d, "L{} {}A5 5 0 0 {sweep} {} {}L{} {}A5 5 0 0 {sweep} {} {}", N(x - dir * HOP), N(a.y), N(x), N(a.y - HOP), N(y), N(a.y - HOP), N(y + dir * HOP), N(a.y));
            if let (Some(tagged), Some((up, index))) = (&mut tagged, page) {
                w!(tagged, "{}{{{}:{}}}", &d[start..from], up.under(index, a.y, h.from, h.to), &d[from..]);
                start = d.len();
                hopped = true;
            }
        }
        let Some(&e) = p.get(i + 1) else {
            w!(d, "L{} {}", N(b.x), N(b.y));
            break;
        };
        let (la, le) = ((b.x - a.x).hypot(b.y - a.y), (e.x - b.x).hypot(e.y - b.y));
        let mut q = (la / 2.0).min(le / 2.0).min(if r.track.is_some() { 12.0 } else { 6.0 });
        // A hop close to the corner leaves less room to turn.
        for h in r.hops.iter().filter(|h| h.segment == i - 1 || h.segment == i) {
            q = q.min(((b.x - h.from).abs().min((b.x - h.to).abs()) - HOP).max(0.0));
        }
        if q == 0.0 {
            w!(d, "L{} {}", N(b.x), N(b.y));
            continue;
        }
        w!(d, "L{} {}Q{} {} {} {}", N(b.x - (b.x - a.x) / la * q), N(b.y - (b.y - a.y) / la * q), N(b.x), N(b.y), N(b.x + (e.x - b.x) / le * q), N(b.y + (e.y - b.y) / le * q));
    }
    tagged.filter(|_| hopped).map(|t| t + &d[start..])
}

/// Upright stretches of line by position, to name what a hop goes over.
#[derive(Default)]
struct Uprights(Vec<(f64, f64, f64, usize, Line)>);

impl Uprights {
    fn new(routes: &[Route]) -> Self {
        let mut all = Vec::new();
        for (i, r) in routes.iter().enumerate().filter(|r| !r.1.curved) {
            for s in r.points.windows(2).filter(|s| (s[0].x - s[1].x).abs() <= 0.5) {
                all.push((s[0].x, s[0].y.min(s[1].y), s[0].y.max(s[1].y), i, r.line));
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self(all)
    }
    fn under(&self, own: usize, y: f64, from: f64, to: f64) -> String {
        let at = self.0.partition_point(|u| u.0 < from - 0.01);
        let hit = self.0[at..].iter().take_while(|u| u.0 <= to + 0.01).filter(|u| u.3 != own && u.1 < y - 2.0 && u.2 > y + 2.0);
        hit.map(|u| u.4.name()).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(",")
    }
}

/// Containers with a colour of their own, to match the patch behind a label.
/// Containers of one depth never overlap, so the nearest to the left is
/// nearly always the one.
struct Floors<'a>(Vec<Vec<(&'a Rect, &'a String)>>);

impl<'a> Floors<'a> {
    fn new(s: &'a Scene, backs: &'a [String]) -> Self {
        let mut by: Vec<Vec<_>> = Vec::new();
        for (b, back) in s.boxes.iter().zip(backs).filter(|b| b.0.container && !b.0.paint.fill.is_empty()) {
            by.resize(by.len().max(b.depth + 1), Vec::new());
            by[b.depth].push((&b.rect, back));
        }
        by.iter_mut().for_each(|d| d.sort_by(|a, b| a.0.x.total_cmp(&b.0.x)));
        Self(by)
    }
    fn under(&self, r: &Rect, depth: usize) -> Option<&'a String> {
        let d = self.0.get(depth)?;
        d[..d.partition_point(|b| b.0.x <= r.x)].iter().rev().find(|b| b.0.holds(r)).map(|b| b.1)
    }
}

fn centre(r: &Rect) -> Point {
    Point { x: r.x + r.w / 2.0, y: r.y + r.h / 2.0 }
}

fn hexagon(c: Point, r: f64) -> [Point; 6] {
    // Half the square root of three. Written out, so every platform agrees.
    const SIDE: f64 = 0.866_025_403_784_438_6;
    [(0.0, -1.0), (SIDE, -0.5), (SIDE, 0.5), (0.0, 1.0), (-SIDE, 0.5), (-SIDE, -0.5)].map(|(x, y)| Point { x: c.x + r * x, y: c.y + r * y })
}
