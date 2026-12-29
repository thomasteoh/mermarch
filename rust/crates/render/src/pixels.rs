//! PNG and PDF, from the same SVG and only its own fonts.

use crate::fonts;
use base64::{Engine, prelude::BASE64_STANDARD};
use krilla::action::LinkAction;
use krilla::annotation::{LinkAnnotation, Target};
use krilla_svg::{SurfaceExt, SvgSettings};
use resvg::{tiny_skia, usvg};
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

/// `zoom` is pixels per CSS pixel. `scale` is the size on the page.
pub fn png(svg: &str, zoom: f32, scale: f32) -> Result<Vec<u8>, String> {
    let t = tree(svg)?;
    let size = t.size().to_int_size().scale_by(zoom).ok_or("the drawing is empty")?;
    // Guards memory. 200 million pixels is 800 MB.
    if size.width() as u64 * size.height() as u64 > 200_000_000 {
        return Err(format!("{} by {} pixels is too large for a PNG, use SVG or PDF", size.width(), size.height()));
    }
    if work(t.root(), zoom as f64) > MOST_WORK {
        return Err("a picture in it is too complicated for a PNG, use SVG or PDF".into());
    }
    let mut p = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("the drawing is too large")?;
    resvg::render(&t, tiny_skia::Transform::from_scale(zoom, zoom), &mut p.as_mut());
    encode(&p, 96.0 * zoom / scale).map_err(|e| e.to_string())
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

pub fn pdf(svg: &str, scale: f32) -> Result<Vec<u8>, String> {
    let t = tree(svg)?;
    let k = 0.75 * scale; // CSS pixels to points
    let (w, h) = (t.size().width() * k, t.size().height() * k);
    let size = krilla::geom::Size::from_wh(w, h).ok_or("the drawing is empty")?;
    let mut doc = krilla::Document::new();
    let mut page = doc.start_page_with(krilla::page::PageSettings::new(size));
    let mut s = page.surface();
    s.draw_svg(&t, size, SvgSettings::default()).ok_or("the drawing can't be written as PDF")?;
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

/// The page is always opaque, so transparency is left out. Fast compression
/// takes a tenth of the time of the default.
fn encode(p: &tiny_skia::Pixmap, dpi: f32) -> Result<Vec<u8>, png::EncodingError> {
    let rgb: Vec<u8> = p.data().as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[1], c[2]]).collect();
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, p.width(), p.height());
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    // Word needs the resolution to show the picture at the right size.
    let ppm = (dpi / 0.0254).round() as u32;
    e.set_pixel_dims(Some(png::PixelDimensions { xppu: ppm, yppu: ppm, unit: png::Unit::Meter }));
    e.write_header()?.write_image_data(&rgb)?;
    Ok(out)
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
