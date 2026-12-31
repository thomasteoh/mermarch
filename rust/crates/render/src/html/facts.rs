//! What the page says about each element, apart from its drawing.

use mermarch_core::concepts;
use mermarch_core::eval::say_amount;
use mermarch_core::kinds::{End, Status};
use mermarch_core::{Id, Model, Reference, Rich, Run, lineage};
use serde::Serialize;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Styled text goes to the page as pairs of words and style names, so the page
/// never has to trust markup.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Words {
    Plain(String),
    Runs(Vec<(String, &'static str)>),
}

fn style(r: &Run) -> &'static str {
    match r {
        _ if r.cite.is_some() || r.raise > 0 => "sup",
        _ if r.raise < 0 => "sub",
        _ if r.code => "code",
        _ if r.bold => "b",
        _ if r.italic => "i",
        _ => "",
    }
}

fn words(r: &Rich) -> Option<Words> {
    if !r.runs.is_empty() {
        return Some(Words::Runs(r.runs.iter().map(|r| (r.text.clone(), style(r))).collect()));
    }
    (!r.is_empty()).then(|| Words::Plain(r.plain.clone()))
}

fn none(s: &&str) -> bool {
    s.is_empty()
}

#[derive(Default, Serialize)]
pub struct Element<'a> {
    id: Cow<'a, str>,
    label: &'a str,
    kind: &'a str,
    #[serde(skip_serializing_if = "none")]
    detail: &'a str,
    #[serde(skip_serializing_if = "none")]
    product: &'a str,
    #[serde(skip_serializing_if = "none")]
    meta: &'a str,
    #[serde(skip_serializing_if = "none")]
    layer: &'a str,
    #[serde(skip_serializing_if = "none")]
    domain: &'a str,
    #[serde(skip_serializing_if = "none")]
    owner: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<Status>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    tags: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    parent: Option<usize>,
    /// By position in the page's references.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    refs: Vec<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tip: Option<Words>,
    /// The detail, when it has styling.
    #[serde(skip_serializing_if = "Option::is_none")]
    rich: Option<Words>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    fields: Vec<Column<'a>>,
    #[serde(skip_serializing_if = "String::is_empty")]
    grain: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    metrics: Vec<Metric<'a>>,
    #[serde(skip_serializing_if = "none")]
    formula: &'a str,
    #[serde(skip_serializing_if = "none")]
    term: &'a str,
    #[serde(skip_serializing_if = "none")]
    unit: &'a str,
}

#[derive(Default, Serialize)]
struct Column<'a> {
    name: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(skip_serializing_if = "none")]
    unit: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    key: bool,
    #[serde(skip_serializing_if = "none")]
    note: &'a str,
    /// The term it stands for, by position.
    #[serde(skip_serializing_if = "Option::is_none")]
    term: Option<usize>,
    /// What it identifies.
    #[serde(skip_serializing_if = "none")]
    entity: &'a str,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    values: &'a [String],
    #[serde(skip_serializing_if = "none")]
    null: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    balance: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    watermark: bool,
    /// Each with whether it only follows from where the column comes from.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    classes: Vec<(&'a str, bool)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    masks: Vec<&'a str>,
    #[serde(skip_serializing_if = "none")]
    how: &'a str,
    /// Whether nothing says where it comes from.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    open: bool,
}

/// An agreed word, for the columns that stand for it.
#[derive(Serialize)]
pub struct Meaning<'a> {
    label: &'a str,
    #[serde(skip_serializing_if = "none")]
    means: &'a str,
    #[serde(skip_serializing_if = "none")]
    owner: &'a str,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    also: &'a [String],
}

pub fn meanings(m: &Model) -> Vec<Meaning<'_>> {
    m.terms.iter().map(|t| Meaning { label: &t.label, means: &t.means, owner: &t.owner, also: &t.also }).collect()
}

/// How data moves between columns, packed like a view's lists.
#[derive(Serialize)]
pub struct Flow {
    links: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    told: String,
    /// Lines that only say what the columns do, by position.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    made: Vec<usize>,
}

/// Which connections the page knows, by their position in the model.
fn known<'a, 'b>(m: &'a Model, at: &'b BTreeMap<Id, usize>) -> impl Iterator<Item = (usize, &'a mermarch_core::Edge)> + use<'a, 'b> {
    m.edges.iter().enumerate().filter(|(_, e)| at.contains_key(&e.from) && at.contains_key(&e.to))
}

pub fn flow(m: &Model, order: &[Id], at: &BTreeMap<Id, usize>) -> Option<Flow> {
    let place: BTreeMap<usize, usize> = known(m, at).enumerate().map(|(n, (k, _))| (k, n)).collect();
    let f = lineage::flow(m, order, |k| place.get(&k).copied())?;
    let pack = |l: Vec<(u32, u32, i64)>| super::pieces::numbers(l.into_iter().flat_map(|(a, b, k)| [i64::from(a), i64::from(b), k]), 3);
    let made = known(m, at).enumerate().filter(|(_, (_, e))| e.origin.is_inferred()).map(|(n, _)| n).collect();
    Some(Flow { links: pack(f.links), told: pack(f.told), made })
}

#[derive(Serialize)]
struct Metric<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "none")]
    term: &'a str,
    formula: &'a str,
    #[serde(skip_serializing_if = "none")]
    unit: &'a str,
}

/// A connection as written. The page spreads one between groups over the
/// elements inside them.
#[derive(Serialize)]
pub struct Link<'a> {
    from: usize,
    to: usize,
    line: usize,
    #[serde(skip_serializing_if = "str::is_empty")]
    label: Cow<'a, str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    both: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    none: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    tip: Option<Words>,
    #[serde(skip_serializing_if = "String::is_empty")]
    volume: String,
}

#[derive(Serialize)]
pub struct Source {
    pub mark: String,
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
}

fn marks(r: &Rich) -> impl Iterator<Item = &str> {
    r.runs.iter().filter_map(|r| r.cite.as_deref())
}

pub fn sources(refs: &[&Reference]) -> Vec<Source> {
    let text = |r: &Reference| if r.label.is_empty() { short(&r.link) } else { r.label.plain.clone() };
    refs.iter().map(|r| Source { mark: r.letter.clone(), text: text(r), url: r.link.clone() }).collect()
}

/// Drops what an address doesn't need, then cuts the middle.
fn short(url: &str) -> String {
    let s = url.split_once("://").map_or(url, |u| u.1);
    let s: Vec<char> = s.strip_prefix("www.").unwrap_or(s).trim_end_matches('/').chars().collect();
    if s.len() <= 48 {
        return s.into_iter().collect();
    }
    let (a, b) = (&s[..23], &s[s.len() - 24..]);
    a.iter().chain(&['…']).chain(b).collect()
}

pub fn elements<'a>(m: &'a Model, order: &[Id], at: &BTreeMap<Id, usize>, refs: &[&Reference]) -> Vec<Element<'a>> {
    let term = |name: &str| if name.is_empty() { "" } else { m.term(name).map_or("", |t| t.label.as_str()) };
    let mut metrics: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for e in m.edges.iter().filter(|e| m[e.to].kind == "metric") {
        for from in m.leaves(e.from) {
            let list = metrics.entry(from).or_default();
            if !list.contains(&e.to) {
                list.push(e.to);
            }
        }
    }
    let column = |f: &'a mermarch_core::Field| {
        let class = |c: &'a str| m.class(c).map_or(c, |c| c.label.as_str());
        Column {
            name: &f.name,
            kind: &f.kind,
            unit: &f.unit,
            key: f.key,
            note: &f.note,
            term: m.terms.iter().position(|t| t.name == f.term),
            entity: m.entity(&f.entity).map_or(f.entity.as_str(), |n| &n.label),
            values: &f.values,
            null: &f.null,
            balance: f.balance,
            watermark: f.watermark,
            classes: f.classes.iter().map(|c| (class(&c.class), c.origin.is_inferred())).collect(),
            masks: f.masks.iter().map(|c| class(c)).collect(),
            how: &f.how,
            open: f.open(),
        }
    };
    let element = |&i: &Id| {
        let e = &m[i];
        let keys: BTreeSet<&str> = e.refs.iter().map(String::as_str).chain(marks(&e.label)).chain(marks(&e.detail)).collect();
        Element {
            id: e.path.as_str().into(),
            label: &e.label,
            kind: &e.kind,
            detail: &e.detail,
            product: &e.product,
            meta: &e.meta,
            layer: &e.layer,
            domain: &e.domain,
            owner: &e.owner,
            status: e.status,
            tags: &e.tags,
            parent: e.parent.and_then(|p| at.get(&p).copied()),
            refs: refs.iter().enumerate().filter(|r| keys.contains(r.1.key.as_str())).map(|r| r.0).collect(),
            tip: words(&e.tip),
            rich: words(&e.detail).filter(|w| matches!(w, Words::Runs(_))),
            fields: e.fields.iter().map(column).collect(),
            grain: e.grain.join(", "),
            metrics: metrics.get(&i).into_iter().flatten().map(|&k| Metric { name: &m[k].label, term: term(&m[k].term), formula: &m[k].formula, unit: &m[k].unit }).collect(),
            formula: &e.formula,
            term: term(&e.term),
            unit: &e.unit,
        }
    };
    order.iter().map(element).collect()
}

/// What a drawing of meanings calls a term.
pub fn term(name: &str) -> String {
    format!("term:{name}")
}

/// The entities, terms and domains, as more elements for the views that draw
/// them. They follow the `base` elements, and an entity is inside its domain.
pub fn extras(m: &Model, base: usize) -> Vec<Element<'_>> {
    let domains = concepts::domains(m);
    let first = base + m.entities.len() + m.terms.len();
    let terms = m.terms.iter().map(|t| Element { id: term(&t.name).into(), label: &t.label, kind: "term", detail: &t.means, owner: &t.owner, ..Element::default() });
    m.entities
        .iter()
        .map(|n| Element {
            id: concepts::entity_id(&n.name).into(),
            label: &n.label,
            kind: "entity",
            detail: &n.means,
            owner: &n.owner,
            domain: &n.domain,
            parent: domains.iter().position(|d| **d == *n.domain).map(|i| first + i),
            fields: n.key.iter().map(|k| Column { name: k, key: true, ..Column::default() }).collect(),
            ..Element::default()
        })
        .chain(terms)
        .chain(domains.iter().map(|d| Element { id: concepts::domain_id(d).into(), label: d, kind: "domain", ..Element::default() }))
        .collect()
}

/// A relationship between two tables, or a table and an entity.
pub struct Relation {
    pub from: usize,
    pub to: usize,
    pub columns: String,
    pub ends: (End, End),
}

pub fn relations<'a>(list: Vec<Relation>) -> Vec<Link<'a>> {
    list.into_iter()
        .map(|r| {
            let word = |e: End| match e {
                End::Many => "many",
                End::Circle => "none or one",
                _ => "one",
            };
            // Two ideas have words between them, which say how many.
            let plain = r.ends.0 == End::None || matches!(r.ends.1, End::Arrow | End::Hollow);
            let label = if plain { r.columns.into() } else { format!("{}, {} to {}", r.columns, word(r.ends.0), word(r.ends.1)).into() };
            Link { from: r.from, to: r.to, line: 0, label, both: false, none: false, tip: None, volume: String::new() }
        })
        .collect()
}

/// A named trace, for stepping through.
#[derive(Serialize)]
pub struct Walk<'a> {
    /// The number of its colour on a transit map.
    track: usize,
    name: &'a str,
    label: &'a str,
    steps: Vec<Step<'a>>,
}

#[derive(Serialize)]
struct Step<'a> {
    from: usize,
    to: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    out: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    into: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    says: Option<Words>,
}

pub fn walks<'a>(m: &'a Model, at: &BTreeMap<Id, usize>) -> Vec<Walk<'a>> {
    m.traces
        .iter()
        .enumerate()
        .map(|(track, t)| {
            let step = |s: &'a mermarch_core::Step| {
                Some(Step { from: *at.get(&s.from.element)?, to: *at.get(&s.to.element)?, out: s.from.column.as_deref(), into: s.to.column.as_deref(), says: words(&s.label) })
            };
            Walk { track, name: &t.name, label: &t.label, steps: t.steps.iter().filter_map(step).collect() }
        })
        .filter(|w| !w.steps.is_empty())
        .collect()
}

pub fn links<'a>(m: &'a Model, at: &BTreeMap<Id, usize>) -> Vec<Link<'a>> {
    known(m, at)
        .filter_map(|(_, e)| {
            Some(Link {
                from: *at.get(&e.from)?,
                to: *at.get(&e.to)?,
                line: e.line as usize,
                label: (&*e.label).into(),
                both: e.both,
                none: e.head == End::None && e.tail == End::None,
                tip: words(&e.tip),
                volume: if e.volume > 0.0 { say_amount(e.volume, &e.unit) } else { String::new() },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_addresses_lose_their_middle() {
        assert_eq!(super::short("https://www.example.com/a/"), "example.com/a");
        let s = super::short(&format!("https://example.com/{}end", "x".repeat(90)));
        assert!(s.chars().count() == 48 && s.starts_with("example.com/") && s.ends_with("end") && s.contains('…'));
    }
}
