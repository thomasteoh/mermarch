//! What each word of the language means, for hovers and completion.

use crate::outline::{Outline, Sort};
use mermarch_core::kinds::*;
use mermarch_core::{Kinds, PropType};
use std::collections::BTreeSet;

/// Where a setting goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Top,
    Element,
    Both,
    Line,
    Column,
    /// A term, an entity or a class.
    Term,
    View,
    Trace,
    Control,
    Waiver,
    Rule,
    Pattern,
    /// A kind's own settings.
    Kind,
    /// A property of a kind, or something a module is given.
    Prop,
    Decision,
    /// A style.
    Look,
    /// How the interactive page behaves.
    Page,
}

pub struct Setting {
    pub name: &'static str,
    pub place: Where,
    pub about: &'static str,
    /// The words it takes, when those are fixed.
    pub takes: &'static [&'static str],
}

const fn s(name: &'static str, place: Where, about: &'static str, takes: &'static [&'static str]) -> Setting {
    Setting { name, place, about, takes }
}

const VIEWS: &[&str] = &["flow", "layers", "map", "board", "concepts", "entities", "matrix", "transit", "meaning", "focus"];
const YES: &[&str] = &["yes", "no"];

/// What a named view can set for itself, out of what a file can.
const VIEWED: &[&str] = &[
    "title",
    "direction",
    "depth",
    "labels",
    "show",
    "hops",
    "lines",
    "min_text",
    "theme",
    "interact",
    "only",
    "focus",
    "trace",
    "why",
    "follow",
    "use",
    "logo",
    "alt",
    "caption",
    "footer",
    "border",
    "legend",
];

impl Setting {
    /// Whether it can be written in a place.
    pub fn fits(&self, place: Where) -> bool {
        self.place == place
            || (self.place == Where::Both && matches!(place, Where::Top | Where::Element))
            || (matches!(self.place, Where::Top | Where::Both) && place == Where::View && VIEWED.contains(&self.name))
    }
}

pub const SETTINGS: &[Setting] = &[
    s("title", Where::Top, "The title of the drawing", &[]),
    s("direction", Where::Top, "Which way lines run", Direction::WORDS),
    s("depth", Where::Top, "How many levels of containers to open, or `all`", &["all"]),
    s("labels", Where::Top, "Whether line labels sit on the lines or in a numbered key", Labels::WORDS),
    s("show", Where::Top, "What cards list, such as their columns", &["columns", "keys", "formulas", "none"]),
    s("term", Where::Top, "Defines a business term, such as `term revenue \"Revenue\" { means \"...\" }`", &[]),
    s("entity", Where::Top, "Defines something the business counts, such as a customer", &[]),
    s("view", Where::Top, "The type of drawing", VIEWS),
    s("as", Where::View, "The type of drawing", VIEWS),
    s("kind", Where::Top, "Adds a kind of element, such as `kind acme.lake : storage { replication: one_of(LRS, GRS) }`", &[]),
    s("type", Where::Top, "A type that columns share, such as `type money: decimal(18, 2) { unit AUD }`", &[]),
    s("module", Where::Top, "Something to use like a kind, that makes the elements in its block", &[]),
    s("environment", Where::Top, "A set of changes to the design, such as `environment prod { extend core { replication GRS } }`", &[]),
    s("trace", Where::Top, "With a name and a block, a path to follow. Otherwise what feeds an element, or what it feeds, as in `trace sales up`", &["up", "down"]),
    s("rule", Where::Top, "Something that has to hold everywhere, checked on the whole design", &[]),
    s("pattern", Where::Top, "Elements to make wherever a requirement calls for them, once someone chooses it", &[]),
    s("class", Where::Top, "Defines a class of data, such as `class pii \"Personal data\" { owner \"Privacy officer\" }`", &[]),
    s("control", Where::Top, "A clause of a standard, with the rules and elements that meet it", &[]),
    s("waive", Where::Top, "Lets one thing break a rule until a date, as in `waive rule on gold.contacts { because, by, until }`", &[]),
    s("moved", Where::Top, "Says that something has a new name, as in `moved old to new`", &[]),
    s("without", Where::Top, "Leaves elements out of an environment", &[]),
    s("use", Where::Top, "The environment to draw", &[]),
    s("follow", Where::Top, "Numbers the steps of a named trace", &[]),
    s("why", Where::Top, "Keeps only the reasons for an element", &[]),
    s("logo", Where::Top, "A picture at the top of the drawing", &[]),
    s("caption", Where::Top, "Words under the drawing, in a standalone picture", &[]),
    s("footer", Where::Top, "Small print at the foot of a standalone picture, such as `footer \"Data team\" \"Version 3\"`", &[]),
    s("border", Where::Top, "Whether a standalone picture has a line round it", &["on", "off"]),
    s("legend", Where::Top, "Where the legend goes", LegendAt::WORDS),
    s("extend", Where::Both, "Adds settings to an element from somewhere else", &[]),
    s("alt", Where::Both, "The picture or drawing in words, for people who can't see it", &[]),
    s("picture", Where::Element, "A large image across the card", &[]),
    s("class", Where::Element, "The classes of data it holds", &[]),
    s("hops", Where::Top, "How many steps a Focus view shows each way", &[]),
    s("columns", Where::Top, "The columns of a board", &[]),
    s("bands", Where::Top, "The rows of a board", &[]),
    s("lines", Where::Top, "Which line styles to draw", LINE_WORDS),
    s("min_text", Where::Top, "The smallest title on paper that `check` accepts, in points", &[]),
    s("theme", Where::Top, "Colours and shapes, by name or from a file", &[]),
    s("interact", Where::Top, "How the interactive page behaves", &[]),
    s("only", Where::Top, "Draws only these elements", &[]),
    s("focus", Where::Top, "Redraws everything from one element's point of view", &[]),
    s("include", Where::Both, "Brings in another file", &[]),
    s("row", Where::Both, "Keeps elements side by side", &[]),
    s("column", Where::Both, "Keeps elements in a column", &[]),
    s("let", Where::Both, "Names a value", &[]),
    s("for", Where::Both, "Repeats a block for each item of a list", &[]),
    s("if", Where::Both, "Includes a block when a test holds, such as `if size == \"large\" { ... }`", &[]),
    s("style", Where::Both, "At the top, a rule for how elements look. In an element, the named styles it uses", &[]),
    s("ref", Where::Both, "At the top, a source. In an element, the sources it cites", &[]),
    s("layout", Where::Both, "How to place what's inside, such as `layout grid 3`", Arrange::WORDS),
    s("label", Where::Element, "The name shown on the card", &[]),
    s("detail", Where::Element, "The line under the name", &[]),
    s("tip", Where::Element, "Words shown when someone points at it", &[]),
    s("meta", Where::Element, "A technical name, such as a table's full name", &[]),
    s("product", Where::Element, "What it's made with, such as PostgreSQL. It shows before the detail", &[]),
    s("icon", Where::Element, "An icon by name, from a pack or from a file", &[]),
    s("tone", Where::Element, "A coloured dot, for quality or health", Tone::WORDS),
    s("status", Where::Element, "Whether it's live, planned or not confirmed yet", Status::WORDS),
    s("domain", Where::Element, "The part of the business it belongs to", &[]),
    s("owner", Where::Element, "Who answers for it", &[]),
    s("layer", Where::Element, "The layer it sits in, when its kind doesn't say", LAYERS),
    s("tag", Where::Element, "Words to pick it by, for styles and colouring", &[]),
    s("grain", Where::Element, "The columns that make a row unique", &[]),
    s("formula", Where::Element, "How a metric is worked out", &[]),
    s("means", Where::Element, "The business term it stands for", &[]),
    s("unit", Where::Element, "What it's measured in", &[]),
    s("at", Where::Element, "Its column and band on a board", &[]),
    s("look", Where::Element, "How the card is drawn", Look::WORDS),
    s("shape", Where::Element, "The outline of the card", Shape::WORDS),
    s("means", Where::Line, "What it means, between two entities", &[]),
    s("head", Where::Line, "What the line ends with", End::WORDS),
    s("tail", Where::Line, "What the line starts with", End::WORDS),
    s("tip", Where::Line, "Words shown when someone points at it", &[]),
    s("status", Where::Line, "Whether it's live, planned or not confirmed yet", Status::WORDS),
    s("weight", Where::Line, "How thick the line is, from 1 to 5", &[]),
    s("volume", Where::Line, "How much moves along it, such as \"40 GB/day\"", &[]),
    s("unit", Where::Column, "What the column is measured in", &[]),
    s("means", Where::Column, "The business term it stands for", &[]),
    s("note", Where::Column, "What the column is, in words that are only about this one", &[]),
    s("null", Where::Column, "What an empty value means", &[]),
    s("values", Where::Column, "The values it can hold", &[]),
    s("balance", Where::Column, "Whether it's a level at a point in time, which can't be added up over dates", YES),
    s("class", Where::Column, "The classes of data it holds, which travel to every column that comes from it", &[]),
    s("from", Where::Column, "The columns it comes from, such as `from erp.invoices.id`, or `from none` when the pipeline makes it", &["none"]),
    s("how", Where::Column, "How it's worked out from them", &[]),
    s("masks", Where::Column, "Classes that stop here, because the value no longer shows them", &[]),
    s("watermark", Where::Column, "Whether a load can tell new rows by it", YES),
    s("addresses", Where::Decision, "The requirements it settles", &[]),
    s("choose", Where::Decision, "The pattern it picks, or the option in words", &[]),
    s("over", Where::Decision, "What it turned down", &[]),
    s("because", Where::Decision, "Why", &[]),
    s("framework", Where::Control, "The standard it comes from", &[]),
    s("clause", Where::Control, "Which part of the standard", &[]),
    s("owner", Where::Control, "Who answers for it", &[]),
    s("evidence", Where::Control, "Rules and elements that show it's met", &[]),
    s("because", Where::Waiver, "Why it's all right", &[]),
    s("by", Where::Waiver, "Who agreed to it", &[]),
    s("until", Where::Waiver, "The last day it holds, such as \"2027-06-30\"", &[]),
    s("for", Where::Rule, "What it looks at, such as `for d in every dataset where d.tone == gold`", &[]),
    s("needs", Where::Rule, "What has to hold for each one", &[]),
    s("says", Where::Rule, "The problem in words, with `{names}` filled in", &[]),
    s("severity", Where::Rule, "Whether it fails a check or only warns", &["error", "warning"]),
    s("for", Where::Pattern, "What it looks at, such as `for r in every requirement where r.rpo <= 1h`", &[]),
    s("cost", Where::Pattern, "What it costs, so people can choose", &[]),
    s("downside", Where::Pattern, "What's worse about it", &[]),
    s("make", Where::Pattern, "The elements and connections it adds", &[]),
    s("product", Where::Kind, "What elements of this kind are made with", &[]),
    s("icon", Where::Kind, "The icon for elements of this kind", &[]),
    s("layer", Where::Kind, "The layer they sit in", LAYERS),
    s("default", Where::Prop, "The value when nobody gives one", &[]),
    s("needed", Where::Prop, "Whether every element has to give one", YES),
    s("matching", Where::Prop, "A pattern the text has to match", &[]),
    s("says", Where::Prop, "What to write, for the message when a value doesn't fit", &[]),
    s("means", Where::Term, "What it means, in words", &[]),
    s("owner", Where::Term, "Who decides what it means", &[]),
    s("also", Where::Term, "Other names people use for it", &[]),
    s("key", Where::Term, "What tells one from another", &[]),
    s("domain", Where::Term, "The part of the business an entity belongs to", &[]),
    s("look", Where::Look, "How the card is drawn", Look::WORDS),
    s("shape", Where::Look, "The outline of the card", Shape::WORDS),
    s("fill", Where::Look, "The colour of the card, in quotes", &[]),
    s("border", Where::Look, "The colour of its edge", &[]),
    s("ink", Where::Look, "The colour of its words", &[]),
    s("accent", Where::Look, "The colour of its bar and icon", &[]),
    s("dash", Where::Look, "How its edge is drawn", Dash::WORDS),
    s("texture", Where::Look, "A pattern over the fill", Texture::WORDS),
    s("opacity", Where::Look, "How solid the fill is, from 0 to 1", &[]),
    s("icon", Where::Look, "An icon by name", &[]),
    s("hide", Where::Look, "Parts of the card to leave out", &["icon", "detail", "meta"]),
    s("key", Where::Look, "The words for this style in the legend", &[]),
    s("tooltips", Where::Page, "How much to say when someone points at something", &["full", "brief", "off"]),
    s("flow", Where::Page, "When lines show movement", &["hover", "always", "off"]),
    s("highlight", Where::Page, "Whether pointing at an element fades the rest", &["on", "off"]),
    s("reach", Where::Page, "How far that goes", &["1", "all"]),
    s("speed", Where::Page, "How fast lines move", &["slow", "normal", "fast"]),
];

/// What `kind` says about itself.
pub fn about_kind(name: &str) -> Option<String> {
    let k = kind(name)?;
    let kinds = Kinds::default();
    let on = kinds.get(name).and_then(|d| d.parent.as_deref()).filter(|p| *p != "any").map_or(String::new(), |p| format!(", built on `{p}`"));
    let icon = if k.vendor.is_empty() { String::new() } else { format!(", with the vendor's icon `{}`", k.vendor) };
    Some(format!("Sits in the {} layer{on}{icon}", kinds.layer(name)))
}

pub fn about_relation(name: &str) -> Option<String> {
    let r = relation_named(name)?;
    let ends = |list: &[&str]| if list.is_empty() { "anything".into() } else { list.join(", ") };
    let way = if r.against { ". Data moves against the arrow" } else { "" };
    Some(format!("Line style: {}. From {}, to {}{way}", r.line.name().to_lowercase(), ends(r.from), ends(r.to)))
}

/// A property that a kind declares, or something a module is given.
pub struct Prop {
    pub name: String,
    pub about: String,
    pub takes: Vec<String>,
}

fn prop(name: &str, kind: &str, more: &str) -> Prop {
    let takes = match kind.strip_prefix("one_of(").and_then(|k| k.strip_suffix(')')) {
        Some(list) => list.split(',').map(|w| w.trim().trim_matches('"').to_string()).collect(),
        None if kind == "yes_no" => YES.iter().map(|w| w.to_string()).collect(),
        None => vec![],
    };
    Prop { name: name.into(), about: if more.is_empty() { kind.into() } else { format!("{kind}, {more}") }, takes }
}

/// The properties of a kind, the nearest definition first. It reads the file's
/// own kinds and modules from the outline, so it works on broken source.
pub fn props(names: &Outline, kind: &str) -> Vec<Prop> {
    let (mut out, mut seen, mut at) = (vec![], BTreeSet::new(), kind.to_string());
    let mut put = |p: Prop| {
        if seen.insert(p.name.clone()) {
            out.push(p)
        }
    };
    let core = Kinds::default();
    for _ in 0..40 {
        names.props.iter().filter(|p| p.0 == at).for_each(|p| put(prop(&p.1, &p.2, "")));
        if core.get(&at).is_some() {
            break;
        }
        // With nothing said, a kind is built on `any`.
        let on = names.find(Sort::Kind, std::slice::from_ref(&at)).next().map(|d| if d.kind == "kind" { "any".into() } else { d.kind.clone() });
        match on {
            Some(on) => at = on,
            None => return out,
        }
    }
    for p in core.props(&at) {
        let of = match &p.of {
            PropType::Text => "text".into(),
            PropType::Number => "number".into(),
            PropType::YesNo => "yes_no".into(),
            PropType::Duration => "duration".into(),
            PropType::Size => "size".into(),
            PropType::Date => "date".into(),
            PropType::OneOf(l) => format!("one_of({})", l.join(", ")),
        };
        put(prop(&p.name, &of, &p.says));
    }
    out
}

/// Whether a kind is built on one of the language's own.
pub fn built_on(names: &Outline, kind: &str, of: &str) -> bool {
    let mut at = kind.to_string();
    for _ in 0..40 {
        let on = names.find(Sort::Kind, std::slice::from_ref(&at)).next().map(|d| d.kind.clone());
        match on {
            Some(on) => at = on,
            None => break,
        }
    }
    Kinds::default().is(&at, of)
}
