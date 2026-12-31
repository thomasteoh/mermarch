//! One drawing in one format, shared by `render`, `md` and `check`.

use crate::output::Output;
use crate::project::Project;
use crate::report::NOTE;
use mermarch_core::kinds::View;
use mermarch_core::{Compiled, Diagnostic, Model, ROOT, theme, view};
use mermarch_layout::Scene;
use mermarch_render::html::{Named, Page, html};
use mermarch_render::pixels::{self, Png, Print};
pub use mermarch_render::shown;
use mermarch_render::{Options, draw_at, mermaid};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Svg,
    Png,
    Pdf,
    Html,
    Mermaid,
}

impl Format {
    pub fn read(s: &str) -> Result<Self, String> {
        Ok(match s.to_lowercase().as_str() {
            "svg" => Self::Svg,
            "png" => Self::Png,
            "pdf" => Self::Pdf,
            "html" | "htm" => Self::Html,
            "mermaid" | "mmd" => Self::Mermaid,
            _ => return Err(format!("can't write `{s}`, use svg, png, pdf, html or mermaid")),
        })
    }
    pub fn name(self) -> &'static str {
        if self == Self::Mermaid { "mermaid" } else { self.ending() }
    }
    /// The ending of a file in this format.
    pub fn ending(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png => "png",
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Mermaid => "mmd",
        }
    }
}

/// How to draw, apart from the drawing itself.
#[derive(Clone, Copy)]
pub struct How<'a> {
    pub format: Format,
    pub hops: usize,
    pub no_refs: bool,
    /// Text too small to read is an error, not a warning.
    pub strict: bool,
    /// What `render` was asked for.
    pub output: Option<&'a Output>,
}

fn whole(code: &'static str, message: String) -> Diagnostic {
    Diagnostic::error(code, &Default::default(), message)
}

/// A file, or the block of a document, and the view of it to open with.
#[derive(Clone, Copy)]
pub struct Piece<'a> {
    pub source: &'a str,
    pub view: Option<&'a str>,
}

/// The most elements a page's named views have between them. Each view keeps a
/// model of its own.
const MOST_NAMED: usize = 50_000;

/// Every named view with the model it asks for, except those there's no room
/// for. The one the page opens at is always there.
pub fn named(p: &Project, c: &Compiled, source: &str, opens: Option<&str>) -> Result<Vec<Named>, Vec<Diagnostic>> {
    let (mut out, mut count) = (Vec::new(), 0);
    for v in &c.model.views {
        if count > MOST_NAMED && opens != Some(&v.name) {
            continue;
        }
        let c = p.compile_part(source, Some(&v.name));
        if c.failed() {
            return Err(c.problems);
        }
        count += c.model.elements.len();
        out.push(Named { name: v.name.clone(), label: v.label.clone(), model: c.model });
    }
    Ok(out)
}

/// The drawing as bytes, when it could be drawn, and every problem on the way.
pub fn picture(p: &Project, c: &Compiled, what: Piece, how: How) -> (Option<Vec<u8>>, Vec<Diagnostic>) {
    let mut problems = Vec::new();
    let bytes = attempt(p, c, what, how, &mut problems);
    (bytes.map_err(|mut e| problems.append(&mut e)).ok(), problems)
}

fn attempt(p: &Project, c: &Compiled, what: Piece, how: How, problems: &mut Vec<Diagnostic>) -> Result<Vec<u8>, Vec<Diagnostic>> {
    if c.failed() {
        return Err(vec![]);
    }
    let m = &c.model;
    if m[ROOT].is_leaf() && m.entities.is_empty() && (m.terms.is_empty() || m.ask.view != Some(View::Meaning)) {
        let how = if m.terms.is_empty() { "" } else { ". To draw the terms, add `view meaning`" };
        return Err(vec![whole("E401", format!("nothing to draw{how}"))]);
    }
    let none = Output::default();
    let out = how.output.unwrap_or(&none);
    let theme = p.theme_with(&c.model, &out.changes())?;
    if theme.fonts.iter().all(Option::is_none) && !theme.sans.starts_with("Mermarch Sans") {
        problems.push(Diagnostic::warning("W501", &Default::default(), "the theme names a font without its files, so words may not fit their cards"));
    }
    if how.format == Format::Html {
        let views = named(p, c, what.source, what.view)?;
        if views.len() < c.model.views.len() {
            let left = c.model.views.len() - views.len();
            problems.push(Diagnostic::warning("W407", &Default::default(), format!("the page leaves out {left} named views, as they come to over {MOST_NAMED} elements")));
        }
        let (page, bad) = html(c, &Page { theme: &theme, icons: p, hops: how.hops, named: &views, opens: what.view }).map_err(|e| vec![e])?;
        problems.extend(bad);
        return Ok(page.into_bytes());
    }
    let mut m = shown(&c.model);
    problems.extend(m.notes.iter().map(|n| Diagnostic::warning(NOTE, &Default::default(), n.clone())));
    if how.format == Format::Mermaid {
        problems.extend(theme::dress(&mut m, &theme));
        problems.extend(view::blank(&m));
        return Ok(mermaid(&m, &theme).into_bytes());
    }
    let mut c = Compiled { model: c.model.clone(), problems: vec![] };
    if how.no_refs {
        c.model.refs.clear(); // the marks stay, for the document's own list
    }
    c.model.ask.legend = out.legend.or(c.model.ask.legend);
    let page = out.page(c.model.ask.border, &theme);
    let size = |s: &Scene| if how.format == Format::Svg { out.box_of(s) } else { None };
    let d = draw_at(&c, &Options { page, ..Options::new(&theme, p) }, size).map_err(|e| vec![e])?;
    problems.extend(d.problems);
    let (s, natural) = (&d.scene, fit(&d.scene));
    let scale = out.box_of(s).map_or(natural, |b| b.0 / s.width);
    problems.extend(readable(scale, out.size.is_some(), c.model.ask.min_text, how.strict));
    let late = |e: String| vec![whole("E404", e)];
    match how.format {
        Format::Png => {
            let (dots, dpi) = out.pixels(s, natural).map_or((None, 96.0 * 3.0 / natural as f32), |(w, h, d)| (Some((w, h)), d as f32));
            pixels::png(&d.svg, &Png { dots, dpi, clear: theme.clear, ..Png::default() }).map_err(late)
        }
        Format::Pdf => pixels::pdf(&d.svg, &Print { scale: scale as f32, outlines: out.outlines, title: &s.title, about: &c.model.ask.caption }).map_err(late),
        _ => Ok(d.svg.into_bytes()),
    }
}

/// What's wrong with the looks of a named view, short of laying it out.
pub fn look(p: &Project, m: &Model) -> Vec<Diagnostic> {
    match p.theme(m) {
        Err(bad) => bad,
        Ok(t) => {
            let mut m = shown(m);
            let mut bad = theme::dress(&mut m, &t);
            bad.extend(view::blank(&m));
            bad
        }
    }
}

/// Shrinks a drawing to fit A4, and never enlarges it.
pub fn fit(s: &Scene) -> f64 {
    (604.0 / s.width).min(820.0 / s.height).min(1.0)
}

/// Card titles are 14 pixels. Under about 6 points on paper they stop being
/// readable.
fn readable(scale: f64, sized: bool, least: Option<f64>, strict: bool) -> Option<Diagnostic> {
    let pt = 14.0 * 0.75 * scale;
    if pt >= least.unwrap_or(6.0).min(6.0) {
        return None;
    }
    let at = if sized { "at this size" } else { "on A4" };
    let msg = format!("titles will print at {pt:.1}pt {at}, use `lines`, `depth` or `only` to show less");
    Some(if strict {
        whole("E405", format!("{msg}, or allow it with `min_text {:.1}`", (pt * 10.0).floor() / 10.0))
    } else {
        Diagnostic::warning("W406", &Default::default(), msg)
    })
}
