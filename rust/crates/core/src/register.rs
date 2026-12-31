//! Writes what the model means as Markdown tables, for a document. A register
//! has to be complete, so `only`, `depth` and `lines` don't apply.

use crate::access::Access;
use crate::concepts::Held;
use crate::eval::say_amount;
use crate::kinds::{Ratio, Status};
use crate::meaning::Feeds;
use crate::model::*;
use std::collections::BTreeMap;
use std::fmt::Write;

pub const TABLES: &[&str] = &["glossary", "entities", "relationships", "columns", "metrics", "elements", "connections", "requirements", "controls", "access", "unconfirmed"];

/// The most cells of people in one access table. Roles inside roles multiply.
const MOST_NAMES: usize = 100_000;

fn cell(s: &str) -> String {
    let words = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        return "-".into();
    }
    let mut out = String::new();
    for c in words.chars() {
        if "\\|<*_`[$@".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn code(s: &str) -> String {
    if s.is_empty() {
        return "-".into();
    }
    let most = s.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(most + 1);
    let pad = if most > 0 { " " } else { "" };
    format!("{fence}{pad}{}{pad}{fence}", s.replace('|', "\\|"))
}

struct Table(String);

impl Table {
    fn new(head: &[&str]) -> Self {
        let mut t = Self(String::new());
        t.row(&head.iter().map(|h| h.to_string()).collect::<Vec<_>>());
        let _ = writeln!(t.0, "|{}", "---|".repeat(head.len()));
        t
    }
    fn row(&mut self, cells: &[String]) {
        let _ = writeln!(self.0, "| {} |", cells.join(" | "));
    }
}

/// Writes one table. The error says which names there are.
pub fn table(m: &Model, which: &str) -> Result<String, String> {
    match which {
        "glossary" => Ok(glossary(m)),
        "entities" => {
            // Only a file that says how entities relate has more to tell.
            let kinds = m.entities.iter().any(|e| !e.parent.is_empty());
            let domains = m.entities.iter().any(|e| !e.domain.is_empty());
            let more = kinds || domains || !m.relationships.is_empty();
            let mut head = vec!["Entity"];
            head.extend(kinds.then_some("Kind of"));
            head.extend(domains.then_some("Domain"));
            head.extend(["Meaning", "Key", "Owner"]);
            head.extend(more.then_some("Held in"));
            let mut t = Table::new(&head);
            let labels = labels(m);
            let (held, mut tables) = (Held::new(m), vec![vec![]; m.entities.len()]);
            for i in m.walk(ROOT) {
                held.of(&m[i]).iter().for_each(|h| tables[h.0].push(code(&m[i].path)));
            }
            for (e, held) in m.entities.iter().zip(tables) {
                let mut row = vec![cell(&e.label)];
                row.extend(kinds.then(|| cell(labels.get(e.parent.as_str()).unwrap_or(&""))));
                row.extend(domains.then(|| cell(&e.domain)));
                row.extend([cell(&e.means), code(&e.key.join(", ")), cell(&e.owner)]);
                row.extend(more.then(|| if held.is_empty() { "-".into() } else { held.join(", ") }));
                t.row(&row);
            }
            Ok(t.0)
        }
        "relationships" => {
            let mut t = Table::new(&["From", "Relationship", "To", "How many", "Meaning"]);
            let labels = labels(m);
            let label = |name: &str| cell(labels.get(name).unwrap_or(&""));
            for r in &m.relationships {
                t.row(&[label(&r.from), cell(&r.verb), label(&r.to), cell(r.ratio.map_or("", Ratio::word)), cell(&r.means)]);
            }
            Ok(t.0)
        }
        "columns" => Ok(columns(m)),
        "metrics" => {
            let mut t = Table::new(&["Metric", "Term", "Formula", "Unit", "Built from"]);
            let (feeds, terms) = (Feeds::new(m), terms(m));
            for i in m.walk(ROOT).into_iter().filter(|&i| !m[i].formula.is_empty()) {
                let e = &m[i];
                let from: Vec<&str> = feeds.sources(i).into_iter().map(|f| &*m[f].label).collect();
                let term = terms.get(e.term.as_str()).copied().unwrap_or("");
                t.row(&[cell(&e.label), cell(term), code(&e.formula), cell(&e.unit), cell(&from.join(", "))]);
            }
            Ok(t.0)
        }
        "requirements" => Ok(requirements(m)),
        "controls" => Ok(controls(m)),
        "access" => access(m),
        "elements" => Ok(elements(m)),
        "connections" => Ok(connections(m)),
        "unconfirmed" => Ok(unconfirmed(m)),
        _ => Err(format!("there's no table called `{which}`, use {}", TABLES.join(", "))),
    }
}

/// What a requirement asks for in numbers, such as `rpo 1h`.
pub(crate) fn targets(e: &Element) -> String {
    let say = |v: &PropValue| match v {
        PropValue::Yes(b) => if *b { "yes" } else { "no" }.to_string(),
        PropValue::Number(n) => crate::values::show(*n),
        PropValue::Text(s) => s.clone(),
        PropValue::List(l) => format!("{} values", l.len()),
    };
    e.props.iter().map(|(k, p)| format!("{k} {}", say(&p.value))).collect::<Vec<_>>().join(", ")
}

fn listed(all: &[String]) -> String {
    if all.is_empty() { "-".into() } else { all.join(", ") }
}

/// Each requirement with what it's for, who settled it and what meets it.
fn requirements(m: &Model) -> String {
    let mut lines: BTreeMap<(Id, &str), Vec<Id>> = BTreeMap::new();
    for e in &m.edges {
        lines.entry((e.from, &e.relation)).or_default().push(e.to);
        lines.entry((e.to, &e.relation)).or_default().push(e.from);
    }
    let mut decided: BTreeMap<Id, Vec<String>> = BTreeMap::new();
    for d in m.decisions.iter().filter(|d| !d.choose.is_empty()) {
        d.addresses.iter().for_each(|t| decided.entry(t.element).or_default().push(cell(&m[d.element].label)));
    }
    let mut t = Table::new(&["Requirement", "Target", "Applies to", "Decided by", "Met by", "Gaps"]);
    for i in m.walk(ROOT).into_iter().filter(|&i| crate::generate::WANTED.iter().any(|k| m.is(i, k))) {
        let to = |r: &'static str| lines.get(&(i, r)).map(Vec::as_slice).unwrap_or_default();
        let names = |r| to(r).iter().map(|x| cell(&m[*x].label)).collect::<Vec<_>>();
        let met = to("satisfies");
        let mut gaps = Vec::new();
        if met.is_empty() {
            gaps.push("Nothing meets it".to_string());
        } else if met.iter().all(|x| m[*x].status.is_some_and(|s| s != crate::kinds::Status::Live)) {
            gaps.push("Nothing that meets it is live yet".into());
        }
        if to("applies_to").is_empty() {
            gaps.push("Applies to nothing".into());
        }
        let decided = decided.get(&i).map(Vec::as_slice).unwrap_or_default();
        t.row(&[cell(&m[i].label), cell(&targets(&m[i])), listed(&names("applies_to")), listed(decided), listed(&names("satisfies")), listed(&gaps)]);
    }
    t.0
}

/// Each control with its evidence, and what the evidence doesn't show.
fn controls(m: &Model) -> String {
    let mut broken: BTreeMap<&str, (usize, Vec<usize>)> = BTreeMap::new();
    for f in &m.findings {
        let b = broken.entry(&f.rule).or_default();
        match f.waiver {
            Some(w) if !b.1.contains(&w) => b.1.push(w),
            Some(_) => {}
            None => b.0 += 1,
        }
    }
    let mut t = Table::new(&["Framework", "Clause", "Control", "Owner", "Evidence", "Gaps"]);
    for c in &m.controls {
        let (mut shows, mut gaps) = (Vec::new(), Vec::new());
        for e in &c.evidence {
            match e {
                Evidence::Rule(r) => {
                    shows.push(format!("rule {}", code(r)));
                    let (n, waived) = broken.get(r.as_str()).cloned().unwrap_or_default();
                    match n {
                        0 => {}
                        1 => gaps.push(format!("{} is broken in 1 place", code(r))),
                        n => gaps.push(format!("{} is broken in {n} places", code(r))),
                    }
                    for w in waived.iter().map(|w| &m.waivers[*w]) {
                        let until = if w.until.is_empty() { String::new() } else { format!(" until {}", w.until) };
                        gaps.push(format!("{} is waived on {}{until}", code(r), code(&w.path)));
                    }
                }
                Evidence::On(t) => {
                    shows.push(code(&t.path));
                    if let Some(s) = m[t.element].status.filter(|s| *s != crate::kinds::Status::Live) {
                        gaps.push(format!("{} is {}", code(&t.path), s.word()));
                    }
                }
            }
        }
        if c.evidence.is_empty() {
            gaps.push("No evidence".into());
        }
        t.row(&[cell(&c.framework), cell(&c.clause), cell(&c.label), cell(&c.owner), listed(&shows), listed(&gaps)]);
    }
    t.0
}

/// Every grant, with the people it reaches through roles inside roles.
fn access(m: &Model) -> Result<String, String> {
    let a = Access::new(m);
    let mut t = Table::new(&["Data", "Granted to", "Rights", "People and teams"]);
    let mut left = MOST_NAMES;
    for (on, to, e) in a.all() {
        let who = a.members(to);
        left = left.checked_sub(1 + who.len()).ok_or("so many people have access that the table would be too long to read")?;
        let inside = if m[on].is_leaf() { "" } else { " and everything in it" };
        // Each comes once here, however many ways in they have.
        let mut who: Vec<Id> = who.into_iter().map(|w| w.0).filter(|w| !m.is(*w, "role")).collect();
        who.dedup();
        let who: Vec<String> = who.into_iter().map(|w| cell(&m[w].label)).collect();
        t.row(&[format!("{}{inside}", cell(&m[on].label)), cell(&m[to].label), cell(&e.label), if who.is_empty() { "Nobody yet".into() } else { who.join(", ") }]);
    }
    Ok(t.0)
}

fn terms(m: &Model) -> BTreeMap<&str, &str> {
    m.terms.iter().map(|t| (t.name.as_str(), t.label.as_str())).collect()
}

fn glossary(m: &Model) -> String {
    // Where each term is held, and the metrics that mean it.
    let mut uses: BTreeMap<&str, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for i in m.walk(ROOT) {
        let e = &m[i];
        for f in e.fields.iter().filter(|f| !f.term.is_empty()) {
            uses.entry(&f.term).or_default().0.push(code(&format!("{}.{}", e.name, f.name)));
        }
        if !e.formula.is_empty() && !e.term.is_empty() {
            let (list, name) = (&mut uses.entry(&e.term).or_default().1, cell(&e.label));
            if !list.contains(&name) {
                list.push(name);
            }
        }
    }
    let mut t = Table::new(&["Term", "Meaning", "Owner", "Also called", "Held in", "Metrics"]);
    for x in &m.terms {
        let (held, metrics) = uses.remove(x.name.as_str()).unwrap_or_default();
        t.row(&[cell(&x.label), cell(&x.means), cell(&x.owner), cell(&x.also.join(", ")), listed(&held), listed(&metrics)]);
    }
    t.0
}

/// What people call each entity, by its name.
fn labels(m: &Model) -> BTreeMap<&str, &str> {
    m.entities.iter().map(|e| (e.name.as_str(), e.label.as_str())).collect()
}

fn columns(m: &Model) -> String {
    let terms = terms(m);
    let entities = labels(m);
    // Only a file that says where columns come from has more to tell.
    let mapped = m.walk(ROOT).into_iter().any(|i| m[i].fields.iter().any(|f| !f.from.is_empty()));
    let classed = m.walk(ROOT).into_iter().any(|i| m[i].fields.iter().any(|f| !f.classes.is_empty()));
    let mut head = vec!["Dataset", "Column", "Type", "Unit", "Meaning"];
    head.extend(["Comes from", "How"].into_iter().filter(|_| mapped));
    head.extend(classed.then_some("Classes"));
    let mut t = Table::new(&head);
    let mut labels: BTreeMap<&str, usize> = BTreeMap::new();
    m.walk(ROOT).into_iter().filter(|&i| !m[i].fields.is_empty()).for_each(|i| *labels.entry(&m[i].label.plain).or_default() += 1);
    for i in m.walk(ROOT) {
        for f in &m[i].fields {
            let mut means = Vec::new();
            if !f.note.is_empty() {
                means.push(f.note.trim_end_matches('.').to_string());
            }
            if f.key {
                means.push("Key".to_string());
            }
            if let Some(e) = entities.get(f.entity.as_str()) {
                means.push(format!("Identifies {e}"));
            }
            if let Some(t) = terms.get(f.term.as_str()) {
                means.push(t.to_string());
            }
            if !f.values.is_empty() {
                means.push(format!("One of {}", f.values.join(", ")));
            }
            if f.null.eq_ignore_ascii_case("yes") {
                means.push("Can be empty".into());
            } else if !f.null.is_empty() {
                means.push(format!("Empty means {}", f.null));
            }
            means.extend([(f.balance, "A balance"), (f.watermark, "Says which rows are new")].into_iter().filter(|x| x.0).map(|x| x.1.to_string()));
            // Two datasets can have one label, so their ids tell them apart.
            let set = if labels[&*m[i].label.plain] > 1 { format!("{} ({})", cell(&m[i].label), code(&m[i].path)) } else { cell(&m[i].label) };
            let mut row = vec![set, code(&f.name), code(&f.kind), cell(&f.unit), cell(&means.join(". "))];
            if mapped {
                let from: Vec<String> = f.from.iter().map(|t| code(&t.path)).collect();
                let how = (!f.how.is_empty()).then(|| f.how.clone()).into_iter().chain((!f.masks.is_empty()).then(|| format!("masks {}", f.masks.join(", "))));
                row.extend([listed(&from), cell(&how.collect::<Vec<_>>().join("; "))]);
            }
            if classed {
                row.push(listed(&f.classes.iter().map(|c| code(&c.class) + inferred(&c.origin)).collect::<Vec<_>>()));
            }
            t.row(&row);
        }
    }
    t.0
}

/// What nobody wrote, but follows from what they did.
fn inferred(o: &Origin) -> &'static str {
    if o.is_inferred() { " (inferred)" } else { "" }
}

fn word(s: Option<Status>) -> String {
    cell(s.map_or("", Status::word))
}

fn elements(m: &Model) -> String {
    let mut t = Table::new(&["Element", "Id", "Kind", "Layer", "Domain", "Owner", "Identifier", "Status"]);
    for i in m.walk(ROOT) {
        let e = &m[i];
        t.row(&[cell(&e.label), code(&e.path), code(&e.kind), cell(&e.layer), cell(&e.domain), cell(&e.owner), code(&e.meta), word(e.status)]);
    }
    t.0
}

fn connections(m: &Model) -> String {
    let mut t = Table::new(&["From", "To", "Relation", "Label", "Volume", "Status"]);
    for e in &m.edges {
        let volume = if e.volume > 0.0 { say_amount(e.volume, &e.unit) } else { String::new() };
        t.row(&[code(&m[e.from].path), code(&m[e.to].path), cell(&e.relation) + inferred(&e.origin), cell(&e.label), cell(&volume), word(e.status)]);
    }
    t.0
}

/// What nobody has checked yet, with the line to change once they have.
fn unconfirmed(m: &Model) -> String {
    let mut t = Table::new(&["What", "Label", "Owner", "Where"]);
    let unsure = |s: Option<Status>| s == Some(Status::Unconfirmed);
    for e in m.walk(ROOT).into_iter().map(|i| &m[i]).filter(|e| unsure(e.status)) {
        t.row(&[code(&e.path), cell(&e.label), cell(&e.owner), code(&e.at.to_string())]);
    }
    for e in m.edges.iter().filter(|e| unsure(e.status)) {
        let what = format!("{} to {}", code(&m[e.from].path), code(&m[e.to].path));
        t.row(&[what, cell(&e.label), cell(&m[e.from].owner), code(&e.at.to_string())]);
    }
    t.0
}
