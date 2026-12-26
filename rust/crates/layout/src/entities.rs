//! Tables and the entities their columns point to, as a flow drawing of its
//! own. The lines come from columns, not from connections.

use crate::finish::samples;
use crate::scene::*;
use crate::{Failed, Measure, flow};
use mermarch_core::kinds::*;
use mermarch_core::{Edge, Element, Entity, Field, Id, Model, ROOT, Rich, Span};
use std::collections::{BTreeMap, BTreeSet};

/// Rows on a table before the rest are only counted, unless `show` asks.
const MOST_ROWS: usize = 12;

pub fn arrange(m: &Model, measure: Measure, small: bool) -> Result<Scene, Failed> {
    let d = drawing(m);
    let mut s = flow::arrange(&d, measure, small)?;
    let ends: BTreeSet<End> = d.edges.iter().flat_map(|e| [e.tail, e.head]).collect();
    let words = [(End::Many, "Many"), (End::Bar, "One"), (End::Circle, "None or one")];
    samples(measure, &mut s, words.into_iter().filter(|w| ends.contains(&w.0)).map(|(e, w)| (Line::Request, Part::End(e), w.to_string())).collect());
    let bare = m.leaves(ROOT).into_iter().filter(|&i| m[i].kind == "dataset" && m[i].fields.is_empty()).count();
    if bare > 0 {
        let them = if bare == 1 { "1 dataset has".into() } else { format!("{bare} datasets have") };
        s.warnings.push(Warning { at: Span::default(), text: format!("{them} no columns, so this view leaves them out") });
    }
    Ok(s)
}

/// A table with what makes one of its rows unique, in lower case.
struct Table {
    of: Id,
    at: Id,
    names: BTreeSet<String>,
    key: BTreeSet<String>,
}

/// The model of the drawing: a card for each table and entity, side by side,
/// and a connection for each relationship.
fn drawing(m: &Model) -> Model {
    let mut d = m.clone();
    (d.terms, d.edges, d.rules) = (vec![], vec![], vec![]);
    d.elements = vec![Element { path: String::new(), ..m[ROOT].clone() }];
    d[ROOT].children.clear();
    d[ROOT].arrange = None;
    let tables: Vec<Table> = m
        .leaves(ROOT)
        .into_iter()
        .filter(|&i| i != ROOT && !m[i].fields.is_empty())
        .map(|of| {
            let e = &m[of];
            let at = add(&mut d, Element { fields: rows(m, e), formula: String::new(), ..e.clone() });
            Table { of, at, names: e.fields.iter().map(|f| low(&f.name)).collect(), key: unique(m, e) }
        })
        .collect();
    if !d.ask.show.contains(&Show::Keys) {
        d.ask.show.push(Show::Columns);
    }

    let paint = tables.first().map(|t| m[t.of].paint.clone()).unwrap_or_default();
    let used: BTreeSet<&str> = tables.iter().flat_map(|t| &m[t.of].fields).map(|f| f.entity.as_str()).collect();
    let mut entities: BTreeMap<&str, Id> = BTreeMap::new();
    for n in m.entities.iter().filter(|n| m.ask.only.is_empty() || used.contains(n.name.as_str())) {
        let fields = n.key.iter().map(|k| Field { name: k.clone(), kind: kind_of(m, &tables, k), key: true, ..blank(&n.at) }).collect();
        let e = Element {
            // A colon can't be in an element's own path.
            path: format!("entity:{}", n.name),
            name: n.name.clone(),
            kind: "box".into(),
            label: n.label.as_str().into(),
            detail: n.means.as_str().into(),
            owner: n.owner.clone(),
            fields,
            paint: mermarch_core::Paint { shape: Shape::Round, hide: vec![], ..paint.clone() },
            at: n.at.clone(),
            ..Element::default()
        };
        entities.insert(&n.name, add(&mut d, e));
    }
    // Entities by the first column of their key, to find a table's quickly.
    let mut by_key: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for n in &m.entities {
        by_key.entry(n.key.first().map_or(String::new(), |k| low(k))).or_default().push(&n.name);
    }
    for t in &tables {
        let named = m[t.of].fields.iter().map(|f| f.entity.as_str());
        let near: BTreeSet<&str> = t.names.iter().filter_map(|n| by_key.get(n)).flatten().copied().chain(named).collect();
        for name in near {
            if let Some(&at) = entities.get(name) {
                to_entity(m, t, name, at, &mut d.edges);
            }
        }
    }
    shared(m, &tables, &entities, &mut d.edges);
    d
}

fn add(d: &mut Model, e: Element) -> Id {
    let i = Id(d.elements.len() as u32);
    d.elements.push(Element { parent: Some(ROOT), children: vec![], ..e });
    d[ROOT].children.push(i);
    i
}

fn low(s: &str) -> String {
    s.to_ascii_lowercase()
}

fn blank(at: &Span) -> Field {
    Field { at: at.clone(), ..Field::default() }
}

fn kind_of(m: &Model, tables: &[Table], key: &str) -> String {
    tables.iter().find_map(|t| m[t.of].field(key)).map_or(String::new(), |f| f.kind.clone())
}

/// What makes a row unique: the grain, where an entity stands for the columns
/// that point to it, or else the key columns.
fn unique(m: &Model, e: &Element) -> BTreeSet<String> {
    let mut key = BTreeSet::new();
    for g in &e.grain {
        let own: Vec<_> = e.fields.iter().filter(|f| f.entity == *g).map(|f| low(&f.name)).collect();
        if e.field(g).is_some() || m.entity(g).is_none() || own.is_empty() {
            key.insert(low(g));
        } else {
            key.extend(own);
        }
    }
    if key.is_empty() {
        key = e.fields.iter().filter(|f| f.key).map(|f| low(&f.name)).collect();
    }
    key
}

/// Keys and links come first when a long table has to leave rows out.
fn rows(m: &Model, e: &Element) -> Vec<Field> {
    let asked = m.ask.show.iter().any(|s| matches!(s, Show::Columns | Show::Keys));
    if asked || e.fields.len() <= MOST_ROWS {
        return e.fields.clone();
    }
    let key = unique(m, e);
    let mut order: Vec<usize> = (0..e.fields.len()).collect();
    order.sort_by_key(|&i| {
        let f = &e.fields[i];
        (!(f.key || key.contains(&low(&f.name)) || !f.entity.is_empty()), i)
    });
    order.truncate(MOST_ROWS - 1);
    order.sort_unstable();
    let mut out: Vec<Field> = order.into_iter().map(|i| e.fields[i].clone()).collect();
    out.push(Field { name: format!("and {} more columns", e.fields.len() - out.len()), ..blank(&e.at) });
    out
}

fn line(from: Id, to: Id, many: bool, optional: bool, label: Rich, tip: String, at: &Span) -> Edge {
    Edge {
        from,
        to,
        relation: String::new(),
        line: Line::Request,
        label,
        tail: if many { End::Many } else { End::Bar },
        head: if optional { End::Circle } else { End::Bar },
        both: true,
        tip: tip.into(),
        status: None,
        origin: Default::default(),
        weight: 0,
        volume: 0.0,
        unit: String::new(),
        count: 1,
        at: at.clone(),
    }
}

/// A line for each column that points to an entity. Several columns that do are
/// several roles, so they're named. When all of them together make up the key,
/// or one of them is the key, there's one row for each.
fn to_entity(m: &Model, t: &Table, name: &str, to: Id, out: &mut Vec<Edge>) {
    let e = &m[t.of];
    let mut hits: Vec<&Field> = e.fields.iter().filter(|f| f.entity == name).collect();
    if hits.is_empty() {
        // The entity's own key columns say the same without an arrow.
        let key = &m.entity(name).map(|n: &Entity| n.key.clone()).unwrap_or_default();
        let found: Vec<&Field> = key.iter().filter_map(|k| e.field(k)).filter(|f| f.entity.is_empty()).collect();
        if key.is_empty() || found.len() < key.len() {
            return;
        }
        hits = found;
        let one = !t.key.is_empty() && t.key.iter().all(|k| hits.iter().any(|f| low(&f.name) == *k));
        let names: Vec<&str> = hits.iter().map(|f| f.name.as_str()).collect();
        out.push(line(t.at, to, !one, hits.iter().any(|f| !f.null.is_empty()), Rich::default(), names.join(", "), &hits[0].at));
        return;
    }
    let several = hits.len() > 1;
    for f in hits {
        let one = t.key.len() == 1 && t.key.contains(&low(&f.name));
        let label = if several { f.name.as_str().into() } else { Rich::default() };
        out.push(line(t.at, to, !one, !f.null.is_empty(), label, f.name.clone(), &f.at));
    }
}

/// Names too common to say that two tables are related.
const BARE: [&str; 6] = ["id", "key", "code", "name", "uuid", "guid"];

/// Lines from a table that holds another table's whole key. Where several
/// tables have that key, it's the one in the same container, or the first.
fn shared(m: &Model, tables: &[Table], entities: &BTreeMap<&str, Id>, out: &mut Vec<Edge>) {
    let taken: BTreeSet<BTreeSet<String>> = entities.keys().filter_map(|n| m.entity(n)).map(|n| n.key.iter().map(|k| low(k)).collect()).collect();
    let mut homes: BTreeMap<&BTreeSet<String>, Vec<usize>> = BTreeMap::new();
    for (i, t) in tables.iter().enumerate() {
        let vague = t.key.is_empty() || t.key.iter().all(|k| BARE.contains(&k.as_str()));
        // A key that points to an entity already has its line.
        let known = taken.contains(&t.key) || t.key.iter().any(|k| m[t.of].field(k).is_some_and(|f| !f.entity.is_empty()) && t.key.len() == 1);
        if !vague && !known && t.key.is_subset(&t.names) {
            homes.entry(&t.key).or_default().push(i);
        }
    }
    let mut first: BTreeMap<&str, Vec<&BTreeSet<String>>> = BTreeMap::new();
    for k in homes.keys() {
        first.entry(k.first().map_or("", |s| s)).or_default().push(k);
    }
    for (i, t) in tables.iter().enumerate() {
        let keys: Vec<_> = t.names.iter().filter_map(|n| first.get(n.as_str())).flatten().filter(|k| k.is_subset(&t.names)).collect();
        for k in &keys {
            // Order lines lead to orders, so shipments of a line needn't.
            if keys.iter().any(|o| o.len() > k.len() && k.is_subset(o) && ***o != t.key) {
                continue;
            }
            let near = homes[**k].iter().copied().find(|&h| m[tables[h].of].parent == m[t.of].parent);
            let home = near.unwrap_or(homes[**k][0]);
            if home == i {
                continue;
            }
            let hits: Vec<&Field> = m[t.of].fields.iter().filter(|f| k.contains(&low(&f.name))).collect();
            let one = !t.key.is_empty() && t.key.is_subset(k);
            let names: Vec<&str> = hits.iter().map(|f| f.name.as_str()).collect();
            out.push(line(t.at, tables[home].at, !one, hits.iter().any(|f| !f.null.is_empty()), Rich::default(), names.join(", "), &hits[0].at));
        }
    }
}
