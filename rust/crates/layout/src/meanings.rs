//! The business terms, with the metrics and tables that use each one. Two
//! reports that share a word are seen to share a definition, or not to.

use crate::scene::*;
use crate::{Failed, Measure, flow};
use mermarch_core::kinds::*;
use mermarch_core::{Edge, Element, Id, Model, ROOT, Rich, Span};
use std::collections::{BTreeMap, BTreeSet};

pub fn arrange(m: &Model, measure: Measure, small: bool) -> Result<Scene, Failed> {
    let d = drawing(m);
    let mut s = flow::arrange(&d, measure, small)?;
    if m.terms.is_empty() {
        let text = "there are no terms, so this view is empty. Define one with `term revenue \"Revenue\" { means \"...\" }`".into();
        s.warnings.push(Warning { at: Span::default(), text });
    }
    Ok(s)
}

/// A card for each term, and for whatever says it means one.
fn drawing(m: &Model) -> Model {
    let mut d = m.clone();
    (d.terms, d.edges, d.rules) = (vec![], vec![], vec![]);
    d.elements = vec![Element { path: String::new(), ..m[ROOT].clone() }];
    d[ROOT].children.clear();
    d[ROOT].arrange = None;
    let known: BTreeSet<&str> = m.terms.iter().map(|t| t.name.as_str()).collect();
    let mut users: Vec<(Id, Id, Vec<String>)> = Vec::new();
    let mut at: BTreeMap<Id, Id> = BTreeMap::new();
    for i in m.leaves(ROOT).into_iter().filter(|&i| i != ROOT) {
        let e = &m[i];
        let fields: Vec<_> = e.fields.iter().filter(|f| known.contains(f.term.as_str())).cloned().collect();
        let own = known.contains(e.term.as_str());
        if fields.is_empty() && !own {
            continue;
        }
        let mut terms: Vec<String> = own.then(|| e.term.clone()).into_iter().chain(fields.iter().map(|f| f.term.clone())).collect();
        let mut seen = BTreeSet::new();
        terms.retain(|t| seen.insert(t.clone()));
        let to = add(&mut d, Element { fields, ..e.clone() });
        at.insert(i, to);
        users.push((i, to, terms));
    }
    let used: BTreeSet<&String> = users.iter().flat_map(|u| &u.2).collect();
    let paint = users.first().map(|u| m[u.0].paint.clone()).or_else(|| m.elements.get(1).map(|e| e.paint.clone())).unwrap_or_default();
    let mut cards: BTreeMap<&str, Id> = BTreeMap::new();
    for t in m.terms.iter().filter(|t| m.ask.only.is_empty() || used.contains(&t.name)) {
        let e = Element {
            // A colon can't be in an element's own path.
            path: format!("term:{}", t.name),
            name: t.name.clone(),
            kind: "box".into(),
            label: t.label.as_str().into(),
            detail: t.means.as_str().into(),
            owner: t.owner.clone(),
            paint: mermarch_core::Paint { shape: Shape::Round, hide: vec![], ..paint.clone() },
            at: t.at.clone(),
            ..Element::default()
        };
        cards.insert(&t.name, add(&mut d, e));
    }
    for (i, from, terms) in &users {
        let e = &m[*i];
        for t in terms {
            let Some(&to) = cards.get(t.as_str()) else { continue };
            let columns: Vec<&str> = e.fields.iter().filter(|f| f.term == *t).map(|f| f.name.as_str()).collect();
            let tip = if e.term == *t { e.label.to_string() } else { columns.join(", ") };
            d.edges.push(Edge {
                from: *from,
                to,
                relation: String::new(),
                line: Line::Request,
                label: Rich::default(),
                head: Line::Request.head(),
                tail: End::None,
                both: false,
                tip: tip.into(),
                status: None,
                origin: Default::default(),
                weight: 0,
                volume: 0.0,
                unit: String::new(),
                count: 1,
                at: e.at.clone(),
            });
        }
    }
    for s in [Show::Columns, Show::Formulas] {
        if !d.ask.show.contains(&s) {
            d.ask.show.push(s);
        }
    }
    // Terms line up on the right, whatever the page's shape.
    d.ask.direction.get_or_insert(Direction::Right);
    d
}

fn add(d: &mut Model, e: Element) -> Id {
    let i = Id(d.elements.len() as u32);
    d.elements.push(Element { parent: Some(ROOT), children: vec![], ..e });
    d[ROOT].children.push(i);
    i
}
