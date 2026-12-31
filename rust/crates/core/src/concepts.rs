//! The business's own things: what each entity is handed down, which tables
//! hold it, and whether the tables agree with what's said about it.

use crate::diag::{Diagnostic, Span};
use crate::kinds::*;
use crate::model::*;
use std::collections::{BTreeMap, BTreeSet};

/// Names too common to say which entity a table is about.
const BARE: [&str; 6] = ["id", "key", "code", "name", "uuid", "guid"];

fn low(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// Finds the entities a table's columns stand for.
pub struct Held<'a> {
    m: &'a Model,
    names: BTreeMap<&'a str, usize>,
    /// Entities that state a key, by its first column.
    keys: BTreeMap<String, Vec<usize>>,
}

impl<'a> Held<'a> {
    pub fn new(m: &'a Model) -> Self {
        let mut keys: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        // One that was handed its key says nothing new about a table.
        for (i, n) in m.entities.iter().enumerate().filter(|(_, n)| n.own_key && !n.vague) {
            keys.entry(n.key.first().map_or(String::new(), |k| low(k))).or_default().push(i);
        }
        Self { m, names: m.entities.iter().enumerate().map(|(i, n)| (n.name.as_str(), i)).collect(), keys }
    }

    /// Each entity a table holds, by position, with the columns that say so.
    /// Those point to it, or have the names of its whole key. The second value
    /// is true when they point.
    pub fn of(&self, e: &'a Element) -> Vec<(usize, Vec<&'a Field>, bool)> {
        let mut out: BTreeMap<usize, (Vec<&Field>, bool)> = BTreeMap::new();
        for f in &e.fields {
            if let Some(&i) = self.names.get(f.entity.as_str()) {
                out.entry(i).or_insert((vec![], true)).0.push(f);
            }
        }
        if !self.keys.is_empty() {
            let mut free: BTreeMap<String, &Field> = BTreeMap::new();
            e.fields.iter().filter(|f| f.entity.is_empty()).for_each(|f| {
                free.entry(low(&f.name)).or_insert(f);
            });
            for i in free.keys().filter_map(|k| self.keys.get(k)).flatten() {
                let key: Option<Vec<&Field>> = self.m.entities[*i].key.iter().map(|k| free.get(&low(k)).copied()).collect();
                if let (Some(key), false) = (key, out.contains_key(i)) {
                    out.insert(*i, (key, false));
                }
            }
        }
        out.into_iter().map(|(i, (f, points))| (i, f, points)).collect()
    }
}

/// Finds entities whose key could be about anything, such as `id`. It says
/// something only when one entity has it and one table does.
pub(crate) fn mark_vague(m: &mut Model) {
    let mut keys: BTreeMap<Vec<String>, Vec<usize>> = BTreeMap::new();
    for (i, n) in m.entities.iter().enumerate().filter(|(_, n)| n.own_key) {
        let key: Vec<String> = n.key.iter().map(|k| low(k)).collect();
        if key.iter().all(|k| BARE.contains(&k.as_str())) {
            keys.entry(key).or_default().push(i);
        }
    }
    if keys.is_empty() {
        return;
    }
    let tables: Vec<Id> = m.walk(ROOT).into_iter().filter(|&i| !m[i].fields.is_empty()).collect();
    for (key, all) in keys {
        let whole = |i: &&Id| key.iter().all(|k| m[**i].field(k).is_some_and(|f| f.entity.is_empty()));
        let has = tables.iter().filter(whole).take(2).count();
        let vague = has > 1 || (has == 1 && all.len() > 1);
        all.into_iter().for_each(|i| m.entities[i].vague = vague);
    }
}

/// The columns of a table that stand for an entity: those that point to it, or
/// else its whole key. In lower case.
pub(crate) fn stands_for(m: &Model, e: &Element, entity: &str) -> Vec<String> {
    let Some(n) = m.entity(entity) else { return vec![] };
    let own: Vec<_> = e.fields.iter().filter(|f| f.entity == n.name).map(|f| low(&f.name)).collect();
    let whole = !n.key.is_empty() && n.key.iter().all(|k| e.field(k).is_some_and(|f| f.entity.is_empty()));
    if own.is_empty() && whole { n.key.iter().map(|k| low(k)).collect() } else { own }
}

/// What makes a row unique: the grain, where an entity stands for the columns
/// that point to it, or else the key columns. In lower case.
pub fn unique(m: &Model, e: &Element) -> BTreeSet<String> {
    let mut key = BTreeSet::new();
    for g in &e.grain {
        let own = stands_for(m, e, g);
        if e.field(g).is_some() || own.is_empty() {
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

/// Hands owners, domains and keys down from each entity to its kinds. What an
/// entity says for itself wins. It can run again when there are more.
pub(crate) fn hand_down(m: &mut Model) -> Vec<Diagnostic> {
    let mut bad = Vec::new();
    if m.entities.iter().all(|n| n.parent.is_empty()) {
        return bad;
    }
    let at: BTreeMap<String, usize> = m.entities.iter().enumerate().map(|(i, n)| (n.name.clone(), i)).collect();
    let up: Vec<Option<usize>> = m.entities.iter().map(|n| at.get(&n.parent).copied()).collect();
    // 0 is new, 1 is on the way up from here, 2 is settled.
    let mut state = vec![0u8; up.len()];
    for start in 0..up.len() {
        let (mut path, mut next) = (vec![], Some(start));
        while let Some(i) = next.filter(|&i| state[i] == 0) {
            state[i] = 1;
            path.push(i);
            next = up[i];
        }
        if let Some(i) = next.filter(|&i| state[i] == 1) {
            // Whichever comes first in the file, so the message never moves.
            let ring: Vec<usize> = path.iter().copied().skip_while(|&p| p != i).collect();
            let first = *ring.iter().min().unwrap_or(&i);
            let n = &m.entities[first];
            let say = if ring.len() == 1 {
                format!("`{}` can't be a kind of itself", n.name)
            } else {
                format!("`{}` is a kind of `{}`, which leads back to `{}`", n.name, n.parent, n.name)
            };
            bad.push(Diagnostic::error("E229", &n.at, say));
            m.entities[first].parent.clear();
        }
        for i in path.into_iter().rev() {
            state[i] = 2;
            let Some(p) = up[i].filter(|_| !m.entities[i].parent.is_empty()) else { continue };
            let (owner, domain, key) = (m.entities[p].owner.clone(), m.entities[p].domain.clone(), m.entities[p].key.clone());
            let n = &mut m.entities[i];
            if n.owner.is_empty() {
                n.owner = owner;
            }
            if n.domain.is_empty() {
                n.domain = domain;
            }
            if n.key.is_empty() {
                n.key = key;
            }
        }
    }
    bad
}

/// Compares what's said about entities with the tables that hold them. A file
/// with no tables is only about ideas, so there's nothing to compare.
pub(crate) fn review(m: &Model) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if m.entities.is_empty() {
        return out;
    }
    let at: BTreeMap<&str, usize> = m.entities.iter().enumerate().map(|(i, n)| (n.name.as_str(), i)).collect();
    let mut pairs: BTreeMap<(usize, usize), Vec<&Relationship>> = BTreeMap::new();
    for r in &m.relationships {
        if r.verb.is_empty() {
            let many = r.ratio.map_or(String::new(), |x| format!(" \"{}\"", x.word()));
            let say = format!("nothing says how `{}` and `{}` relate. Put a verb in the arrow, such as `{} -[places{many}]-> {}`", r.from, r.to, r.from, r.to);
            out.push(Diagnostic::warning("W305", &r.at, say));
        }
        if let (Some(&a), Some(&b)) = (at.get(r.from.as_str()), at.get(r.to.as_str())) {
            pairs.entry((a.min(b), a.max(b))).or_default().push(r);
        }
    }
    let held = Held::new(m);
    let mut has = vec![false; m.entities.len()];
    let mut told = BTreeSet::new();
    for i in m.walk(ROOT) {
        let e = &m[i];
        if e.fields.is_empty() {
            continue;
        }
        let all = held.of(e);
        all.iter().for_each(|h| has[h.0] = true);
        if pairs.is_empty() || all.len() < 2 {
            continue;
        }
        let key = unique(m, e);
        let whole = |h: &(usize, Vec<&Field>, bool)| h.1.iter().map(|f| low(&f.name)).collect::<BTreeSet<_>>() == key;
        for one in all.iter().filter(|h| !key.is_empty() && whole(h)) {
            // Several columns that point are several roles, so there may well be many.
            for other in all.iter().filter(|h| h.0 != one.0 && !(h.2 && h.1.len() > 1) && !whole(h)) {
                let pair = (one.0.min(other.0), one.0.max(other.0));
                let Some(list) = pairs.get(&pair) else { continue };
                let (a, b) = (&m.entities[one.0], &m.entities[other.0]);
                // Whether each of `a` can have many of `b`.
                let many = |r: &&Relationship| r.ratio.is_some_and(|x| if r.from == a.name { x.ends().1 } else { x.ends().0 });
                if list.iter().all(many) && told.insert(pair) {
                    let (r, ratio) = (list[0], list[0].ratio.map_or("", Ratio::word));
                    let say = format!(
                        "`{} -[{}]-> {}` is {ratio}, but each row of `{}` is one `{}` and has one `{}`, in the column `{}`",
                        r.from, r.verb, r.to, e.path, a.name, b.name, other.1[0].name
                    );
                    out.push(Diagnostic::warning("W307", &r.at, say));
                }
            }
        }
    }
    let any = has.contains(&true);
    if !any && m.entities.iter().all(|n| !n.vague) {
        return out;
    }
    // A kind of customer is held wherever customers are, and the other way
    // round. Each turn settles one more step, and most chains are short.
    let up: Vec<Option<usize>> = m.entities.iter().map(|n| at.get(n.parent.as_str()).copied()).collect();
    let mut below = has.clone();
    let mut above = has;
    let order = by_depth(&up);
    for &i in order.iter().rev() {
        if let Some(p) = up[i] {
            below[p] |= below[i];
        }
    }
    for &i in &order {
        if let Some(p) = up[i] {
            above[i] |= above[p];
        }
    }
    for (i, n) in m.entities.iter().enumerate() {
        if !below[i] && !above[i] && n.vague {
            let key = n.key.join("`, `");
            let say = format!("`{key}` is too common a name to say which table holds `{}`. Point a column at it, as in `{}: string -> {}`", n.name, n.key[0], n.name);
            out.push(Diagnostic::warning("W306", &n.at, say));
        } else if any && !below[i] && !above[i] {
            let say = format!("no table holds `{}`. Point a column at it, as in `{}: string -> {}`", n.name, n.key.first().map_or("its_id", |k| k), n.name);
            out.push(Diagnostic::warning("W306", &n.at, say));
        }
    }
    out
}

/// Positions with every parent before its kinds. There are no rings by now.
fn by_depth(up: &[Option<usize>]) -> Vec<usize> {
    let (mut out, mut done) = (Vec::with_capacity(up.len()), vec![false; up.len()]);
    for start in 0..up.len() {
        let (mut path, mut next) = (vec![], Some(start));
        while let Some(i) = next.filter(|&i| !done[i]) {
            done[i] = true;
            path.push(i);
            next = up[i];
        }
        out.extend(path.into_iter().rev());
    }
    out
}

/// What the path of an entity's card starts with.
pub(crate) const ENTITY: &str = "entity:";

/// What a drawing calls an entity. A colon can't be in an element's own path.
pub fn entity_id(name: &str) -> String {
    format!("{ENTITY}{name}")
}

/// What the path of a term's card starts with.
pub(crate) const TERM: &str = "term:";

/// What a drawing calls a term.
pub fn term_id(name: &str) -> String {
    format!("{TERM}{name}")
}

/// What a drawing calls the group of entities in a domain.
pub fn domain_id(name: &str) -> String {
    format!("domain:{name}")
}

/// The domains that entities are in, in the order they come up.
pub fn domains(m: &Model) -> Vec<&str> {
    let mut seen = BTreeSet::new();
    m.entities.iter().map(|n| n.domain.as_str()).filter(|d| !d.is_empty() && seen.insert(*d)).collect()
}

/// The concepts view as a model of its own: a card for each entity, a
/// container for each domain, and a line for each relationship. `only` keeps
/// the entities that its tables hold, and those they're kinds of.
pub(crate) fn drawing(m: &Model) -> Model {
    let mut keep = vec![m.ask.only.is_empty(); m.entities.len()];
    let at: BTreeMap<&str, usize> = m.entities.iter().enumerate().map(|(i, n)| (n.name.as_str(), i)).collect();
    let held = Held::new(m);
    for i in m.ask.only.iter().flat_map(|&i| m.walk(i).into_iter().chain([i])) {
        for (n, ..) in held.of(&m[i]) {
            let mut next = Some(n);
            while let Some(n) = next.filter(|&n| !std::mem::replace(&mut keep[n], true)) {
                next = at.get(m.entities[n].parent.as_str()).copied();
            }
        }
    }
    let root = Element { path: String::new(), children: vec![], arrange: None, ..m[ROOT].clone() };
    let mut d = Model {
        elements: vec![root],
        terms: m.terms.clone(),
        entities: m.entities.clone(),
        relationships: m.relationships.clone(),
        refs: m.refs.clone(),
        keys: m.keys.clone(),
        kinds: m.kinds.clone(),
        env: m.env.clone(),
        ask: m.ask.clone(),
        ..Model::default()
    };
    d.ask.only.clear();
    d.ask.lines.clear();
    d.ask.show.clear();
    (d.ask.trace, d.ask.why, d.ask.follow, d.ask.focus) = (None, None, None, None);
    // A sentence is easier to read on its line than in a numbered key.
    d.ask.labels.get_or_insert(Labels::Inline);
    let mut add = |up: Id, e: Element| {
        let i = Id(d.elements.len() as u32);
        d.elements.push(Element { parent: Some(up), children: vec![], ..e });
        d[up].children.push(i);
        i
    };
    let (mut groups, mut cards) = (BTreeMap::new(), BTreeMap::new());
    for n in m.entities.iter().zip(&keep).filter(|x| *x.1).map(|x| x.0) {
        let up = if n.domain.is_empty() {
            ROOT
        } else {
            *groups.entry(n.domain.as_str()).or_insert_with(|| {
                add(
                    ROOT,
                    Element {
                        path: domain_id(&n.domain),
                        name: n.domain.clone(),
                        kind: "group".into(),
                        label: n.domain.as_str().into(),
                        domain: n.domain.clone(),
                        at: n.at.clone(),
                        ..Element::default()
                    },
                )
            })
        };
        // A line can't go from a card to itself, so it's said on the card.
        let own = m.relationships.iter().filter(|r| r.from == n.name && r.to == n.name);
        let own: String = own.map(|r| format!("\n{} {} {}", n.label, sentence(r), n.label)).collect();
        let stop = if own.is_empty() || n.means.is_empty() || n.means.ends_with(['.', '!', '?']) { "" } else { "." };
        let e = Element {
            path: entity_id(&n.name),
            name: n.name.clone(),
            kind: "box".into(),
            label: n.label.as_str().into(),
            detail: format!("{}{stop}{own}", n.means).trim().into(),
            owner: n.owner.clone(),
            domain: n.domain.clone(),
            at: n.at.clone(),
            ..Element::default()
        };
        cards.insert(n.name.as_str(), add(up, e));
    }
    let line = |from: &str, to: &str| Some((*cards.get(from)?, *cards.get(to)?)).filter(|(a, b)| a != b);
    let mut edges = Vec::new();
    for n in &m.entities {
        if let Some((from, to)) = line(&n.name, &n.parent) {
            edges.push(edge(from, to, "is a kind of", End::None, End::Hollow, "is a kind of".into(), &n.at));
        }
    }
    for r in &m.relationships {
        if let Some((from, to)) = line(&r.from, &r.to) {
            let tail = r.ratio.map_or(End::None, |x| if x.ends().0 { End::Many } else { End::Bar });
            let ratio = r.ratio.map(Ratio::word).unwrap_or_default();
            let tip = [&*r.verb, ratio].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            let tip = if r.means.is_empty() { tip } else { format!("{tip}. {}", r.means) };
            edges.push(edge(from, to, &sentence(r), tail, End::Arrow, tip, &r.at));
        }
    }
    d.edges = edges;
    d
}

/// The verb and how many, which reads as a sentence between the two names.
fn sentence(r: &Relationship) -> String {
    let many = r.ratio.map_or("", |x| if x.ends().1 { "many" } else { "one" });
    format!("{} {many}", r.verb).trim().into()
}

fn edge(from: Id, to: Id, label: &str, tail: End, head: End, tip: String, at: &Span) -> Edge {
    Edge {
        from,
        to,
        relation: String::new(),
        line: Line::Request,
        label: label.into(),
        head,
        tail,
        both: false,
        tip: tip.into(),
        status: None,
        origin: Origin::Declared,
        weight: 0,
        volume: 0.0,
        unit: String::new(),
        count: 1,
        rows: (None, None),
        at: at.clone(),
    }
}
