//! How drawings look. The theme language and style rules are read here, and
//! `dress` works out the paint for each element.

use crate::Loader;
use crate::concepts::{ENTITY, TERM, entity_id, term_id};
use crate::diag::{Diagnostic, Result, Span, fail};
use crate::eval::{join, one_of, path_part};
use crate::expr::{Cx, Env, Steps, bind, lets, text, truth};
use crate::kinds::{Dash, LAYERS, Line, Look, Shape, Status, Texture, Tone, View, closest, kind, line, near};
use crate::model::{Element, Model, ROOT};
use crate::syntax::{self, Expr, Node, Part, Stmt, Value};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// `#RRGGBB`.
pub type Colour = String;

/// Everything about a drawing's appearance that a brand can change.
#[derive(Clone, Debug, Serialize)]
pub struct Theme {
    pub paper: Colour,
    pub ink: Colour,
    pub muted: Colour,
    pub border: Colour,
    pub card: Colour,
    pub surfaces: [Colour; 2],
    pub glyph: Colour,
    pub badge: Colour,
    pub on_badge: Colour,
    /// By `Line as usize`.
    pub lines: [Stroke; 4],
    /// By layer name.
    pub bands: BTreeMap<String, Tint>,
    /// Map territories, repeated when they run out.
    pub regions: Vec<Tint>,
    pub radius: f64,
    pub compact: bool,
    /// Font family names, best first.
    pub sans: String,
    pub mono: String,
    /// Font files from the theme: regular, semibold, mono.
    #[serde(skip)]
    pub fonts: [Option<Arc<Vec<u8>>>; 3],
    /// The theme's own italic, when it has one.
    #[serde(skip)]
    pub italic: Option<Arc<Vec<u8>>>,
    pub interact: Interact,
    /// Leaves out the page behind the drawing. `paper` still fills the gaps
    /// that keep words clear of lines.
    pub clear: bool,
    pub frame: Frame,
    #[serde(skip)]
    pub rules: Vec<StyleRule>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Stroke {
    pub colour: Colour,
    pub width: f64,
    pub dash: Dash,
}

/// A pale fill with a strong colour that's readable on it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tint {
    pub fill: Colour,
    pub ink: Colour,
}

/// The edge of a standalone drawing.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Frame {
    /// Empty for the theme's own border colour.
    pub border: Colour,
    pub width: f64,
    pub radius: f64,
    /// Between the edge and what's inside it.
    pub margin: f64,
}

impl Default for Frame {
    fn default() -> Self {
        Self { border: String::new(), width: 1.0, radius: 0.0, margin: 24.0 }
    }
}

/// How an interactive page responds to a pointer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Interact {
    pub tooltips: String,  // full, brief or off
    pub flow: String,      // hover, always or off
    pub highlight: String, // on or off
    pub reach: usize,      // steps followed, 0 for all
    pub speed: String,     // slow, normal or fast
}

impl Default for Interact {
    fn default() -> Self {
        Self { tooltips: "full".into(), flow: "hover".into(), highlight: "on".into(), reach: 1, speed: "normal".into() }
    }
}

/// What a style rule or an element asks for. Empty fields say nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub look: Option<Look>,
    pub shape: Option<Shape>,
    pub dash: Option<Dash>,
    pub texture: Option<Texture>,
    pub opacity: Option<f64>,
    pub icon: String,
    pub fill: Colour,
    pub border: Colour,
    pub ink: Colour,
    pub accent: Colour,
    pub hide: Option<Vec<String>>,
    /// Named styles the element asks for.
    pub names: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct StyleRule {
    /// kind, tag, layer, status, domain, owner, tone, all, containers or name.
    pub field: String,
    pub value: String,
    pub style: Style,
    /// Text for the legend.
    pub key: String,
    pub at: Span,
}

/// A style in the legend.
#[derive(Clone, Debug, Serialize)]
pub struct Key {
    pub label: String,
    pub paint: Paint,
}

/// How one element is drawn, with every choice settled. A renderer needs no
/// other colours for a card.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Paint {
    pub look: Look,
    pub shape: Shape,
    pub dash: Dash,
    pub texture: Texture,
    /// Of the fill only, 0.1 to 1.
    pub opacity: f64,
    /// Empty for no fill of its own. An outline then shows what's behind it,
    /// and a container takes the surface for its depth.
    pub fill: Colour,
    pub border: Colour,
    pub ink: Colour,
    pub muted: Colour,
    pub accent: Colour,
    pub glyph: Colour,
    /// The texture's marks.
    pub mark: Colour,
    pub hide: Vec<String>,
}

impl Default for Paint {
    fn default() -> Self {
        // Every element starts with one of these, so it doesn't build a theme.
        Self {
            look: Look::Card,
            shape: Shape::Box,
            dash: Dash::Solid,
            texture: Texture::None,
            opacity: 1.0,
            fill: "#FFFFFF".into(),
            border: "#C5CED6".into(),
            ink: "#18242F".into(),
            muted: "#566472".into(),
            accent: "#0A5C8F".into(),
            glyph: "#0A5C8F".into(),
            mark: String::new(),
            hide: vec![],
        }
    }
}

impl Paint {
    pub fn hides(&self, part: &str) -> bool {
        self.hide.iter().any(|h| h == part)
    }
}

fn tint(fill: &str, ink: &str) -> Tint {
    Tint { fill: fill.into(), ink: ink.into() }
}

impl Default for Theme {
    fn default() -> Self {
        let stroke = |colour: &str, width, dash| Stroke { colour: colour.into(), width, dash };
        Self {
            paper: "#FFFFFF".into(),
            ink: "#18242F".into(),
            muted: "#566472".into(),
            border: "#C5CED6".into(),
            card: "#FFFFFF".into(),
            surfaces: ["#F4F6F8".into(), "#E9EDF1".into()],
            glyph: "#0A5C8F".into(),
            badge: "#18242F".into(),
            on_badge: "#FFFFFF".into(),
            lines: [stroke("#4A5966", 1.5, Dash::Solid), stroke("#0A6FB5", 2.0, Dash::Solid), stroke("#8045A8", 1.5, Dash::Dashed), stroke("#6B7782", 1.5, Dash::Dotted)],
            bands: [
                ("intent", tint("#F9EDEA", "#8F3A28")),
                ("business", tint("#FAF3E6", "#7A5200")),
                ("application", tint("#EAF3EE", "#1C6245")),
                ("data", tint("#E8F0F8", "#0A5585")),
                ("platform", tint("#EDEEF1", "#474E5C")),
                ("governance", tint("#F4ECF5", "#6B3880")),
            ]
            .map(|(k, v)| (k.to_string(), v))
            .into(),
            regions: vec![
                tint("#DCEBDD", "#4C7A55"),
                tint("#F6E7C8", "#8F6A1E"),
                tint("#DDE6F3", "#4B6A98"),
                tint("#F1DFE4", "#93506A"),
                tint("#DDEDEE", "#3E7A80"),
                tint("#E9E3F1", "#6C5795"),
            ],
            radius: 6.0,
            compact: false,
            sans: "Mermarch Sans, Source Sans 3, Helvetica, Arial, sans-serif".into(),
            mono: "Mermarch Mono, JetBrains Mono, Menlo, monospace".into(),
            fonts: [None, None, None],
            italic: None,
            interact: Interact::default(),
            clear: false,
            frame: Frame::default(),
            rules: vec![],
        }
    }
}

impl Theme {
    pub fn line(&self, l: Line) -> &Stroke {
        &self.lines[l as usize]
    }
}

/// One thing a theme file or a drawing sets, already checked on its own.
#[derive(Clone, Debug)]
pub enum Change {
    /// `paper`, `ink`, `muted`, `border`, `card`, `glyph` or `badge`.
    Colour(String, Colour),
    Surfaces([Colour; 2]),
    Regions(Vec<Colour>),
    Layer(String, Colour),
    Radius(f64),
    Compact(bool),
    /// Files are paths inside the project.
    Font {
        mono: bool,
        name: String,
        files: Vec<String>,
        at: Span,
    },
    LineColour(Line, Colour),
    LineWidth(Line, f64),
    LineDash(Line, Dash),
    Interact(String, String),
    /// Whether to leave out the page behind the drawing.
    Clear(bool),
    FrameColour(Colour),
    /// `width`, `radius` or `margin`.
    FrameSize(String, f64),
}

/// Changes and style rules in the order they were read.
#[derive(Default)]
pub(crate) struct Read {
    pub changes: Vec<Change>,
    pub styles: Vec<StyleRule>,
}

const PRESETS: &[(&str, &str)] = &[
    ("clean", ""),
    ("blueprint", include_str!("../themes/blueprint.mermarch")),
    ("dark", include_str!("../themes/dark.mermarch")),
    ("print", include_str!("../themes/print.mermarch")),
    ("soft", include_str!("../themes/soft.mermarch")),
];

/// The themes that come with the tool.
pub fn presets() -> impl Iterator<Item = &'static str> {
    PRESETS.iter().map(|p| p.0)
}

const LARGEST: usize = 1 << 20;
const LARGEST_FONT: usize = 8 << 20;
/// Every element is matched against the rules that could apply to it.
const MOST_RULES: usize = 1000;

pub fn colour(v: &str, at: &Span) -> Result<Colour> {
    if v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(v.into());
    }
    fail("E501", at, format!("`{v}` isn't a colour. Write one like \"#0A6FB5\", or a name set with `let`"))
}

fn number(name: &str, v: &str, at: &Span, low: f64, high: f64) -> Result<f64> {
    match v.parse() {
        Ok(n) if (low..=high).contains(&n) => Ok(n),
        _ => fail("E204", at, format!("`{name}` needs a number from {low} to {high}")),
    }
}

fn word(name: &str, v: &str, at: &Span, words: &[&str]) -> Result<()> {
    one_of(name, v, at, words.contains(&v).then_some(()), words)
}

/// Refuses a setting that's in one block twice, because only one could count.
/// `key` leaves out what can repeat.
pub(crate) fn once<'a>(body: &'a [Stmt], key: impl Fn(&'a str, &'a [Expr]) -> Option<String>) -> Result<()> {
    let mut seen: BTreeMap<String, &Span> = BTreeMap::new();
    for s in body {
        let Node::Set { name, args, .. } = &s.node else { continue };
        if let Some(old) = key(name, args).and_then(|k| seen.insert(k, &s.at)) {
            return fail("E206", &s.at, format!("`{name}` is already set at {old}"));
        }
    }
    Ok(())
}

/// The lines of a block that holds only settings with one value each.
fn pairs<'a>(body: &'a [Stmt], cx: Cx, what: &str) -> Result<Vec<(&'a str, &'a Span, String)>> {
    once(body, |name, _| Some(name.replace("color", "colour")))?;
    let read = |s: &'a Stmt| match &s.node {
        Node::Set { name, args, body: None } if args.len() == 1 => Ok((name.as_str(), &s.at, text(&args[0], cx)?)),
        Node::Set { name, .. } => fail("E214", &s.at, format!("`{name}` takes one value")),
        _ => fail("E214", &s.at, format!("{what} holds only settings, with `for` and `if` outside it")),
    };
    body.iter().map(read).collect()
}

/// Reads one line of a theme, or of what a drawing says about its looks.
/// `dir` is the folder that font files are named from.
pub(crate) fn setting(s: &Stmt, cx: Cx, dir: &str, out: &mut Read) -> Result<()> {
    let Node::Set { name, args, body } = &s.node else {
        return fail("E502", &s.at, "a theme can't hold elements or connections");
    };
    let at = &s.at;
    let v: Vec<String> = args.iter().map(|a| text(a, cx)).collect::<Result<_>>()?;
    if body.is_some() && !matches!(name.as_str(), "line" | "style" | "interact" | "frame") {
        return fail("E214", at, format!("`{name}` doesn't take a block"));
    }
    let count = |low: usize, high: usize, what: &str| {
        if (low..=high).contains(&v.len()) { Ok(()) } else { fail("E214", at, format!("`{name}` needs {what}")) }
    };
    let (block, body) = (body.is_some(), body.as_deref().unwrap_or(&[]));
    match name.as_str() {
        "paper" | "ink" | "muted" | "border" | "card" | "glyph" | "badge" => {
            count(1, 1, "one colour")?;
            out.changes.push(Change::Colour(name.clone(), colour(&v[0], at)?));
        }
        "background" => {
            count(1, 1, "`paper` or `none`")?;
            if v[0].starts_with('#') {
                return fail("E205", at, format!("`background` can be paper or none. For a colour, write `paper \"{}\"`", v[0]));
            }
            word(name, &v[0], at, &["paper", "none"])?;
            out.changes.push(Change::Clear(v[0] == "none"));
        }
        "frame" => {
            if body.is_empty() || !v.is_empty() {
                return fail("E214", at, "write `frame { border \"#0A6FB5\"; width 2; margin 32 }`");
            }
            for (k, at, v) in pairs(body, cx, "`frame`")? {
                out.changes.push(match k {
                    "border" => Change::FrameColour(colour(&v, at)?),
                    "width" => Change::FrameSize(k.into(), number(k, &v, at, 0.5, 6.0)?),
                    "radius" => Change::FrameSize(k.into(), number(k, &v, at, 0.0, 24.0)?),
                    "margin" => Change::FrameSize(k.into(), number(k, &v, at, 8.0, 96.0)?),
                    _ => return unknown("`frame`", k, at, &["border", "width", "radius", "margin"]),
                });
            }
        }
        "surfaces" => {
            count(2, 2, "two colours, for containers and the containers inside them")?;
            out.changes.push(Change::Surfaces([colour(&v[0], at)?, colour(&v[1], at)?]));
        }
        "regions" => {
            count(1, 24, "one or more colours, 24 at most")?;
            out.changes.push(Change::Regions(v.iter().map(|c| colour(c, at)).collect::<Result<_>>()?));
        }
        "layer" => {
            count(2, 2, "a layer and a colour, such as `layer data \"#0A5585\"`")?;
            word(name, &v[0], at, LAYERS)?;
            out.changes.push(Change::Layer(v[0].clone(), colour(&v[1], at)?));
        }
        "radius" => {
            count(1, 1, "a number from 0 to 16")?;
            out.changes.push(Change::Radius(number(name, &v[0], at, 0.0, 16.0)?));
        }
        "density" => {
            count(1, 1, "`normal` or `compact`")?;
            word(name, &v[0], at, &["normal", "compact"])?;
            out.changes.push(Change::Compact(v[0] == "compact"));
        }
        "font" => out.changes.push(font(&v, at, dir)?),
        "line" => {
            count(1, 1, "a line style and a block, such as `line data { width 2 }`")?;
            stroke(&v[0], at, body, cx, &mut out.changes)?;
        }
        "interact" => {
            if body.is_empty() || !v.is_empty() {
                return fail("E214", at, "write `interact { flow hover; tooltips full }`");
            }
            touch(body, cx, &mut out.changes)?;
        }
        "style" => {
            if !block {
                return fail("E214", at, "`style` needs a block here, such as `style dataset { look bar }`");
            }
            let rule = style(&v, at, body, cx)?;
            if out.styles.len() >= MOST_RULES {
                return fail("E502", at, format!("there are more than {MOST_RULES} style rules here"));
            }
            out.styles.push(rule);
        }
        "extends" => return fail("E502", at, "`extends` goes first in a theme file. In a drawing, write the base after `theme`, such as `theme dark { ... }`"),
        _ => {
            const ALL: &[&str] = &[
                "paper",
                "ink",
                "muted",
                "border",
                "card",
                "glyph",
                "badge",
                "surfaces",
                "font",
                "radius",
                "density",
                "line",
                "layer",
                "regions",
                "style",
                "interact",
                "background",
                "frame",
                "extends",
            ];
            return Err(Box::new(Diagnostic::error("E502", at, format!("a theme can't set `{name}`")).suggest(closest(name, ALL.iter().copied()))));
        }
    }
    Ok(())
}

fn plain_font(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "_ ,.'-".contains(c))
}

fn font(v: &[String], at: &Span, dir: &str) -> Result<Change> {
    let mono = v.first().is_some_and(|w| w == "mono");
    let right = match v.first().map(String::as_str) {
        Some("sans") => matches!(v.len(), 2 | 4 | 5),
        Some("mono") => matches!(v.len(), 2 | 3),
        _ => false,
    };
    if !right {
        return fail(
            "E214",
            at,
            "write `font sans \"Name\" \"regular.ttf\" \"semibold.ttf\"`, with an italic file after them if you have one, or `font mono \"Name\" \"regular.ttf\"`",
        );
    }
    if !plain_font(&v[1]) {
        return fail("E502", at, format!("`{}` isn't a plain font name", v[1]));
    }
    let file = |f: &String| join(dir, f).map_or_else(|| fail("E211", at, format!("`{f}` is outside the project folder")), Ok);
    Ok(Change::Font { mono, name: v[1].clone(), files: v[2..].iter().map(file).collect::<Result<_>>()?, at: at.clone() })
}

fn stroke(name: &str, at: &Span, body: &[Stmt], cx: Cx, out: &mut Vec<Change>) -> Result<()> {
    let l = one_of("line", name, at, line(name), crate::kinds::LINES)?;
    if body.is_empty() {
        return fail("E214", at, format!("`line {name}` needs a block with `colour`, `width` or `dash`"));
    }
    for (k, at, v) in pairs(body, cx, "a line block")? {
        out.push(match k {
            "colour" | "color" => Change::LineColour(l, colour(&v, at)?),
            "width" => Change::LineWidth(l, number(k, &v, at, 0.75, 4.0)?),
            "dash" => Change::LineDash(l, one_of(k, &v, at, Dash::read(&v), Dash::WORDS)?),
            _ => return unknown("a line", k, at, &["colour", "width", "dash"]),
        });
    }
    Ok(())
}

fn unknown<T>(what: &str, k: &str, at: &Span, all: &[&str]) -> Result<T> {
    let say = format!("{what} can set {}, not `{k}`", all.join(", "));
    Err(Box::new(Diagnostic::error("E216", at, say).suggest(closest(k, all.iter().copied()))))
}

fn touch(body: &[Stmt], cx: Cx, out: &mut Vec<Change>) -> Result<()> {
    for (k, at, v) in pairs(body, cx, "`interact`")? {
        match k {
            "tooltips" => word(k, &v, at, &["full", "brief", "off"])?,
            "flow" => word(k, &v, at, &["hover", "always", "off"])?,
            "highlight" => word(k, &v, at, &["on", "off"])?,
            "speed" => word(k, &v, at, &["slow", "normal", "fast"])?,
            "reach" if v == "all" || v.parse::<u32>().is_ok_and(|n| n > 0) => {}
            "reach" => return fail("E204", at, "`reach` needs a number of steps, or `all`"),
            _ => return unknown("`interact`", k, at, &["tooltips", "flow", "highlight", "reach", "speed"]),
        }
        out.push(Change::Interact(k.into(), v));
    }
    Ok(())
}

impl Interact {
    pub(crate) fn set(&mut self, k: &str, v: &str) {
        match k {
            "tooltips" => self.tooltips = v.into(),
            "flow" => self.flow = v.into(),
            "highlight" => self.highlight = v.into(),
            "speed" => self.speed = v.into(),
            _ => self.reach = v.parse().unwrap_or(0),
        }
    }
}

const FIELDS: &[&str] = &["tag", "layer", "status", "domain", "owner", "tone"];

fn style(v: &[String], at: &Span, body: &[Stmt], cx: Cx) -> Result<StyleRule> {
    let (field, value) = match v {
        [name] if name == "all" || name == "containers" => (name.as_str(), ""),
        [name] if name == "azure" || kind(name).is_some() => ("kind", name.as_str()),
        [name] => ("name", name.as_str()),
        [one, two] if kind(one).is_some() && kind(two).is_some() => {
            return fail("E214", at, format!("`style` takes one kind, so write `style {one} {{ ... }}` and `style {two} {{ ... }}`"));
        }
        [field, name] if field == "kind" => return fail("E214", at, format!("write `style {name} {{ ... }}`, without `kind`")),
        [field, value] => {
            one_of("style", field, at, FIELDS.contains(&field.as_str()).then_some(()), FIELDS)?;
            let words = match field.as_str() {
                "layer" => LAYERS,
                "status" => Status::WORDS,
                "tone" => Tone::WORDS,
                _ => &[],
            };
            // An empty one is for elements that don't say.
            if !words.is_empty() && !value.is_empty() {
                word(&format!("style {field}"), value, at, words)?;
            }
            (field.as_str(), value.as_str())
        }
        _ => return fail("E214", at, "write `style dataset { ... }`, `style tag \"name\" { ... }` or a name of your own"),
    };
    let mut r = StyleRule { field: field.into(), value: value.into(), style: Style::default(), key: String::new(), at: at.clone() };
    let s = &mut r.style;
    once(body, |name, _| Some(name.into()))?;
    let mut rest = Vec::new();
    for b in body {
        match &b.node {
            Node::Set { name, args, body: None } if name == "hide" => {
                let mut list = Vec::new();
                for a in args {
                    let h = text(a, cx)?;
                    word(name, &h, &b.at, &["icon", "detail", "meta", "nothing"])?;
                    if h != "nothing" && !list.contains(&h) {
                        list.push(h);
                    }
                }
                s.hide = Some(list);
            }
            _ => rest.push(b.clone()),
        }
    }
    for (k, at, v) in pairs(&rest, cx, "a style block")? {
        match k {
            "look" => s.look = Some(one_of(k, &v, at, Look::read(&v), Look::WORDS)?),
            "shape" => s.shape = Some(one_of(k, &v, at, Shape::read(&v), Shape::WORDS)?),
            "dash" => s.dash = Some(one_of(k, &v, at, Dash::read(&v), Dash::WORDS)?),
            "texture" => s.texture = Some(one_of(k, &v, at, Texture::read(&v), Texture::WORDS)?),
            "opacity" => s.opacity = Some(number(k, &v, at, 0.1, 1.0)?),
            "icon" => s.icon = v,
            "key" => r.key = v,
            "fill" => s.fill = colour(&v, at)?,
            "border" => s.border = colour(&v, at)?,
            "ink" => s.ink = colour(&v, at)?,
            "accent" => s.accent = colour(&v, at)?,
            _ => return unknown("a style", k, at, &["look", "shape", "fill", "border", "ink", "accent", "dash", "texture", "opacity", "icon", "hide", "key"]),
        }
    }
    Ok(r)
}

/// Reads theme files, following `extends`.
struct Files<'a> {
    loader: &'a dyn Loader,
    /// Files being extended, to catch loops.
    chain: Vec<String>,
    read: Read,
    bad: Vec<Diagnostic>,
    steps: Steps,
}

impl Files<'_> {
    fn open(&mut self, name: &str, dir: &str, at: &Span) -> Result<()> {
        if matches!(name, "" | "default" | "clean") {
            return Ok(());
        }
        if let Some(p) = PRESETS.iter().find(|p| p.0 == name) {
            self.file(name, p.1, dir);
            return Ok(());
        }
        let last = name.rsplit('/').next().unwrap_or(name);
        if !last.contains('.') {
            let near = closest(name, presets());
            let hint = if near.is_none() { format!(". Use {} or a file name", presets().collect::<Vec<_>>().join(", ")) } else { String::new() };
            return Err(Box::new(Diagnostic::error("E500", at, format!("there's no theme called `{name}`{hint}")).suggest(near)));
        }
        let Some(path) = join(dir, name) else {
            return fail("E211", at, format!("`{name}` is outside the project folder"));
        };
        if self.chain.len() > 8 || self.chain.contains(&path) {
            return fail("E504", at, format!("the theme `{name}` extends itself"));
        }
        let Some(src) = self.loader.load(&path) else {
            return fail("E500", at, format!("can't read the theme `{name}`"));
        };
        if src.len() > LARGEST {
            return fail("E500", at, format!("the theme `{name}` is too large"));
        }
        if name.ends_with(".json") {
            return self.json(&path, &src);
        }
        self.chain.push(path.clone());
        self.file(&path, &src, folder(&path));
        self.chain.pop();
        Ok(())
    }

    fn file(&mut self, path: &str, src: &str, dir: &str) {
        let (stmts, bad) = syntax::parse_theme(path, src);
        self.bad.extend(bad);
        self.run(&stmts, &Env::default(), dir, true);
    }

    fn run(&mut self, stmts: &[Stmt], env: &Env, dir: &str, top: bool) {
        let env = lets(stmts, Cx { env, steps: &self.steps, m: None, links: None, walls: None }, &mut self.bad);
        let mut first = top;
        for s in stmts {
            if let Err(e) = self.steps.spend(1, &s.at) {
                self.note(*e);
                return;
            }
            let r = self.stmt(s, &env, dir, first);
            first &= matches!(s.node, Node::Let { .. });
            if let Err(e) = r {
                self.note(*e);
            }
        }
    }

    fn note(&mut self, e: Diagnostic) {
        if self.steps.news(&e) {
            self.bad.push(e);
        }
    }

    fn stmt(&mut self, s: &Stmt, env: &Env, dir: &str, first: bool) -> Result<()> {
        let cx = Cx { env, steps: &self.steps, m: None, links: None, walls: None };
        match &s.node {
            Node::Let { .. } => Ok(()),
            Node::For { var, list, cond, body } => {
                for inner in bind(var, list, cx, &s.at)? {
                    self.steps.spend(1 + env.len() / 32, &s.at)?;
                    if let Some(c) = cond
                        && !truth(c, Cx { env: &inner, steps: &self.steps, m: None, links: None, walls: None })?
                    {
                        continue;
                    }
                    self.run(body, &inner, dir, false);
                }
                Ok(())
            }
            Node::If { arms, other } => {
                let mut body = other;
                for (test, then) in arms {
                    if truth(test, cx)? {
                        body = then;
                        break;
                    }
                }
                self.run(body, env, dir, false);
                Ok(())
            }
            Node::Set { name, args, body } if name == "extends" => {
                if !first {
                    return fail("E502", &s.at, "`extends` goes first, because later lines change what it brings in");
                }
                let ([one], None) = (&args[..], body) else {
                    return fail("E214", &s.at, "`extends` takes one value");
                };
                self.open(&text(one, cx)?, dir, &s.at)
            }
            _ => setting(s, cx, dir, &mut self.read),
        }
    }

    /// The older form of a theme: colours and font names in JSON.
    fn json(&mut self, path: &str, src: &str) -> Result<()> {
        let all = syntax::parse_value(path, src)?;
        let Value::Record(all) = all.value else {
            return fail("E502", &all.at, "a JSON theme is one object, such as {\"ink\": \"#18242F\"}");
        };
        for (k, e) in &all {
            let one = |v: &Value| match v {
                Value::Str(p) => match &p[..] {
                    [Part::Text(s)] => Ok(s.clone()),
                    _ => fail("E203", &e.at, format!("`{k}` needs plain text")),
                },
                _ => fail("E203", &e.at, format!("`{k}` needs text in quotes")),
            };
            self.read.changes.push(match (k.as_str(), &e.value) {
                ("paper" | "ink" | "muted" | "border" | "card" | "glyph" | "badge", v) => Change::Colour(k.clone(), colour(&one(v)?, &e.at)?),
                ("request" | "data" | "access" | "operations", v) => Change::LineColour(line(k).unwrap_or(Line::Request), colour(&one(v)?, &e.at)?),
                ("sans" | "mono", v) => font(&[k.clone(), one(v)?], &e.at, "")?,
                ("surfaces", Value::List(l)) if l.len() == 2 => Change::Surfaces([colour(&one(&l[0].value)?, &e.at)?, colour(&one(&l[1].value)?, &e.at)?]),
                ("surfaces", _) => return fail("E214", &e.at, "`surfaces` needs two colours in a list"),
                _ => return fail("E502", &e.at, format!("a JSON theme can't set `{k}`")),
            });
        }
        Ok(())
    }
}

pub(crate) fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |d| d.0)
}

/// A theme while changes go into it. Tints are worked out last, because they
/// depend on the paper.
#[derive(Default)]
struct Build {
    t: Theme,
    layers: BTreeMap<String, Colour>,
    areas: Vec<Colour>,
}

impl Build {
    fn apply(&mut self, c: &Change, loader: &dyn Loader) -> Result<()> {
        let t = &mut self.t;
        match c {
            Change::Colour(k, v) => {
                *match k.as_str() {
                    "paper" => &mut t.paper,
                    "ink" => &mut t.ink,
                    "muted" => &mut t.muted,
                    "border" => &mut t.border,
                    "card" => &mut t.card,
                    "glyph" => &mut t.glyph,
                    _ => &mut t.badge,
                } = v.clone()
            }
            Change::Surfaces(v) => t.surfaces = v.clone(),
            Change::Regions(v) => self.areas = v.clone(),
            Change::Layer(k, v) => drop(self.layers.insert(k.clone(), v.clone())),
            Change::Radius(v) => t.radius = *v,
            Change::Compact(v) => t.compact = *v,
            Change::LineColour(l, v) => t.lines[*l as usize].colour = v.clone(),
            Change::LineWidth(l, v) => t.lines[*l as usize].width = *v,
            Change::LineDash(l, v) => t.lines[*l as usize].dash = *v,
            Change::Interact(k, v) => t.interact.set(k, v),
            Change::Clear(v) => t.clear = *v,
            Change::FrameColour(v) => t.frame.border = v.clone(),
            Change::FrameSize(k, v) => {
                *match k.as_str() {
                    "width" => &mut t.frame.width,
                    "radius" => &mut t.frame.radius,
                    _ => &mut t.frame.margin,
                } = *v
            }
            Change::Font { mono, name, files, at } => {
                let mut got = [None, None, None];
                for (to, f) in got.iter_mut().zip(files) {
                    *to = Some(Arc::new(font_file(f, at, loader)?));
                }
                let [a, b, c] = got;
                if *mono {
                    (t.mono, t.fonts[2]) = (name.clone(), a);
                } else {
                    (t.sans, t.fonts[0], t.fonts[1], t.italic) = (name.clone(), a, b, c);
                }
            }
        }
        Ok(())
    }

    fn finish(mut self, at: &Span) -> std::result::Result<Theme, Vec<Diagnostic>> {
        let t = &mut self.t;
        for (k, c) in &self.layers {
            t.bands.insert(k.clone(), Tint { fill: mix(&t.paper, c, 0.1), ink: c.clone() });
        }
        if !self.areas.is_empty() {
            t.regions = self.areas.iter().map(|c| Tint { fill: mix(&t.paper, c, 0.22), ink: c.clone() }).collect();
        }
        t.on_badge = on(&t.badge).into();
        let bad = faults(t);
        if bad.is_empty() {
            return Ok(self.t);
        }
        Err(bad.into_iter().map(|b| Diagnostic::error("E503", at, format!("this theme is hard to read: {b}"))).collect())
    }
}

fn font_file(path: &str, at: &Span, loader: &dyn Loader) -> Result<Vec<u8>> {
    let Some(b) = loader.bytes(path) else {
        return fail("E500", at, format!("can't read the font `{path}`"));
    };
    if b.len() > LARGEST_FONT {
        return fail("E500", at, format!("the font `{path}` is too large"));
    }
    if ![&b"\0\x01\0\0"[..], b"OTTO", b"true"].iter().any(|m| b.starts_with(m)) {
        return fail("E500", at, format!("`{path}` isn't a TTF or OTF font"));
    }
    Ok(b)
}

/// What would make a drawing hard to read. One line for each colour.
fn faults(t: &Theme) -> Vec<String> {
    let mut out = Vec::new();
    let mut need = |what: &str, c: &str, on: &[&str], least: f64| {
        if let Some((bg, r)) = on.iter().map(|b| (b, contrast(c, b))).find(|x| x.1 < least) {
            out.push(format!("{what} {c} on {bg} has contrast {r:.1}, it needs {least}"));
        }
    };
    let all = [t.paper.as_str(), &t.card, &t.surfaces[0], &t.surfaces[1]];
    let bands: Vec<&str> = LAYERS.iter().filter_map(|l| t.bands.get(*l)).map(|b| b.fill.as_str()).collect();
    let regions: Vec<&str> = t.regions.iter().map(|r| r.fill.as_str()).collect();
    need("ink", &t.ink, &[&all[..], &regions].concat(), 4.5);
    need("muted", &t.muted, &[&all[..], &bands].concat(), 4.5);
    need("glyph", &t.glyph, &all, 3.0);
    for l in Line::ALL {
        need(&format!("the {} line", l.name().to_lowercase()), &t.line(l).colour, &all, 3.0);
    }
    for (l, b) in &t.bands {
        need(&format!("layer {l}"), &b.ink, &[&b.fill], 4.5);
    }
    for r in &t.regions {
        need("region", &r.ink, &[&t.paper], 3.0);
    }
    // Lines must differ without colour, for print and colour blindness.
    for (i, a) in Line::ALL.into_iter().enumerate() {
        for b in &Line::ALL[i + 1..] {
            let (x, y) = (t.line(a), t.line(*b));
            if x.dash == y.dash && (x.width - y.width).abs() < 0.5 - 1e-9 {
                let (a, b) = (a.name().to_lowercase(), b.name().to_lowercase());
                out.push(format!("{a} and {b} lines differ only in colour, change the dash or make the widths differ by 0.5"));
            }
        }
    }
    out
}

/// Reads a preset, a theme file or the older JSON form.
pub fn load(name: &str, dir: &str, loader: &dyn Loader) -> std::result::Result<Theme, Vec<Diagnostic>> {
    let at = Span { file: name.into(), line: 1, col: 1, len: 0 };
    build(name, dir, &at, loader)?.finish(&at)
}

fn build(name: &str, dir: &str, at: &Span, loader: &dyn Loader) -> std::result::Result<Build, Vec<Diagnostic>> {
    let mut f = Files { loader, chain: vec![], read: Read::default(), bad: vec![], steps: Steps::default() };
    if let Err(e) = f.open(name, dir, at) {
        f.bad.push(*e);
    }
    let mut b = Build::default();
    b.t.rules = f.read.styles;
    amend(&mut b, &f.read.changes, loader, &mut f.bad);
    if f.bad.is_empty() { Ok(b) } else { Err(f.bad) }
}

fn amend<'a>(b: &mut Build, changes: impl IntoIterator<Item = &'a Change>, loader: &dyn Loader, bad: &mut Vec<Diagnostic>) {
    for c in changes {
        if let Err(e) = b.apply(c, loader) {
            bad.push(*e);
        }
    }
}

/// Picks the theme for a drawing. One asked for on the command line replaces
/// the drawing's own, but the drawing's style rules and `interact` stay.
pub fn choose(m: &Model, asked: Option<&str>, fallback: Option<&str>, loader: &dyn Loader) -> std::result::Result<Theme, Vec<Diagnostic>> {
    choose_with(m, asked, fallback, &[], loader)
}

/// The same with changes of the caller's own, which have the last word.
pub fn choose_with(m: &Model, asked: Option<&str>, fallback: Option<&str>, last: &[Change], loader: &dyn Loader) -> std::result::Result<Theme, Vec<Diagnostic>> {
    let plain = |name: &str| Span { file: name.into(), line: 1, col: 1, len: 0 };
    let (name, at) = match (asked.filter(|a| !a.is_empty()), &m.ask.theme) {
        (Some(a), _) => (a, plain(a)),
        (_, Some((own, at))) => (own.as_str(), at.clone()),
        _ => {
            let f = fallback.unwrap_or_default();
            (f, plain(f))
        }
    };
    let own = asked.is_none_or(str::is_empty);
    // A change in the drawing is what broke a theme that was fine without it.
    let blame = m.ask.changed.clone().filter(|_| own).unwrap_or(at.clone());
    let dir = if own && m.ask.theme.is_some() { folder(&at.file) } else { "" };
    let mut b = build(name, dir, &at, loader)?;
    let mut bad = Vec::new();
    amend(&mut b, m.ask.changes.iter().filter(|c| own || matches!(c, Change::Interact(..))).chain(last), loader, &mut bad);
    b.t.rules.extend(m.ask.styles.iter().cloned());
    if !bad.is_empty() {
        return Err(bad);
    }
    b.finish(&blame)
}

/// Everything that decides an element's paint: whether it's a container, the
/// rules that match it, and its own look, shape and icon.
type Match = (bool, Vec<usize>, Option<Look>, Option<Shape>, String);

/// Rules apply in this order, then in the order they were written.
const ORDER: &[&str] = &["all", "containers", "kind", "layer", "domain", "owner", "tone", "tag", "status", "name"];

/// Settles the paint of every element in a view, and the legend's keys.
pub fn dress(m: &mut Model, t: &Theme) -> Vec<Diagnostic> {
    let mut bad = Vec::new();
    let mut rules: Vec<&StyleRule> = t.rules.iter().collect();
    let kinds = m.kinds.clone();
    // A kind the drawing declares looks like a named style until now.
    let field = |r: &StyleRule| if r.field == "name" && kinds.get(&r.value).is_some() { "kind".to_string() } else { r.field.clone() };
    rules.sort_by_key(|r| ORDER.iter().position(|o| *o == field(r)));
    let fields: Vec<String> = rules.iter().map(|r| field(r)).collect();
    let mut by: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
    for (i, r) in rules.iter().enumerate() {
        by.entry((&fields[i], &r.value)).or_default().push(i);
    }
    let names: BTreeSet<&str> = rules.iter().zip(&fields).filter(|r| *r.1 == "name").map(|r| r.0.value.as_str()).collect();
    let mut used = vec![false; rules.len()];
    let mut hunts = 0;
    // Most elements share a few combinations of rules.
    let mut done: BTreeMap<Match, (Paint, String)> = BTreeMap::new();
    let rows = !m.ask.show.is_empty();
    // Finds the paint of one element, and the icon it has.
    let mut paint = |e: &Element, bad: &mut Vec<Diagnostic>| {
        let inside = !e.is_leaf();
        for (want, at) in e.style.names.iter().zip(&e.styled).filter(|w| !names.contains(w.0.as_str())) {
            let mut say = format!("`{}` uses a style called `{want}`, which isn't defined", e.path);
            let rule = kind(want).is_some() || kinds.get(want).is_some() || matches!(want.as_str(), "all" | "containers");
            if rule {
                say += &format!(". `style {want}` goes by what an element is, so one to ask for needs a name of its own");
            }
            let near = if rule { None } else { near(&mut hunts, want, names.len(), names.iter().copied()) };
            bad.push(Diagnostic::error("E505", at, say).suggest(near));
        }
        let mut hits: Vec<usize> = Vec::new();
        let mut look_up = |field: &str, value: &str| hits.extend(by.get(&(field, value)).into_iter().flatten());
        look_up(if inside { "containers" } else { "all" }, "");
        // Closing a container makes it a card, and it's still a container.
        if e.hidden > 0 {
            look_up("containers", "");
        }
        kinds.chain(&e.kind).take_while(|k| !k.core).for_each(|k| look_up("kind", &k.name));
        let mut k = if e.base.is_empty() { e.kind.as_str() } else { e.base };
        loop {
            look_up("kind", k);
            match k.rsplit_once('.') {
                Some((up, _)) => k = up,
                None => break,
            }
        }
        if !inside {
            look_up("layer", &e.layer);
            look_up("domain", &e.domain);
            look_up("owner", &e.owner);
        }
        look_up("tone", e.tone.map_or("", |t| t.word()));
        // Rules call a card without a status live, and so does a style. A
        // container is coloured only when it says so itself.
        let card = !inside && e.hidden == 0 && ![ENTITY, TERM].iter().any(|w| e.path.starts_with(w));
        look_up("status", e.status.or(card.then_some(Status::Live)).map_or("", |s| s.word()));
        e.tags.iter().for_each(|t| look_up("tag", t));
        e.style.names.iter().for_each(|n| look_up("name", n));
        // These are words of the language and not kinds, so they read as names.
        for word in [ENTITY, TERM] {
            if e.path.starts_with(word) {
                look_up("name", word.trim_end_matches(':'));
            }
        }
        hits.sort_unstable();
        hits.dedup();
        let key = (inside, hits, e.style.look, e.style.shape, e.style.icon.clone());
        if !done.contains_key(&key) {
            let mut s = Style::default();
            let mut from = &e.at;
            for &i in &key.1 {
                used[i] = true;
                add(&mut s, &rules[i].style);
                if !rules[i].style.ink.is_empty() || !rules[i].style.fill.is_empty() {
                    from = &rules[i].at;
                }
            }
            add(&mut s, &e.style);
            if inside {
                // Containers keep one shape, so the way things nest stays clear.
                (s.look, s.shape, s.hide) = (None, None, None);
            }
            let (p, wrong) = settle(&s, t, inside);
            bad.extend(wrong.map(|w| Diagnostic::error("E503", from, w)));
            done.insert(key.clone(), (p, s.icon));
        }
        let (mut paint, icon) = done[&key].clone();
        // What's there without a style is the icon of its kind.
        let icon = if icon.is_empty() { e.icon.clone() } else { icon };
        // Without an icon there'd be nothing to draw, and a list or a picture
        // needs an edge round it.
        let listed = rows && !(e.fields.is_empty() && e.formula.is_empty());
        if paint.look == Look::Icon && (listed || e.picture.is_some() || paint.hides("icon") || (icon.is_empty() && e.glyph().is_empty())) {
            paint.look = Look::Card;
            for (to, from) in [(&mut paint.fill, &t.card), (&mut paint.border, &t.border)] {
                if to.is_empty() {
                    to.clone_from(from);
                }
            }
        }
        (paint, icon)
    };
    for id in m.walk(ROOT) {
        let (paint, icon) = paint(&m[id], &mut bad);
        (m[id].paint, m[id].icon) = (paint, icon);
    }
    m.cards.clear();
    // Two views make cards of their own from these, after this.
    let cards: Vec<Element> = match m.ask.view {
        Some(View::Entities) => {
            m.entities.iter().map(|n| Element { path: entity_id(&n.name), owner: n.owner.clone(), domain: n.domain.clone(), at: n.at.clone(), ..card() }).collect()
        }
        Some(View::Meaning) => m.terms.iter().map(|n| Element { path: term_id(&n.name), owner: n.owner.clone(), at: n.at.clone(), ..card() }).collect(),
        _ => vec![],
    };
    for e in cards {
        let (mut paint, _) = paint(&e, &mut bad);
        // They stay round and show their words, unless a style is just for them.
        let word = e.path.split(':').next().unwrap_or_default();
        let own = || t.rules.iter().rev().filter(|r| r.field == "name" && r.value == word);
        paint.shape = own().find_map(|r| r.style.shape).unwrap_or(Shape::Round);
        paint.hide = own().find_map(|r| r.style.hide.clone()).unwrap_or_default();
        m.cards.insert(e.path, paint);
    }
    m.keys.clear();
    for ((r, used), field) in rules.iter().zip(used).zip(&fields) {
        if used && !r.key.is_empty() {
            let (paint, wrong) = settle(&r.style, t, false);
            bad.extend(wrong.map(|w| Diagnostic::error("E503", &r.at, w)));
            m.keys.push(Key { label: r.key.clone(), paint });
        }
        if !used && field == "name" && !word_used(m, &r.value) {
            let near = closest(&r.value, m.kinds.names());
            if near.is_some() && !named(m, &r.value) {
                bad.push(Diagnostic::warning("W501", &r.at, format!("nothing uses the style `{}`", r.value)).suggest(near));
            }
        }
    }
    let mut seen = BTreeSet::new();
    bad.retain(|b| seen.insert((b.at.clone(), b.message.clone())));
    bad
}

fn card() -> Element {
    Element { kind: "box".into(), ..Element::default() }
}

/// Whether it's `entity` or `term`, and the file has some.
fn word_used(m: &Model, name: &str) -> bool {
    (name == "entity" && !m.entities.is_empty()) || (name == "term" && !m.terms.is_empty())
}

fn named(m: &Model, name: &str) -> bool {
    m.elements[1..].iter().any(|e| e.name == name || e.path == name)
}

/// Style rules in the drawing's own file that match nothing in the design.
/// Files that others share have rules for things one drawing lacks.
pub(crate) fn idle(m: &Model, file: &str) -> Vec<Diagnostic> {
    // An environment can add what a rule is for, and a file of only
    // definitions is there for others to include.
    if !m.environments.is_empty() || m.elements.len() < 2 {
        return vec![];
    }
    let all = &m.elements[1..];
    let tags: BTreeSet<&str> = all.iter().flat_map(|e| &e.tags).map(String::as_str).collect();
    let owners: BTreeSet<&str> = all.iter().map(|e| &e.owner).chain(m.entities.iter().map(|n| &n.owner)).chain(m.terms.iter().map(|n| &n.owner)).map(String::as_str).collect();
    let domains: BTreeSet<&str> = all.iter().map(|e| &e.domain).chain(m.entities.iter().map(|n| &n.domain)).map(String::as_str).collect();
    let names: BTreeSet<&str> = all.iter().flat_map(|e| &e.style.names).map(String::as_str).collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for r in m.views.iter().map(|v| &v.ask).chain([&m.ask]).flat_map(|a| a.styles.iter()) {
        let v = r.value.as_str();
        if *r.at.file != *file || v.is_empty() || !seen.insert((&r.at, &r.field, v)) {
            continue;
        }
        let known = match r.field.as_str() {
            "tag" => Some(&tags),
            "owner" => Some(&owners),
            "domain" => Some(&domains),
            _ => None,
        };
        let say = match known {
            Some(all) if all.contains(v) => continue,
            Some(all) => {
                let say = format!("nothing has the {} `{v}`, so this style changes nothing", r.field);
                out.push(Diagnostic::warning("W501", &r.at, say).suggest(closest(v, all.iter().copied())));
                continue;
            }
            None if r.field != "name" || names.contains(v) || word_used(m, v) => continue,
            None if v == "any" => "`any` isn't a style. For every element, write `style all { ... }`".into(),
            None if m.kinds.get(v).is_some() => continue,
            None if tags.contains(v) => format!("nothing uses the style `{v}`. It's a tag here, so write `style tag {} {{ ... }}`", path_part(v)),
            // One that's close to a kind is probably that kind, and `dress` says so.
            None if !named(m, v) && closest(v, m.kinds.names()).is_some() => continue,
            None => format!("nothing uses the style `{v}`. Write `style {0}` inside an element's braces to use it, or `style tag {0} {{ ... }}` for a tag", path_part(v)),
        };
        out.push(Diagnostic::warning("W501", &r.at, say));
    }
    out
}

fn add(s: &mut Style, o: &Style) {
    s.look = o.look.or(s.look);
    s.shape = o.shape.or(s.shape);
    s.dash = o.dash.or(s.dash);
    s.texture = o.texture.or(s.texture);
    s.opacity = o.opacity.or(s.opacity);
    for (to, from) in [(&mut s.icon, &o.icon), (&mut s.fill, &o.fill), (&mut s.border, &o.border), (&mut s.ink, &o.ink), (&mut s.accent, &o.accent)] {
        if !from.is_empty() {
            to.clone_from(from);
        }
    }
    if o.hide.is_some() {
        s.hide.clone_from(&o.hide);
    }
}

/// Fills in what a style leaves open, and keeps text readable. The second
/// part says when the style's own text can't be read.
fn settle(s: &Style, t: &Theme, container: bool) -> (Paint, Option<String>) {
    let or = |a: &Colour, b: &Colour| if a.is_empty() { b.clone() } else { a.clone() };
    let look = s.look.unwrap_or(Look::Card);
    let open = matches!(look, Look::Outline | Look::Plain | Look::Icon);
    let accent = or(&s.accent, &t.glyph);
    let fill = match look {
        Look::Solid => or(&s.fill, &accent),
        _ if open || container => s.fill.clone(),
        _ => or(&s.fill, &t.card),
    };
    let border = or(
        &s.border,
        match look {
            Look::Solid => &fill,
            _ if open => &accent,
            _ => &t.border,
        },
    );
    let bg = match s.opacity {
        _ if fill.is_empty() => t.surfaces[0].clone(),
        // What's behind shows through, so text is checked against the mix.
        Some(o) => mix(&t.surfaces[0], &fill, o),
        None => fill.clone(),
    };
    let mut wrong = None;
    let mut ink = or(&s.ink, &t.ink);
    let r = contrast(&ink, &bg);
    if r < 4.5 {
        if !s.ink.is_empty() {
            wrong = Some(format!("ink {ink} on {bg} has contrast {r:.1}, it needs 4.5. Leave `ink` out to have one chosen"));
        }
        ink = on(&bg).into();
    }
    let mut mark = String::new();
    let mut muted = t.muted.clone();
    if s.texture.is_some_and(|x| x != Texture::None) {
        mark = marks(&bg, &ink, &accent);
        muted.clone_from(&ink);
    } else if contrast(&muted, &bg) < 4.5 {
        muted.clone_from(&ink);
    }
    let glyph = if contrast(&accent, &bg) < 3.0 { ink.clone() } else { accent.clone() };
    let paint = Paint {
        look,
        shape: s.shape.unwrap_or(Shape::Box),
        dash: s.dash.unwrap_or(Dash::Solid),
        texture: s.texture.unwrap_or(Texture::None),
        opacity: s.opacity.unwrap_or(1.0),
        fill,
        border,
        ink,
        muted,
        accent,
        glyph,
        mark,
        hide: s.hide.clone().unwrap_or_default(),
    };
    (paint, wrong)
}

/// Texture marks as strong as they can be with the words still readable.
/// Small text drops its softer colour, which leaves room for stronger marks.
fn marks(bg: &str, ink: &str, accent: &str) -> Colour {
    let to = if contrast(accent, bg) < 1.5 { ink } else { accent };
    for part in [0.24, 0.20, 0.16, 0.12, 0.08] {
        let m = mix(bg, to, part);
        if contrast(ink, &m) >= 4.5 {
            return m;
        }
    }
    // No room on this side, so the marks lean away from the words.
    mix(bg, on(ink), 0.2)
}

/// White or black, whichever reads better on a colour.
pub fn on(bg: &str) -> &'static str {
    if contrast("#FFFFFF", bg) >= 4.5 { "#FFFFFF" } else { "#000000" }
}

fn rgb(c: &str) -> u32 {
    c.get(1..).and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0)
}

/// Moves a colour part of the way towards another.
pub fn mix(a: &str, b: &str, part: f64) -> Colour {
    let (x, y) = (rgb(a), rgb(b));
    let out = [16, 8, 0].iter().fold(0, |out, s| {
        let (p, q) = (f64::from(x >> s & 255), f64::from(y >> s & 255));
        out | ((p + (q - p) * part).round() as u32) << s
    });
    format!("#{out:06X}")
}

/// The WCAG contrast between two colours, 1 to 21.
pub fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Whether a colour is better with light text on it.
pub fn dark(c: &str) -> bool {
    luminance(c) < 0.18
}

fn luminance(c: &str) -> f64 {
    let v = rgb(c);
    let f = |n: u32| {
        let s = f64::from(n & 255) / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    let l = 0.2126 * f(v >> 16) + 0.7152 * f(v >> 8) + 0.0722 * f(v);
    // Maths libraries differ in the last digits, and drawings mustn't.
    (l * 1e9).round() / 1e9
}
