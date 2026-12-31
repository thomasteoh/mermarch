//! Options for a picture that stands on its own: its size, what's round it and
//! what's behind it.

use crate::draw::Format;
use mermarch_core::kinds::{LegendAt, closest};
use mermarch_core::theme::{Change, Theme, colour};
use mermarch_layout::{Page, Scene, Sides};

const MM: f64 = 96.0 / 25.4;
/// Kept clear on paper, because few printers reach the edge.
const EDGE: f64 = 10.0 * MM;
/// Dots per inch for a size on paper, when none is asked for.
const PRINT: f64 = 300.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub standalone: bool,
    pub border: Option<bool>,
    pub legend: Option<LegendAt>,
    pub background: Option<Background>,
    pub size: Option<Size>,
    /// Dots per inch.
    pub density: Option<f64>,
    /// Text in a PDF as shapes, not letters.
    pub outlines: bool,
    /// The options that were given, for a message.
    pub given: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Background {
    Paper,
    None,
    Colour(String),
}

/// In CSS pixels. Without a height, the drawing's own shape decides it.
#[derive(Clone, Debug, PartialEq)]
pub struct Size {
    pub wide: f64,
    pub high: Option<f64>,
    /// Pixels are exact in a PNG. Anything else has a length on paper.
    pub pixels: bool,
    pub edge: f64,
    pub turns: bool,
}

const PAPER: [(&str, f64, f64); 10] = [
    ("a0", 841.0, 1189.0),
    ("a1", 594.0, 841.0),
    ("a2", 420.0, 594.0),
    ("a3", 297.0, 420.0),
    ("a4", 210.0, 297.0),
    ("a5", 148.0, 210.0),
    ("a6", 105.0, 148.0),
    ("letter", 215.9, 279.4),
    ("legal", 215.9, 355.6),
    ("tabloid", 279.4, 431.8),
];

/// The options here, by name.
pub const FLAGS: [&str; 7] = ["standalone", "border", "legend", "background", "size", "density", "text"];

impl Output {
    /// Takes one option with its value.
    pub fn set(&mut self, flag: &'static str, v: &str) -> Result<(), String> {
        self.given.push(flag);
        let can = |words: &str| format!("`--{flag}` can be {words}, not `{v}`");
        match flag {
            "standalone" => self.standalone = v != "false",
            "border" if !matches!(v, "on" | "off") => return Err(can("on or off")),
            "border" => self.border = Some(v == "on"),
            "legend" => {
                let hint = || closest(v, LegendAt::WORDS.iter().copied()).map_or(String::new(), |c| format!(", did you mean `{c}`?"));
                self.legend = Some(LegendAt::read(v).ok_or_else(|| can(&LegendAt::WORDS.join(", ")) + &hint())?);
            }
            "background" => {
                self.background = Some(match v {
                    "none" | "transparent" => Background::None,
                    "paper" => Background::Paper,
                    _ => Background::Colour(colour(v, &Default::default()).map_err(|_| can("none, paper or a colour such as \"#F4F6F8\""))?),
                })
            }
            "size" => self.size = Some(Size::read(v)?),
            "density" => {
                self.density =
                    Some(v.parse().ok().filter(|d| (30.0..=1200.0).contains(d)).ok_or_else(|| format!("`--density` needs dots per inch from 30 to 1200, such as 300, not `{v}`"))?);
            }
            _ if !matches!(v, "letters" | "outlines") => return Err(can("letters or outlines")),
            _ => self.outlines = v == "outlines",
        }
        Ok(())
    }

    /// Refuses what this format has no use for, so nothing is dropped in
    /// silence.
    pub fn fits(&self, f: Format) -> Result<(), String> {
        let name = f.name();
        for flag in &self.given {
            let why = match (*flag, f) {
                (_, Format::Mermaid) => "the tool that draws the Mermaid decides how it looks".into(),
                ("standalone", Format::Html) => "a page already stands on its own".into(),
                (_, Format::Html) => "a page fits itself to the window. Use it with svg, png or pdf".into(),
                ("density", Format::Svg | Format::Pdf) => {
                    format!("{} has no pixels, so it's sharp at any size. Use it with png", if f == Format::Svg { "an SVG" } else { "a PDF" })
                }
                ("text", Format::Svg | Format::Png) => "it's for text in a PDF".into(),
                ("border", _) if !self.standalone => return Err("`--border` goes with `--standalone`".into()),
                _ => continue,
            };
            return Err(format!("`--{flag}` does nothing for {name}, because {why}"));
        }
        Ok(())
    }

    /// What it changes in the theme.
    pub fn changes(&self) -> Vec<Change> {
        match &self.background {
            None => vec![],
            Some(Background::None) => vec![Change::Clear(true)],
            Some(Background::Paper) => vec![Change::Clear(false)],
            Some(Background::Colour(c)) => vec![Change::Colour("paper".into(), c.clone()), Change::Clear(false)],
        }
    }

    /// What goes round the drawing, if anything does.
    pub fn page(&self, border: Option<bool>, t: &Theme) -> Option<Page> {
        let sides = self.size.as_ref().and_then(|z| Some(Sides { wide: z.wide, high: z.high?, edge: z.edge, turns: z.turns }));
        if !self.standalone && sides.is_none() {
            return None;
        }
        // Paper has an edge of its own, so a bare drawing needs no other.
        let margin = if self.standalone || sides.is_some_and(|s| s.edge == 0.0) { t.frame.margin } else { 0.0 };
        Some(Page { words: self.standalone, border: self.standalone && self.border.or(border).unwrap_or(true), margin, sides })
    }

    /// The size asked for in CSS pixels, now that the drawing's shape is known.
    pub fn box_of(&self, s: &Scene) -> Option<(f64, f64)> {
        let z = self.size.as_ref()?;
        Some(match z.high {
            None => (z.wide, z.wide * s.height / s.width),
            Some(h) if z.turns && (s.width > s.height) != (z.wide > h) => (h, z.wide),
            Some(h) => (z.wide, h),
        })
    }

    /// The pixels of a PNG and their density, when they were asked for.
    /// `natural` is how much the drawing shrinks to fit a page by itself.
    pub fn pixels(&self, s: &Scene, natural: f64) -> Option<(u32, u32, f64)> {
        let whole = |v: f64| v.round().max(1.0) as u32;
        match (&self.size, self.box_of(s)) {
            (Some(z), Some((w, h))) if z.pixels => Some((whole(w), whole(h), self.density.unwrap_or(96.0 * w / (s.width * natural)))),
            (_, Some((w, h))) => {
                let d = self.density.unwrap_or(PRINT);
                Some((whole(w / 96.0 * d), whole(h / 96.0 * d), d))
            }
            _ => self.density.map(|d| (whole(s.width * natural / 96.0 * d), whole(s.height * natural / 96.0 * d), d)),
        }
    }
}

impl Size {
    fn read(v: &str) -> Result<Self, String> {
        let low = v.to_lowercase();
        let (name, way) = low.split_once('-').map_or((low.as_str(), None), |(n, w)| (n, Some(w)));
        if let Some(&(_, a, b)) = PAPER.iter().find(|p| p.0 == name) {
            let (w, h) = match way {
                None | Some("portrait") => (a, b),
                Some("landscape") => (b, a),
                Some(w) => return Err(format!("paper can be `{name}-portrait` or `{name}-landscape`, not `{name}-{w}`")),
            };
            return Ok(Self { wide: w * MM, high: Some(h * MM), pixels: false, edge: EDGE, turns: way.is_none() });
        }
        let wrong = || format!("`--size` needs a paper size such as a4 or a3-landscape, pixels such as 1600 or 1600x900, or a length such as 160mm, not `{v}`");
        let end = low.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len();
        let (n, unit) = low.split_at(end);
        let (scale, least, most) = match unit {
            "" | "px" => (1.0, 16.0, 30_000.0),
            "mm" => (MM, 10.0, 5000.0),
            "cm" => (MM * 10.0, 1.0, 500.0),
            "in" => (96.0, 0.5, 200.0),
            _ => return Err(wrong()),
        };
        let mut sides = n
            .split('x')
            .map(|s| s.bytes().all(|c| c.is_ascii_digit() || c == b'.').then_some(s)?.parse::<f64>().ok().filter(|n| unit.len() == 2 && unit != "px" || n.fract() == 0.0));
        let one = |s: Option<f64>| {
            let s = s.ok_or_else(wrong)?;
            if (least..=most).contains(&s) { Ok(s * scale) } else { Err(format!("each side of `--size` can be {least} to {most}{}", if unit.is_empty() { "px" } else { unit })) }
        };
        if n.split('x').count() > 2 {
            return Err(wrong());
        }
        let wide = one(sides.next().flatten())?;
        let high = sides.next().map(one).transpose()?;
        Ok(Self { wide, high, pixels: scale == 1.0, edge: 0.0, turns: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_paper_pixels_or_a_length() {
        let of = |v: &str| Size::read(v).map(|z| ((z.wide / MM).round(), z.high.map(|h| (h / MM).round()), z.pixels, z.turns));
        assert_eq!(of("A4"), Ok((210.0, Some(297.0), false, true)));
        assert_eq!(of("a3-landscape"), Ok((420.0, Some(297.0), false, false)));
        assert_eq!(of("160mm"), Ok((160.0, None, false, false)));
        assert_eq!(of("16x9.5cm"), Ok((160.0, Some(95.0), false, false)));
        assert_eq!(of("10in"), Ok((254.0, None, false, false)));
        let px = |v: &str| Size::read(v).map(|z| (z.wide, z.high, z.pixels));
        assert_eq!((px("1600"), px("1600x900px")), (Ok((1600.0, None, true)), Ok((1600.0, Some(900.0), true))));
        for bad in ["", "x", "a9", "big", "1600x", "x900", "1x2x3", "1600.5", "nan", "infmm", "1e3", "100pt"] {
            let e = Size::read(bad).unwrap_err();
            assert!(e.contains("needs a paper size"), "{bad}: {e}");
        }
        assert!(Size::read("5").unwrap_err().contains("16 to 30000px"));
        assert!(Size::read("a4-sideways").unwrap_err().contains("a4-landscape"));
    }
}
