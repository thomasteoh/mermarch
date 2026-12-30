//! The whole path from a compiled model to a drawing, shared by the command
//! line, the browser and anything else.

use crate::{Faces, Icons, Missing, Setup, glyphs, svg};
use mermarch_core::concepts::{entity_id, term_id};
use mermarch_core::kinds::{closest, kind};
use mermarch_core::{Compiled, Diagnostic, Element, Id, Model, ROOT, Severity, Span, Theme, focus, theme, view};
use mermarch_layout::{Page, Scene, arrange, page};
use std::collections::BTreeSet;

pub struct Options<'a> {
    pub theme: &'a Theme,
    pub icons: &'a dyn Icons,
    /// Makes a page of it, with the drawing's title and other words.
    pub page: Option<Page>,
}

impl<'a> Options<'a> {
    pub fn new(theme: &'a Theme, icons: &'a dyn Icons) -> Self {
        Self { theme, icons, page: None }
    }
}

pub struct Drawing {
    pub scene: Scene,
    pub svg: String,
    pub problems: Vec<Diagnostic>,
}

/// What the source asks to see, before it's dressed.
pub fn shown(m: &Model) -> Model {
    match m.ask.focus {
        Some(root) if m.ask.view.is_none() => focus::focus(m, root, m.ask.hops),
        _ => view::view(m, m.ask.depth),
    }
}

/// Draws what the source asks for. Problems from compiling aren't repeated.
pub fn draw(c: &Compiled, o: &Options) -> Result<Drawing, Diagnostic> {
    draw_at(c, o, |_| None)
}

/// The same, with the size in CSS pixels that an SVG comes out at. It can
/// depend on the scene.
pub fn draw_at(c: &Compiled, o: &Options, size: impl Fn(&Scene) -> Option<(f64, f64)>) -> Result<Drawing, Diagnostic> {
    let mut m = shown(&c.model);
    let mut problems = theme::dress(&mut m, o.theme);
    problems.extend(view::blank(&m));
    m.ask.room = o.page.and_then(|p| p.sides).map(|s| (s.wide - 2.0 * s.edge, s.high - 2.0 * s.edge, s.turns));
    let faces = Faces::new(o.theme).with_pictures(&m, o.icons);
    problems.extend(faces.problems.iter().map(|p| Diagnostic::warning("W403", &Span::default(), p.clone())));
    let place = |m: &Model| arrange(m, &faces, o.theme.compact).map_err(|e| Diagnostic::error("E400", &Span::default(), e.to_string()));
    let mut scene = place(&m)?;
    // Some views leave elements out, and what's drawn is only known now.
    if !scene.swatches.is_empty() {
        let keys = keys(&m, &scene, o.theme);
        if keys.len() < m.keys.len() {
            m.keys = keys;
            scene = place(&m)?;
        }
    }
    if let Some(p) = &o.page {
        page(&mut scene, &m, &faces, p);
    }
    problems.extend(scene.warnings.iter().map(|w| Diagnostic { severity: Severity::Warning, ..Diagnostic::warning("W401", &w.at, w.text.clone()) }));
    let hidden = m.elements.iter().filter(|e| !e.is_leaf()).filter_map(|e| Some((&e.path, &e.picture.as_ref()?.1)));
    problems.extend(hidden.map(|(path, at)| Diagnostic::warning("W402", at, format!("`{path}` holds other elements, so its picture isn't drawn"))));
    problems.extend(m.elements.iter().filter_map(|e| unknown(e, &m, o.theme)));
    let d = svg(&scene, &Setup { size: size(&scene), ..Setup::new(o.theme, &faces, o.icons) });
    problems.extend(d.missing.iter().filter_map(|x| missing(&m, x, o.icons)));
    Ok(Drawing { scene, svg: d.svg, problems })
}

/// The styles that something in the drawing has.
fn keys(m: &Model, s: &Scene, t: &Theme) -> Vec<theme::Key> {
    let drawn: BTreeSet<Id> = s.boxes.iter().filter_map(|b| m.find(&b.id)).collect();
    let mut few = m.clone();
    few.elements.iter_mut().for_each(|e| e.children.clear());
    for &i in &drawn {
        let up = std::iter::successors(m[i].parent, |&p| m[p].parent).find(|p| drawn.contains(p)).unwrap_or(ROOT);
        few[up].children.push(i);
    }
    few.entities.retain(|n| s.boxes.iter().any(|b| b.id == entity_id(&n.name)));
    few.terms.retain(|n| s.boxes.iter().any(|b| b.id == term_id(&n.name)));
    theme::dress(&mut few, t);
    few.keys
}

/// An icon named without a folder is one of the tool's own.
fn unknown(e: &Element, m: &Model, t: &Theme) -> Option<Diagnostic> {
    let name = e.icon.as_str();
    if name.is_empty() || name.contains('/') || !glyphs::glyph(name).is_empty() {
        return None;
    }
    let file = name.contains('.').then(|| format!("./{name}"));
    let near = file.or_else(|| closest(name, glyphs::GLYPHS.iter().map(|g| g.0)));
    // Many elements can get it from one style or kind, so that's the place.
    let style = || t.rules.iter().rev().find(|r| r.style.icon == name).map(|r| &r.at);
    let kind = || m.kinds.chain(&e.kind).find(|k| k.icon == name).map(|k| &k.at);
    let at = if e.style.icon.is_empty() { style().or_else(kind) } else { None }.unwrap_or(&e.at);
    Some(Diagnostic::warning("W402", at, format!("there's no built-in icon called `{name}`, so none is drawn")).suggest(near))
}

/// Points at the element that needs what's missing. An element that only has
/// its kind's own icon says nothing when there's no such pack.
pub fn missing(m: &Model, x: &Missing, icons: &dyn Icons) -> Option<Diagnostic> {
    let find = |want: &dyn Fn(&Element) -> bool| m.elements.iter().find(|e| want(e)).map(|e| &e.at);
    let Some(name) = &x.picture else {
        let shows = |e: &Element| [&*e.label, &*e.detail, e.meta.as_str()].iter().any(|t| t.chars().any(|c| x.text.contains(&format!("`{c}`"))));
        return Some(Diagnostic::warning("W402", find(&shows).unwrap_or(&Span::default()), x.text.clone()));
    };
    let picture = m.elements.iter().filter_map(|e| e.picture.as_ref()).chain(&m.ask.logo).find(|p| p.0 == *name);
    if let Some((_, at)) = picture {
        return Some(if x.shown { Diagnostic::warning("W408", at, x.text.clone()) } else { Diagnostic::warning("W402", at, format!("{}, so it's left out", x.text)) });
    }
    let at = match find(&|e| e.icon == *name) {
        Some(at) => at,
        None => {
            let (pack, file) = name.split_once('/')?;
            if !icons.has_pack(pack) {
                return None;
            }
            find(&|e| e.kind.split('.').next() == Some(pack) && kind(&e.kind).is_some_and(|k| k.vendor == file))?
        }
    };
    if x.shown {
        return Some(Diagnostic::warning("W408", at, x.text.clone()));
    }
    Some(Diagnostic::warning("W402", at, format!("{}, so a neutral one is used", x.text)))
}
