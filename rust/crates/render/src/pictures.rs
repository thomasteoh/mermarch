//! Icons, logos and pictures from outside. An SVG is rebuilt from parts known
//! to be safe, so nothing in it can run, load a file or take for ever to draw.

use crate::raster;
use crate::svg::Esc;
use base64::{Engine, prelude::BASE64_STANDARD};
use roxmltree::{Document, Node, ParsingOptions};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write;

/// A picture file as it was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// `image/svg+xml`, `image/png`, `image/jpeg` or `image/webp`.
    pub media: String,
    pub data: Vec<u8>,
}

impl Picture {
    /// Judged by the ending of its name. What's in it is checked when it's used.
    pub fn named(file: &str, data: Vec<u8>) -> Option<Self> {
        let media = match file.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            _ => return None,
        };
        Some(Self { media: media.into(), data })
    }
}

/// Finds pictures by name, such as `azure/Key-Vaults`, `acme/portal` or
/// `./kiosk.png`.
pub trait Icons: Sync {
    fn picture(&self, name: &str) -> Option<Picture>;
    /// Whether there's a pack with this name. Without one, elements quietly
    /// use the neutral icon for their kind.
    fn has_pack(&self, _pack: &str) -> bool {
        true
    }
}

impl<F: Fn(&str) -> Option<Picture> + Sync> Icons for F {
    fn picture(&self, name: &str) -> Option<Picture> {
        self(name)
    }
}

/// For drawings that use only the neutral icons.
pub struct NoIcons;

impl Icons for NoIcons {
    fn picture(&self, _: &str) -> Option<Picture> {
        None
    }
    fn has_pack(&self, _: &str) -> bool {
        false
    }
}

const MOST_SVG: usize = 1 << 20;
const MOST_BYTES: usize = 4 << 20;
pub(crate) const MOST_PIXELS: usize = 16_000_000;
/// Shapes in one SVG, counting each reuse.
const MOST_SHAPES: u64 = 20_000;
/// Rules in stylesheets, times what they could apply to.
const MOST_TRIES: usize = 5_000_000;
const DEEPEST: usize = 100;

/// A picture that's safe to draw.
#[derive(Debug)]
pub(crate) struct Held {
    /// As a data address.
    pub data: String,
    /// Width for its height, the way up it was taken.
    pub ratio: f64,
    /// 1 to 8, as cameras write it. 1 is upright.
    pub turn: u8,
    /// Whether it's an SVG that spells words out in fonts it doesn't carry.
    pub words: bool,
    /// How many it has, or none for an SVG.
    pub pixels: usize,
}

/// Longer and thinner than any logo.
const THINNEST: f64 = 40.0;

/// Checks a picture all the way through, or says why it can't be used.
pub(crate) fn hold(p: &Picture) -> Result<Held, String> {
    const SVG_MEDIA: &str = "image/svg+xml";
    let media = match p.media.split(';').next().unwrap_or("").trim() {
        "image/jpg" => "image/jpeg",
        m @ (SVG_MEDIA | "image/png" | "image/jpeg" | "image/webp") => m,
        _ => return Err("it isn't an SVG, PNG, JPEG or WebP".into()),
    };
    if p.data.len() > if media == SVG_MEDIA { MOST_SVG } else { MOST_BYTES } {
        return Err(format!("it's larger than {} MB", if media == SVG_MEDIA { 1 } else { 4 }));
    }
    let (data, ratio, turn, words, pixels) = if media == SVG_MEDIA {
        let text = std::str::from_utf8(&p.data).map_err(|_| "it isn't UTF-8 text")?;
        let (svg, ratio) = clean(text)?;
        let words = wordy(&svg);
        (svg.into_bytes(), ratio, 1, words, 0)
    } else {
        let r = raster::read(media, &p.data)?;
        (r.data, if r.turn > 4 { r.high as f64 / r.wide as f64 } else { r.wide as f64 / r.high as f64 }, r.turn, false, r.wide * r.high)
    };
    if !(1.0 / THINNEST..=THINNEST).contains(&ratio) {
        return Err(format!("one side is more than {THINNEST} times the other"));
    }
    Ok(Held { data: format!("data:{media};base64,{}", BASE64_STANDARD.encode(data)), ratio, turn, words, pixels })
}

/// Whether an SVG that's been cleaned holds any words.
fn wordy(svg: &str) -> bool {
    let Ok(doc) = Document::parse(svg) else { return false };
    doc.descendants().filter(|n| n.has_tag_name((SVG, "text"))).any(|n| n.descendants().any(|t| t.is_text() && !t.text().unwrap_or("").trim().is_empty()))
}

const SVG: &str = "http://www.w3.org/2000/svg";
const XLINK: &str = "http://www.w3.org/1999/xlink";

/// Sorted. Anything else is dropped with all it holds.
const TAGS: &[&str] = &[
    "circle",
    "clipPath",
    "defs",
    "ellipse",
    "g",
    "line",
    "linearGradient",
    "marker",
    "mask",
    "path",
    "pattern",
    "polygon",
    "polyline",
    "radialGradient",
    "rect",
    "stop",
    "style",
    "svg",
    "switch",
    "symbol",
    "text",
    "tspan",
    "use",
];

/// Sorted. `href` and `style` are read separately.
const ATTRS: &[&str] = &[
    "class",
    "clip-path",
    "clip-rule",
    "clipPathUnits",
    "color",
    "cx",
    "cy",
    "d",
    "display",
    "dx",
    "dy",
    "fill",
    "fill-opacity",
    "fill-rule",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "fr",
    "fx",
    "fy",
    "gradientTransform",
    "gradientUnits",
    "height",
    "id",
    "letter-spacing",
    "marker-end",
    "marker-mid",
    "marker-start",
    "markerHeight",
    "markerUnits",
    "markerWidth",
    "mask",
    "maskContentUnits",
    "maskUnits",
    "mix-blend-mode",
    "offset",
    "opacity",
    "orient",
    "overflow",
    "patternContentUnits",
    "patternTransform",
    "patternUnits",
    "points",
    "preserveAspectRatio",
    "r",
    "refX",
    "refY",
    "rx",
    "ry",
    "spreadMethod",
    "stop-color",
    "stop-opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "transform",
    "vector-effect",
    "viewBox",
    "visibility",
    "width",
    "x",
    "x1",
    "x2",
    "y",
    "y1",
    "y2",
];

/// Functions a value may use. `url` only reaches inside the same file.
const FUNCTIONS: &[&str] = &["hsl", "hsla", "matrix", "rgb", "rgba", "rotate", "scale", "skewX", "skewY", "translate", "url"];

struct Cleaner<'a, 'd> {
    ids: BTreeMap<&'a str, Node<'a, 'd>>,
    /// Shapes under each node, or None while it's being counted.
    costs: BTreeMap<u32, Option<u64>>,
}

/// Writes the SVG again with only the elements and attributes listed above, and
/// gives its width for its height.
fn clean(text: &str) -> Result<(String, f64), String> {
    let o = ParsingOptions { nodes_limit: 100_000, ..Default::default() };
    // Many drawing programs add a document type. One that defines entities is
    // left in place, and the parser refuses it, because entities can grow.
    let text = match text.split_once("<!DOCTYPE") {
        Some((before, after)) => match after.split_once('>') {
            Some((kind, after)) if !kind.contains('[') => Cow::from(format!("{before}{after}")),
            _ => text.into(),
        },
        None => text.into(),
    };
    let doc = Document::parse_with_options(&text, o).map_err(|e| format!("it isn't valid SVG, {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err("it isn't an SVG".into());
    }
    let ids = doc.descendants().filter_map(|n| Some((n.attribute("id")?, n))).collect();
    let mut c = Cleaner { ids, costs: BTreeMap::new() };
    // Every rule in a stylesheet is tried on every shape.
    let rules = doc.descendants().filter(|n| n.tag_name().name() == "style").flat_map(|n| n.children()).filter_map(|t| t.text()).map(|t| t.matches('{').count()).sum::<usize>();
    if c.cost(root, 0)? > MOST_SHAPES || rules.saturating_mul(doc.descendants().count()) > MOST_TRIES {
        return Err("it's too complicated".into());
    }
    let mut out = String::with_capacity(text.len());
    c.element(root, true, &mut out);
    Ok((out, shape(root).unwrap_or(1.0)))
}

/// Its sides when both are lengths, or else the part of the page it shows.
fn shape(root: Node) -> Option<f64> {
    let sides = size(root, "width").zip(size(root, "height")).or_else(|| {
        let v: Vec<f64> = root.attribute("viewBox")?.split([' ', ',', '\t', '\n']).filter(|s| !s.is_empty()).map(str::parse).collect::<Result<_, _>>().ok()?;
        v.get(2).copied().zip(v.get(3).copied())
    });
    sides.map(|(w, h)| w / h).filter(|r| r.is_finite() && *r > 0.0)
}

fn drawable(n: Node) -> bool {
    matches!(n.tag_name().namespace(), None | Some(SVG)) && TAGS.binary_search(&n.tag_name().name()).is_ok()
}

fn href<'a>(n: Node<'a, '_>) -> Option<&'a str> {
    n.attribute("href").or_else(|| n.attribute((XLINK, "href"))).and_then(|h| h.trim().strip_prefix('#'))
}

/// The ids a value points to, or None when it holds anything unexpected.
fn local(v: &str) -> Option<Vec<&str>> {
    if v.contains(['\\', '<', '@', '{', '}', ';']) || v.contains("/*") {
        return None;
    }
    let mut ids = Vec::new();
    for (i, _) in v.match_indices('(') {
        let name = v[..i].rsplit(|c: char| !c.is_alphanumeric() && c != '-' && c != '_').next()?;
        if !FUNCTIONS.contains(&name) {
            return None;
        }
        if name == "url" {
            let inside = v[i + 1..].split(')').next()?.trim().trim_matches(['"', '\'']);
            ids.push(inside.strip_prefix('#')?);
        }
    }
    Some(ids)
}

/// The declarations of a style, without any that could reach outside.
fn declarations(css: &str) -> impl Iterator<Item = (&str, &str)> {
    css.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim(), v.trim())).filter(|(k, v)| ATTRS.binary_search(k).is_ok() && local(v).is_some())
}

impl<'a, 'd> Cleaner<'a, 'd> {
    /// How many shapes this comes to when everything it reuses is drawn. A
    /// small file can otherwise ask for billions.
    fn cost(&mut self, n: Node<'a, 'd>, depth: usize) -> Result<u64, String> {
        match self.costs.get(&n.id().get()) {
            Some(Some(c)) => return Ok(*c),
            Some(None) => return Err("part of it refers to itself".into()),
            None => {}
        }
        if depth > DEEPEST {
            return Err("it's nested too deeply".into());
        }
        self.costs.insert(n.id().get(), None);
        let mut sum = 1u64;
        let mut ids: Vec<&str> = href(n).into_iter().collect();
        for a in n.attributes() {
            if a.name() == "style" {
                ids.extend(declarations(a.value()).flat_map(|d| local(d.1).unwrap_or_default()));
            } else {
                ids.extend(local(a.value()).unwrap_or_default());
            }
        }
        for t in ids.into_iter().filter_map(|i| self.ids.get(i).copied()).collect::<Vec<_>>() {
            sum = sum.saturating_add(self.cost(t, depth + 1)?);
        }
        for k in n.children().filter(|k| k.is_element() && drawable(*k)) {
            sum = sum.saturating_add(self.cost(k, depth + 1)?);
        }
        self.costs.insert(n.id().get(), Some(sum));
        Ok(sum)
    }

    fn element(&self, n: Node, top: bool, out: &mut String) {
        let tag = n.tag_name().name();
        let _ = write!(out, "<{tag}");
        if top {
            let _ = write!(out, r#" xmlns="{SVG}""#);
            // Without this a browser crops the picture when it's made smaller.
            if n.attribute("viewBox").is_none()
                && let (Some(w), Some(h)) = (size(n, "width"), size(n, "height"))
            {
                let _ = write!(out, r#" viewBox="0 0 {w} {h}""#);
            }
        }
        for a in n.attributes() {
            if a.namespace().is_none() && ATTRS.binary_search(&a.name()).is_ok() && local(a.value()).is_some() {
                let _ = write!(out, r#" {}="{}""#, a.name(), Esc(a.value()));
            } else if a.namespace().is_none() && a.name() == "style" {
                let css: Vec<String> = declarations(a.value()).map(|(k, v)| format!("{k}:{v}")).collect();
                let _ = write!(out, r#" style="{}""#, Esc(&css.join(";")));
            }
        }
        if let Some(id) = href(n) {
            let _ = write!(out, r##" href="#{}""##, Esc(id));
        }
        out.push('>');
        if tag == "style" {
            out.push_str(&self.sheet(&n.children().filter_map(|t| t.text()).collect::<String>()));
        }
        for k in n.children() {
            if k.is_element() && drawable(k) {
                self.element(k, false, out);
            } else if k.is_text() && matches!(tag, "text" | "tspan") {
                let _ = write!(out, "{}", Esc(k.text().unwrap_or("")));
            }
        }
        let _ = write!(out, "</{tag}>");
    }

    /// Plain rules only. A rule may point to a gradient, as those can't hold
    /// anything that costs more to draw.
    fn sheet(&self, css: &str) -> String {
        let mut out = String::new();
        let (mut plain, mut rest) = (String::new(), css);
        while let Some((before, after)) = rest.split_once("/*") {
            plain += before;
            rest = after.split_once("*/").map_or("", |a| a.1);
        }
        plain += rest;
        for rule in plain.split('}') {
            let Some((names, body)) = rule.split_once('{') else { continue };
            // An import before the rule ends with a semicolon.
            let names = names.rsplit(';').next().unwrap_or("").trim();
            if names.is_empty() || !names.chars().all(|c| c.is_alphanumeric() || c.is_whitespace() || ".#-_,*".contains(c)) {
                continue;
            }
            let _ = write!(out, "{names}{{");
            for (k, v) in declarations(body) {
                let cheap = |id: &&str| self.ids.get(id).is_some_and(|n| matches!(n.tag_name().name(), "linearGradient" | "radialGradient"));
                if local(v).unwrap_or_default().iter().all(cheap) {
                    let _ = write!(out, "{k}:{};", Esc(v));
                }
            }
            out.push('}');
        }
        out
    }
}

fn size(n: Node, side: &str) -> Option<f64> {
    n.attribute(side)?.trim().trim_end_matches("px").parse().ok().filter(|v: &f64| *v > 0.0 && v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tidy(s: &str) -> String {
        clean(s).map_or_else(|e| format!("refused, {e}"), |c| c.0)
    }

    #[test]
    fn lists_are_sorted() {
        assert!(TAGS.is_sorted() && ATTRS.is_sorted());
    }

    #[test]
    fn active_parts_are_left_out() {
        let bad = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" onload="a()" width="10" height="20">
            <script>alert(1)</script><foreignObject><p>x</p></foreignObject><image href="http://x/y.png"/><animate attributeName="href" to="javascript:a()"/>
            <a href="javascript:a()"><path d="M0 0h1"/></a><use xlink:href="http://x/#a"/><use xlink:href="#ok" onclick="a()"/>
            <style>@import "http://x"; .a{fill:url(http://x);stroke:red} .b{fill:url(#ok)} .c{background:u\72l(x)} .d{fill:blue}</style>
            <g id="ok" style="fill:url('http://x');opacity:.5;behavior:x" fill="URL(http://x)"><path d="M1 1" fill="url(#g)"/></g>
            <linearGradient id="g"><stop offset="0"/></linearGradient></svg>"##;
        let s = tidy(bad);
        for w in ["http://x", "script", "onload", "onclick", "javascript", "foreign", "image", "animate", "import", "\\", "behavior", "URL"] {
            assert!(!s.contains(w), "{w} in {s}");
        }
        for w in [r##"href="#ok""##, "stroke:red", "opacity:.5", "url(#g)", r#"viewBox="0 0 10 20""#, ".d{fill:blue;}"] {
            assert!(s.contains(w), "{w} not in {s}");
        }
        assert!(Document::parse(&s).is_ok());
    }

    #[test]
    fn bombs_are_refused() {
        let mut s = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg"><g id="a0"><path d="M0 0"/></g>"#);
        for i in 1..30 {
            s += &format!(r##"<g id="a{i}"><use href="#a{0}"/><use href="#a{0}"/></g>"##, i - 1);
        }
        assert!(tidy(&(s + "</svg>")).starts_with("refused"));
        assert!(tidy(r##"<svg xmlns="http://www.w3.org/2000/svg"><g id="a"><use href="#a"/></g></svg>"##).starts_with("refused"));
        let mut chain = String::from("<svg>");
        (0..40_000).for_each(|i| chain += &format!(r##"<use id="a{i}" href="#a{}"/>"##, i + 1));
        assert!(tidy(&(chain + "</svg>")).starts_with("refused"));
        assert!(tidy(&("<g>".repeat(50_000))).starts_with("refused"));
        assert!(tidy(&format!("<svg>{}{}</svg>", "<g>".repeat(50_000), "</g>".repeat(50_000))).starts_with("refused"));
        assert!(tidy(r#"<!DOCTYPE svg [<!ENTITY a "aaaa">]><svg>&a;</svg>"#).starts_with("refused"));
        assert!(tidy(r#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://x/svg11.dtd"><svg/>"#).starts_with("<svg"));
        assert!(tidy("").starts_with("refused"));
    }

    #[test]
    fn a_file_that_lies_about_its_type_is_refused() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(60_000u32.to_be_bytes());
        png.extend(60_000u32.to_be_bytes());
        let p = |media: &str, data: &[u8]| hold(&Picture { media: media.into(), data: data.into() }).unwrap_err();
        assert!(p("image/png", &png).contains("60000 by 60000"));
        assert!(p("image/jpeg", &png).contains("match"));
        assert!(p("text/html", b"<p>").contains("SVG, PNG"));
        assert!(p("image/svg+xml", &vec![b' '; 2 << 20]).contains("1 MB"));
    }
}
