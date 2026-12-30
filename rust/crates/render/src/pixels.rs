//! PNG and PDF, from the same SVG and only its own fonts.

use crate::fonts;
use crate::many::many;
use base64::{Engine, prelude::BASE64_STANDARD};
use flate2::{Compression, write::DeflateEncoder};
use krilla::action::LinkAction;
use krilla::annotation::{LinkAnnotation, Target};
use krilla::metadata::Metadata;
use krilla_svg::{SurfaceExt, SvgSettings};
use resvg::{tiny_skia, usvg};
use std::io::Write;
use std::sync::Arc;

fn tree(svg: &str) -> Result<usvg::Tree, String> {
    let mut o = usvg::Options { font_family: "Mermarch Sans".into(), ..Default::default() };
    let db = o.fontdb_mut();
    // The files name themselves, so they go in under the names the SVG uses.
    let mut add = |data: Vec<u8>, family: &str, weight: u16, italic: bool| {
        for id in db.load_font_source(usvg::fontdb::Source::Binary(Arc::new(data))) {
            let Some(mut face) = db.face(id).cloned() else { continue };
            db.remove_face(id);
            face.families = vec![(family.into(), usvg::fontdb::Language::English_UnitedStates)];
            face.weight = usvg::fontdb::Weight(weight);
            face.style = if italic { usvg::fontdb::Style::Italic } else { usvg::fontdb::Style::Normal };
            db.push_face_info(face);
        }
    };
    let own = embedded(svg);
    if own.is_empty() {
        add(fonts::SANS.into(), "Mermarch Sans", 400, false);
        add(fonts::SEMI.into(), "Mermarch Sans", 600, false);
        add(fonts::MONO.into(), "Mermarch Mono", 400, false);
        add(fonts::ITALIC.into(), "Mermarch Italic", 400, true);
    }
    for f in own {
        add(f.data, &f.family, f.weight, f.italic);
    }
    usvg::Tree::from_str(svg, &o).map_err(|e| e.to_string())
}

/// The fonts a drawing carries. Text drawn with them is exactly as wide as in
/// the SVG, and a theme's fonts come along without being passed again.
fn embedded(svg: &str) -> Vec<fonts::File> {
    let style = svg.split_once("<style>").and_then(|s| s.1.split_once("</style>")).map_or("", |s| s.0);
    style
        .lines()
        .filter_map(|l| {
            let rule = l.strip_prefix("@font-face{font-family:\"")?;
            let (family, rest) = rule.split_once("\";font-weight:")?;
            let (weight, rest) = rest.split_once(';')?;
            let data = rest.split_once("base64,")?.1.strip_suffix(")}")?;
            Some(fonts::File { family: family.into(), weight: weight.parse().ok()?, italic: rest.starts_with("font-style:italic"), data: BASE64_STANDARD.decode(data).ok()? })
        })
        .collect()
}

/// How to turn a drawing into a PNG.
#[derive(Clone, Copy, Debug)]
pub struct Png {
    /// Pixels for each CSS pixel.
    pub zoom: f32,
    /// Exactly how many across and down, whatever `zoom` says.
    pub dots: Option<(u32, u32)>,
    /// The density the file gives, which decides its size in a document.
    pub dpi: f32,
    /// Keeps what's see-through. Without it the page has to be opaque.
    pub clear: bool,
}

/// How to turn a drawing into a PDF.
#[derive(Clone, Copy, Debug, Default)]
pub struct Print<'a> {
    /// The size on the page.
    pub scale: f32,
    /// Draws text as shapes, so it can't be selected or searched.
    pub outlines: bool,
    /// What the file says about itself.
    pub title: &'a str,
    pub about: &'a str,
}

impl Default for Png {
    fn default() -> Self {
        Self { zoom: 3.0, dots: None, dpi: 288.0, clear: false }
    }
}

pub fn png(svg: &str, o: &Png) -> Result<Vec<u8>, String> {
    let t = tree(svg)?;
    let own = || t.size().to_int_size().scale_by(o.zoom);
    let size = o.dots.map_or_else(own, |(w, h)| usvg::tiny_skia_path::IntSize::from_wh(w, h)).ok_or("the drawing is empty")?;
    // Stretched by less than a pixel, so the edge isn't half covered.
    let (across, down) = o.dots.map_or((o.zoom, o.zoom), |(w, h)| (w as f32 / t.size().width(), h as f32 / t.size().height()));
    let zoom = across.max(down);
    // Few programs open a picture larger than this.
    if size.width() as u64 * size.height() as u64 > 200_000_000 {
        return Err(format!("{} by {} pixels is too large for a PNG, use fewer, SVG or PDF", size.width(), size.height()));
    }
    if work(t.root(), zoom as f64) > MOST_WORK {
        return Err("a picture in it is too complicated for a PNG, use SVG or PDF".into());
    }
    encode(size.width(), size.height(), o.dpi, o.clear, |from, high| {
        let mut p = tiny_skia::Pixmap::new(size.width(), high)?;
        resvg::render(&t, tiny_skia::Transform::from_row(across, 0.0, 0.0, down, 0.0, -(from as f32)), &mut p.as_mut());
        Some(p)
    })
}

/// A few seconds of drawing.
const MOST_WORK: f64 = 1e9;

/// Roughly how many pixels it takes to draw this. A picture of a few hundred
/// bytes can ask for a pattern larger than memory, or for thousands of layers.
fn work(g: &usvg::Group, zoom: f64) -> f64 {
    let area = |w: f32, h: f32| (w as f64 * zoom) * (h as f64 * zoom);
    let mut sum = 0.0;
    if g.should_isolate() {
        let b = g.abs_layer_bounding_box();
        // A layer is never larger than the page.
        sum += area(b.width(), b.height()).min(2e8);
    }
    for part in [g.mask().map(|m| m.root()), g.clip_path().map(|c| c.root())].into_iter().flatten() {
        sum += work(part, zoom);
    }
    for n in g.children() {
        sum += match n {
            usvg::Node::Group(g) => work(g, zoom),
            usvg::Node::Image(i) => match i.kind() {
                usvg::ImageKind::SVG(t) => work(t.root(), zoom * (i.abs_bounding_box().width() / t.size().width()) as f64),
                // It's unpacked again everywhere it's used.
                _ => i.size().width() as f64 * i.size().height() as f64,
            },
            usvg::Node::Path(p) => {
                let paints = p.fill().map(|f| f.paint()).into_iter().chain(p.stroke().map(|s| s.paint()));
                let patterns = paints.map(|paint| match paint {
                    usvg::Paint::Pattern(x) => {
                        let (w, h) = p.abs_transform().pre_concat(x.transform()).get_scale();
                        area(x.rect().width() * w, x.rect().height() * h) + work(x.root(), zoom)
                    }
                    _ => 0.0,
                });
                // Sides that cross each other are sorted again on every row.
                patterns.sum::<f64>() + (p.data().points().len() as f64).powi(2) / 4.0
            }
            usvg::Node::Text(_) => 0.0,
        };
    }
    sum
}

pub fn pdf(svg: &str, o: &Print) -> Result<Vec<u8>, String> {
    let t = tree(svg)?;
    let k = 0.75 * o.scale; // CSS pixels to points
    let (w, h) = (t.size().width() * k, t.size().height() * k);
    let size = krilla::geom::Size::from_wh(w, h).ok_or("the drawing is empty")?;
    let mut doc = krilla::Document::new();
    let mut facts = Metadata::new();
    if !o.title.is_empty() {
        facts = facts.title(o.title.into());
    }
    if !o.about.is_empty() {
        facts = facts.description(o.about.into());
    }
    doc.set_metadata(facts);
    let mut page = doc.start_page_with(krilla::page::PageSettings::new(size));
    let mut s = page.surface();
    s.draw_svg(&t, size, SvgSettings { embed_text: !o.outlines, ..SvgSettings::default() }).ok_or("the drawing can't be written as PDF")?;
    s.finish();
    for (r, link) in links(svg) {
        let Some(r) = krilla::geom::Rect::from_xywh(r[0] * k, r[1] * k, r[2] * k, r[3] * k) else { continue };
        page.add_annotation(LinkAnnotation::new(r, Target::Action(LinkAction::new(link).into())).into());
    }
    page.finish();
    doc.finish().map_err(|e| format!("{e:?}"))
}

/// The converter leaves links out, so they're added from the rectangle each
/// one starts with.
fn links(svg: &str) -> Vec<([f32; 4], String)> {
    if !svg.contains("<a ") {
        return vec![];
    }
    let Ok(doc) = roxmltree::Document::parse(svg) else { return vec![] };
    doc.descendants()
        .filter(|n| n.tag_name().name() == "a")
        .filter_map(|a| {
            let r = a.first_element_child()?;
            let side = |k| r.attribute(k)?.parse().ok();
            Some(([side("x")?, side("y")?, side("width")?, side("height")?], a.attribute("href")?.to_string()))
        })
        .collect()
}

/// Rows drawn and packed together. Bands of a set height give the same file on
/// a machine with any number of processors.
const BAND: u32 = 512;

/// Draws and packs a page in bands, several at once, so a large one is never
/// all in memory. Transparency is left out unless it's `clear`.
fn encode(wide: u32, high: u32, dpi: f32, clear: bool, draw: impl Fn(u32, u32) -> Option<tiny_skia::Pixmap> + Sync) -> Result<Vec<u8>, String> {
    let count = high.div_ceil(BAND);
    let bands = many(count as usize, |i| {
        let from = i as u32 * BAND;
        let p = draw(from, BAND.min(high - from)).ok_or("the drawing is too large")?;
        let across = wide as usize * 4;
        // A see-through pixel is stored at full strength, so it's worked out
        // before rows are compared.
        let strong: Vec<u8> = if clear {
            p.pixels()
                .iter()
                .flat_map(|c| {
                    let c = c.demultiply();
                    [c.red(), c.green(), c.blue(), c.alpha()]
                })
                .collect()
        } else {
            vec![]
        };
        let rows = if clear { &strong[..] } else { p.data() };
        let none = vec![0; across];
        let mut last = &none[..];
        let mut line = vec![0u8; wide as usize * if clear { 4 } else { 3 } + 1];
        let mut out = DeflateEncoder::new(Vec::new(), Compression::fast());
        let mut sum = Adler::default();
        for row in rows.chunks_exact(across) {
            if clear {
                line[1..].iter_mut().zip(row).zip(last).for_each(|((to, now), was)| *to = now.wrapping_sub(*was));
            } else {
                for ((to, now), was) in line[1..].as_chunks_mut::<3>().0.iter_mut().zip(row.as_chunks::<4>().0).zip(last.as_chunks::<4>().0) {
                    *to = [now[0].wrapping_sub(was[0]), now[1].wrapping_sub(was[1]), now[2].wrapping_sub(was[2])];
                }
            }
            last = row;
            sum.add(&line);
            out.write_all(&line).map_err(|e| e.to_string())?;
            // From here each row is what differs from the one above. The first
            // stands alone, as no other band is there to compare with.
            line[0] = 2;
        }
        // A flush ends on a whole byte and says more follows, so bands join up.
        if i as u32 + 1 == count { out.try_finish() } else { out.flush() }.map_err(|e| e.to_string())?;
        Ok::<_, String>((std::mem::take(out.get_mut()), sum))
    });

    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, wide, high);
    e.set_color(if clear { png::ColorType::Rgba } else { png::ColorType::Rgb });
    e.set_depth(png::BitDepth::Eight);
    // Word needs the resolution to show the picture at the right size.
    let ppm = (dpi / 0.0254).round() as u32;
    e.set_pixel_dims(Some(png::PixelDimensions { xppu: ppm, yppu: ppm, unit: png::Unit::Meter }));
    let mut w = e.write_header().map_err(|e| e.to_string())?;
    let mut sum = Adler::default();
    let last = bands.len() - 1;
    for (i, band) in bands.into_iter().enumerate() {
        let (mut data, part) = band?;
        sum = sum.then(&part);
        if i == 0 {
            data.splice(0..0, [0x78, 0x01]);
        }
        if i == last {
            data.extend(sum.value().to_be_bytes());
        }
        w.write_chunk(png::chunk::IDAT, &data).map_err(|e| e.to_string())?;
    }
    drop(w);
    Ok(out)
}

/// The checksum of a compressed stream. Two can be joined without reading
/// either part again.
#[derive(Clone, Copy)]
struct Adler {
    a: u32,
    b: u32,
    long: u64,
}

impl Default for Adler {
    fn default() -> Self {
        Self { a: 1, b: 0, long: 0 }
    }
}

impl Adler {
    const BASE: u32 = 65_521;

    fn add(&mut self, data: &[u8]) {
        // The most bytes that fit before either sum has to wrap.
        for part in data.chunks(5552) {
            for &x in part {
                self.a += x as u32;
                self.b += self.a;
            }
            (self.a, self.b) = (self.a % Self::BASE, self.b % Self::BASE);
        }
        self.long += data.len() as u64;
    }

    fn then(self, next: &Self) -> Self {
        let base = Self::BASE as u64;
        let (a, b, from) = (self.a as u64, self.b as u64, next.long % base);
        Self { a: ((a + next.a as u64 + base - 1) % base) as u32, b: ((b + next.b as u64 + from * (a + base - 1)) % base) as u32, long: self.long + next.long }
    }

    fn value(self) -> u32 {
        self.b << 16 | self.a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Faces, NoIcons, Setup, svg};
    use mermarch_core::{Theme, compile, theme, view};
    use mermarch_layout::{Anchor, Fonts, arrange};

    fn texts<'a>(g: &'a usvg::Group, out: &mut Vec<&'a usvg::Text>) {
        for n in g.children() {
            match n {
                usvg::Node::Text(t) => out.push(t),
                usvg::Node::Group(g) => texts(g, out),
                _ => {}
            }
        }
    }

    fn far1(a: &[(String, f64)], b: &[(String, f64)]) -> f64 {
        a.iter().zip(b).fold(0.0, |d, (a, b)| d.max((a.1 - b.1).abs()))
    }
    /// Where each letter starts in the PNG and PDF, by line of text.
    fn letters(svg: &str) -> Vec<Vec<(String, f64)>> {
        let t = tree(svg).unwrap();
        let mut all = vec![];
        texts(t.root(), &mut all);
        all.iter().map(|t| t.layouted().iter().flat_map(|s| &s.positioned_glyphs).map(|g| (g.text.clone(), g.transform().tx as f64)).collect()).collect()
    }

    /// Bands are drawn and packed apart, and have to join into one picture.
    #[test]
    fn a_png_in_bands_is_the_picture_drawn_whole() {
        let bars: String = (0..90).map(|i| format!(r##"<rect x="{}" y="{}" width="40" height="30" fill="#{:06x}"/>"##, i * 3, i * 20, i * 182_041 % 0xffffff)).collect();
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="1810"><rect width="320" height="1810" fill="#fff"/>{bars}</svg>"##);
        let t = tree(&svg).unwrap();
        for high in [1, BAND - 1, BAND, BAND + 1, 1810] {
            let draw = |from: u32, rows: u32| {
                let mut p = tiny_skia::Pixmap::new(320, rows)?;
                resvg::render(&t, tiny_skia::Transform::from_translate(0.0, -(from as f32)), &mut p.as_mut());
                Some(p)
            };
            let file = encode(320, high, 96.0, false, draw).unwrap();
            // Reading it checks every checksum.
            let mut r = png::Decoder::new(std::io::Cursor::new(&file)).read_info().unwrap();
            let mut got = vec![0; r.output_buffer_size().unwrap()];
            r.next_frame(&mut got).unwrap();
            r.finish().unwrap();
            let want: Vec<u8> = draw(0, high).unwrap().data().as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[1], c[2]]).collect();
            assert!(got == want, "{high} rows");
        }
    }

    #[test]
    fn letters_are_where_layout_measured_them() {
        let t = Theme::default();
        let mut seen = 0;
        for f in ["company", "network", "platform", "rich", "styles"] {
            let load = |p: &str| std::fs::read_to_string(format!("{}/../../../examples/{p}", env!("CARGO_MANIFEST_DIR"))).ok();
            let c = compile("t.mermarch", &load(&format!("{f}.mermarch")).unwrap(), &load);
            let mut m = view::view(&c.model, c.model.ask.depth);
            theme::dress(&mut m, &t);
            let faces = Faces::new(&t);
            let s = arrange(&m, &faces, false).unwrap();
            let out = svg(&s, &Setup::new(&t, &faces, &NoIcons)).svg;
            let drawn = letters(&out);
            // Layout's own words, each with where they begin.
            for x in s.boxes.iter().flat_map(|b| &b.texts) {
                let wide: f64 = if x.runs.is_empty() { faces.width(x.style, &x.text) } else { x.runs.iter().map(|r| faces.run(x.style, r)).sum() };
                let from = x.x
                    - match x.anchor {
                        Anchor::Start => 0.0,
                        Anchor::Middle => wide / 2.0,
                        Anchor::End => wide,
                    };
                let mut at = from;
                let mut want = vec![];
                if x.runs.is_empty() {
                    want.extend(x.text.char_indices().map(|(i, _)| from + faces.width(x.style, &x.text[..i])));
                }
                for r in &x.runs {
                    want.extend(r.text.char_indices().map(|(i, _)| at + faces.run(x.style, &mermarch_core::Run { text: r.text[..i].into(), ..r.clone() })));
                    at += faces.run(x.style, r);
                }
                let words: String = if x.runs.is_empty() { x.text.clone() } else { x.runs.iter().map(|r| r.text.as_str()).collect() };
                let near = |l: &&Vec<(String, f64)>| {
                    l.len() == want.len() && l.iter().map(|g| g.0.as_str()).collect::<String>() == words && l.iter().zip(&want).all(|(g, w)| (g.1 - w).abs() < 0.02)
                };
                assert!(
                    drawn.iter().any(|l| near(&l)),
                    "{f}: `{words}` from {from:.2} {:?}",
                    drawn.iter().filter(|l| l.iter().map(|g| g.0.as_str()).collect::<String>() == words).collect::<Vec<_>>()
                );
                seen += want.len();
            }
            // The whole fonts pull some pairs together, which is why a PNG made
            // with those was a little narrower than its layout.
            let whole: String = out.lines().filter(|l| !l.starts_with("@font-face")).map(|l| format!("{l}\n")).collect();
            let plain = whole.replacen("<text ", r#"<text kerning="0" "#, usize::MAX);
            // Letters the whole fonts join up are fewer, so those lines are counted.
            let far = |other: &[Vec<(String, f64)>]| drawn.iter().zip(other).filter(|(a, b)| a.len() == b.len()).fold(0.0f64, |d, (a, b)| d.max(far1(a, b)));
            assert!(far(&letters(&whole)) > 0.5 && far(&letters(&plain)) < 0.01, "{f}");
        }
        assert!(seen > 1500, "{seen}");
    }
}
