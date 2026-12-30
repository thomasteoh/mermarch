//! The bundled fonts and a theme's own. They're measured here and cut down to
//! the characters a drawing uses.

use crate::pictures::{Held, Icons, Picture, hold};
use crate::subset::{subset, unkerned};
use mermarch_core::{Model, Run, Theme};
use mermarch_layout::{Fonts, Style};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};
use ttf_parser::Face;

pub const SANS: &[u8] = include_bytes!("../fonts/source-sans-3-greek-regular.ttf");
pub const SEMI: &[u8] = include_bytes!("../fonts/source-sans-3-greek-600.ttf");
pub const MONO: &[u8] = include_bytes!("../fonts/jetbrains-mono-v24-latin-regular.ttf");
pub const ITALIC: &[u8] = include_bytes!("../fonts/source-sans-3-greek-italic.ttf");

const SANS_NAME: &str = "Mermarch Sans";
const MONO_NAME: &str = "Mermarch Mono";
const ITALIC_NAME: &str = "Mermarch Italic";

const REGULAR: usize = 0;
const BOLD: usize = 1;
const CODE: usize = 2;
const SLANT: usize = 3;
/// A theme's own fonts follow the four bundled ones.
const OWN: usize = 4;

const CODE_SIZE: f64 = 0.88;
const RAISED_SIZE: f64 = 0.72;

/// Size, weight and family for each text style.
pub fn style(s: Style) -> (f64, u16, bool) {
    match s {
        Style::Page => (20.0, 600, false),
        Style::Title => (14.0, 600, false),
        Style::Head => (13.0, 600, false),
        Style::Text => (12.0, 400, false),
        Style::Small => (11.5, 400, false),
        Style::Mono => (10.0, 400, true),
        Style::Badge => (11.0, 600, false),
    }
}

fn slot(s: Style) -> usize {
    match style(s) {
        (_, _, true) => CODE,
        (_, 600, _) => BOLD,
        _ => REGULAR,
    }
}

/// How a styled stretch is set: which font, how large, and how far down.
pub(crate) struct Setting {
    pub slot: usize,
    pub size: f64,
    pub down: f64,
}

pub(crate) fn setting(s: Style, r: &Run) -> Setting {
    let mut size = style(s).0;
    let slot = if r.code {
        size *= CODE_SIZE;
        CODE
    } else if r.bold {
        BOLD
    } else if r.italic {
        SLANT
    } else {
        slot(s)
    };
    let mut down = 0.0;
    if r.raise > 0 || r.cite.is_some() {
        (down, size) = (-0.36 * size, size * RAISED_SIZE);
    } else if r.raise < 0 {
        (down, size) = (0.18 * size, size * RAISED_SIZE);
    }
    Setting { slot, size, down }
}

#[derive(Clone)]
enum Data {
    Bundled(&'static [u8]),
    Theme(Arc<Vec<u8>>),
}

impl Data {
    fn bytes(&self) -> &[u8] {
        match self {
            Data::Bundled(b) => b,
            Data::Theme(b) => b,
        }
    }
}

/// Characters below this are looked up in a table, which covers Latin and Greek.
const LOW: usize = 0x500;

/// One font file with its widths, as parts of the type size.
#[derive(Clone)]
struct Cut {
    data: Data,
    low: Arc<[Option<f64>]>,
}

impl Cut {
    fn open(data: Data) -> Option<Self> {
        let face = Face::parse(data.bytes(), 0).ok()?;
        let low: Arc<[Option<f64>]> = (0..LOW as u32).map(|c| advance(&face, char::from_u32(c)?)).collect();
        // A font without a single letter can't be what was meant.
        low[33..127].iter().any(Option::is_some).then_some(Self { data, low })
    }
    fn width(&self, c: char) -> Option<f64> {
        match self.low.get(c as usize) {
            Some(w) => *w,
            None => advance(&Face::parse(self.data.bytes(), 0).ok()?, c),
        }
    }
}

fn advance(face: &Face, c: char) -> Option<f64> {
    let g = face.glyph_index(c)?;
    let em = face.units_per_em();
    (em > 0).then_some(face.glyph_hor_advance(g)? as f64 / em as f64)
}

static BUNDLED: LazyLock<[Cut; 4]> = LazyLock::new(|| [SANS, SEMI, MONO, ITALIC].map(|d| Cut::open(Data::Bundled(d)).expect("the bundled fonts are checked by a test")));

/// The characters a drawing uses, by the font each is drawn in.
#[derive(Clone, Default)]
pub struct Used {
    by: [BTreeSet<char>; 8],
    /// No font has these.
    pub(crate) lost: BTreeSet<char>,
    /// Some code uses letters only the sans font has.
    sans_in_mono: bool,
    slant: bool,
    code: bool,
}

impl Used {
    /// Adds what another drawing on the same page uses.
    pub fn add(&mut self, o: &Used) {
        for (a, b) in self.by.iter_mut().zip(&o.by) {
            a.extend(b);
        }
        self.lost.extend(&o.lost);
        self.sans_in_mono |= o.sans_in_mono;
        self.slant |= o.slant;
        self.code |= o.code;
    }
    pub(crate) fn slant(&mut self) {
        self.slant = true;
    }
    pub(crate) fn code(&mut self) {
        self.code = true;
    }
    pub(crate) fn slanted(&self) -> bool {
        self.slant
    }
    pub(crate) fn coded(&self) -> bool {
        self.code
    }
    pub fn text(&mut self, f: &Faces, s: Style, text: &str) {
        self.set(f, slot(s), text);
    }
    pub(crate) fn set(&mut self, f: &Faces, slot: usize, text: &str) {
        for c in text.chars() {
            match f.find(slot, c) {
                Some((i, _)) => {
                    self.by[i].insert(c);
                    self.sans_in_mono |= slot == CODE && i == REGULAR;
                }
                None if c.is_whitespace() => {}
                None => {
                    self.lost.insert(c);
                }
            }
        }
    }
}

/// A font ready to embed.
pub struct File {
    pub family: String,
    pub weight: u16,
    pub italic: bool,
    pub data: Vec<u8>,
}

/// The fonts a drawing is measured and drawn with, and its pictures.
#[derive(Clone)]
pub struct Faces {
    /// Regular, semibold and mono from the theme.
    own: [Option<Cut>; 3],
    sans: Vec<String>,
    mono: Vec<String>,
    /// By name, or why it can't be used.
    pictures: BTreeMap<String, Result<Arc<Held>, String>>,
    /// Every different picture that passed.
    checked: Vec<(Picture, Arc<Held>)>,
    /// What was wrong with the theme's fonts.
    pub problems: Vec<String>,
}

impl Default for Faces {
    fn default() -> Self {
        Self::new(&Theme::default())
    }
}

impl Faces {
    /// A font that can't be read is reported in `problems`, and the bundled
    /// one stands in.
    pub fn new(t: &Theme) -> Self {
        let mut problems = Vec::new();
        let mut own = [0, 1, 2].map(|i| {
            let cut = Cut::open(Data::Theme(t.fonts[i].clone()?));
            if cut.is_none() {
                problems.push(format!("the theme's {} font can't be read, so the bundled one is used. Use a TTF or OTF file", ["regular", "semibold", "mono"][i]));
            }
            cut
        });
        // Browsers and PDF would each fake a missing semibold differently.
        if own[BOLD].is_none() {
            own[BOLD] = own[REGULAR].clone();
        }
        let family = |list: &str, bundled: &str, last: &str, own: bool| {
            let mut names: Vec<String> = list.split(',').map(plain_name).filter(|n| !n.is_empty()).collect();
            if own {
                if names.is_empty() {
                    names.push("Theme Font".into());
                }
                names.retain(|n| n != bundled);
                names.insert(1, bundled.into());
            } else if !names.iter().any(|n| n == bundled) {
                let at = names.iter().position(|n| n == last).unwrap_or(names.len());
                names.insert(at, bundled.into());
            }
            if !names.iter().any(|n| n == last) {
                names.push(last.into());
            }
            names
        };
        Self {
            sans: family(&t.sans, SANS_NAME, "sans-serif", own[REGULAR].is_some()),
            mono: family(&t.mono, MONO_NAME, "monospace", own[CODE].is_some()),
            own,
            pictures: BTreeMap::new(),
            checked: vec![],
            problems,
        }
    }

    /// Finds the pictures a model needs, so layout can ask for their shapes
    /// and nothing is read twice.
    pub fn with_pictures(mut self, m: &Model, icons: &dyn Icons) -> Self {
        for name in mermarch_layout::pictures(m) {
            if self.pictures.contains_key(&name) {
                continue;
            }
            let got = load(&name, icons).and_then(|p| {
                // Many names can be one picture, and checking it takes time.
                if let Some((_, same)) = self.checked.iter().find(|c| c.0 == p) {
                    return Ok(same.clone());
                }
                let used: usize = self.checked.iter().map(|c| c.1.pixels).sum();
                if used > MOST_PIXELS_IN_ALL {
                    return Err(format!("the picture `{name}` was left out, because the others already come to over {} million pixels", MOST_PIXELS_IN_ALL / 1_000_000));
                }
                let held = check(&name, &p)?;
                self.checked.push((p, held.clone()));
                Ok(held)
            });
            self.pictures.insert(name, got);
        }
        self
    }
    pub(crate) fn picture(&self, name: &str) -> Option<&Result<Arc<Held>, String>> {
        self.pictures.get(name)
    }
    /// Why each picture that can't be used was left out.
    pub(crate) fn lost(&self) -> impl Iterator<Item = (&String, &String)> {
        self.pictures.iter().filter_map(|(n, p)| Some((n, p.as_ref().err()?)))
    }

    /// Which font has this character, and how wide it is there.
    fn find(&self, slot: usize, c: char) -> Option<(usize, f64)> {
        if let Some(w) = self.own.get(slot).and_then(Option::as_ref).and_then(|f| f.width(c)) {
            return Some((OWN + slot, w));
        }
        [slot, REGULAR].into_iter().find_map(|i| Some((i, BUNDLED[i].width(c)?)))
    }

    /// A character no font has counts as wide, so a fallback font doesn't
    /// overflow a card.
    fn measure(&self, slot: usize, size: f64, text: &str) -> f64 {
        let em: f64 = text.chars().map(|c| self.find(slot, c).map_or(1.0, |f| f.1)).sum();
        em * size
    }

    /// The fonts for what was used, each holding only those characters.
    pub fn files(&self, used: &Used) -> Vec<File> {
        [4, 5, 6, 0, 1, 2, 3]
            .into_iter()
            .filter(|&i| !used.by[i].is_empty())
            .filter_map(|i| {
                let slot = i % OWN;
                let cut = if i < OWN { &BUNDLED[i] } else { self.own[slot].as_ref()? };
                let family = match (i, slot) {
                    (REGULAR | BOLD, _) => SANS_NAME,
                    (CODE, _) => MONO_NAME,
                    (SLANT, _) => ITALIC_NAME,
                    (_, CODE) => &self.mono[0],
                    _ => &self.sans[0],
                };
                let all = cut.data.bytes();
                let data = subset(all, &used.by[i]).unwrap_or_else(|| unkerned(all));
                Some(File { family: family.into(), weight: if slot == BOLD { 600 } else { 400 }, italic: slot == SLANT, data })
            })
            .collect()
    }

    /// Font families as CSS writes them, best first.
    pub fn sans(&self) -> String {
        css_list(self.sans.iter().map(String::as_str))
    }
    pub fn mono(&self) -> String {
        css_list(self.mono.iter().map(String::as_str))
    }
    pub(crate) fn mono_for(&self, used: &Used) -> String {
        if !used.sans_in_mono {
            return self.mono();
        }
        let at = self.mono.iter().position(|n| n == MONO_NAME).map_or(0, |i| i + 1);
        css_list(self.mono[..at].iter().map(String::as_str).chain([SANS_NAME]).chain(self.mono[at..].iter().map(String::as_str)))
    }
    pub(crate) fn italic(&self) -> String {
        format!("'{ITALIC_NAME}',{}", self.sans())
    }
}

impl Fonts for Faces {
    fn width(&self, s: Style, text: &str) -> f64 {
        self.measure(slot(s), style(s).0, text)
    }
    fn run(&self, s: Style, r: &Run) -> f64 {
        let k = setting(s, r);
        self.measure(k.slot, k.size, &r.text)
    }
    fn picture(&self, name: &str) -> Option<f64> {
        Some(self.pictures.get(name)?.as_ref().ok()?.ratio)
    }
}

/// A picture by its name, or a sentence about why there isn't one.
pub(crate) fn find(name: &str, icons: &dyn Icons) -> Result<Arc<Held>, String> {
    check(name, &load(name, icons)?)
}

/// Far more than a page can show.
const MOST_PIXELS_IN_ALL: usize = 100_000_000;

fn load(name: &str, icons: &dyn Icons) -> Result<Picture, String> {
    icons.picture(name).ok_or_else(|| {
        let ending = name.rsplit_once('/').map_or(name, |n| n.1).rsplit_once('.').map(|n| n.1.to_ascii_lowercase());
        match ending {
            Some(e) if name.starts_with('.') && !["svg", "png", "jpg", "jpeg", "webp"].contains(&e.as_str()) => format!("`{name}` isn't an SVG, PNG, JPEG or WebP picture"),
            _ => format!("there's no picture `{name}`"),
        }
    })
}

fn check(name: &str, found: &Picture) -> Result<Arc<Held>, String> {
    hold(found).map(Arc::new).map_err(|why| format!("the picture `{name}` can't be used, because {why}"))
}

/// A family name goes into a stylesheet, so only plain names pass.
fn plain_name(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || " -_.".contains(*c)).collect::<String>().trim().to_string()
}

fn css_list<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let quoted = names.map(|n| if n.chars().all(|c| c.is_alphabetic() || c == '-') { Cow::from(n) } else { format!("'{n}'").into() });
    quoted.collect::<Vec<_>>().join(",")
}
