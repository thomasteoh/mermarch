//! Finds metrics and columns whose meanings clash. It says nothing about a
//! formula it can't follow. The checks on data, in `checks`, run with it.

use crate::diag::Diagnostic;
use crate::model::*;
use std::collections::{BTreeMap, BTreeSet};

pub fn review(m: &Model) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for t in &m.terms {
        if t.owner.is_empty() {
            out.push(Diagnostic::warning("W301", &t.at, format!("the term `{}` has no owner", t.name)));
        }
        if t.means.is_empty() {
            out.push(Diagnostic::warning("W302", &t.at, format!("the term `{}` has no definition", t.name)));
        }
    }
    let feeds = Feeds::new(m);
    let mut first: BTreeMap<&str, (Id, String)> = BTreeMap::new();
    for i in m.walk(ROOT) {
        let n = &m[i];
        if n.formula.is_empty() {
            continue;
        }
        let f = read(&feeds, &n.formula, &feeds.stretches(i));
        for x in &f.missing {
            out.push(Diagnostic::warning("W303", &n.at, format!("`{}` uses `{x}`, which nothing feeding it has", n.path)));
        }
        for x in &f.mixed {
            out.push(Diagnostic::error("E301", &n.at, format!("`{}` adds {x}", n.path)));
        }
        for x in &f.balances {
            let say = format!("`{}` sums `{x}`, which is a balance, so it's wrong over more than one date", n.path);
            out.push(Diagnostic::error("E302", &n.at, say));
        }
        if !f.unit.is_empty() && !n.unit.is_empty() && f.mixed.is_empty() && !f.unit.eq_ignore_ascii_case(&n.unit) {
            out.push(Diagnostic::error("E303", &n.at, format!("`{}` is in {}, but its formula gives {}", n.path, n.unit, f.unit)));
        }
        if n.term.is_empty() {
            if !m.terms.is_empty() {
                out.push(Diagnostic::warning("W304", &n.at, format!("the metric `{}` has no term, add one with `means`", n.path)));
            }
            continue;
        }
        match first.get(n.term.as_str()) {
            None => {
                first.insert(&n.term, (i, f.text));
            }
            Some((a, text)) if *text != f.text => {
                let a = &m[*a];
                let say = format!("`{}` and `{}` both mean `{}` but use different formulas: {} | {}", a.path, n.path, n.term, a.formula, n.formula);
                out.push(Diagnostic::error("E304", &n.at, say));
            }
            _ => {}
        }
    }
    out.extend(crate::concepts::review(m));
    out.extend(crate::checks::review(m));
    out
}

/// Names in formulas that nothing feeding the metric has.
pub(crate) fn missing(m: &Model) -> Vec<(Id, Vec<String>)> {
    let feeds = Feeds::new(m);
    let told = m.walk(ROOT).into_iter().filter(|&i| !m[i].formula.is_empty());
    told.map(|i| (i, read(&feeds, &m[i].formula, &feeds.stretches(i)).missing)).filter(|x| !x.1.is_empty()).collect()
}

/// The columns each metric's formula names. One that could be either of two
/// columns is left out.
pub(crate) fn uses(m: &Model) -> Vec<(Id, Vec<Place>)> {
    let told: Vec<Id> = m.walk(ROOT).into_iter().filter(|&i| !m[i].formula.is_empty()).collect();
    if told.is_empty() {
        return Vec::new();
    }
    let feeds = Feeds::new(m);
    told.into_iter().map(|i| (i, read(&feeds, &m[i].formula, &feeds.stretches(i)).uses)).collect()
}

#[derive(Default)]
struct Formula {
    text: String, // canonical, so two spellings of one formula match
    unit: String,
    missing: Vec<String>,
    mixed: Vec<String>,
    balances: Vec<String>,
    /// The columns it names, each found in only one place.
    uses: Vec<Place>,
}

/// A column, by its position in an element.
type Place = (Id, usize);

#[derive(Clone, PartialEq)]
enum Bit {
    Word(String),
    Col { text: String, unit: String, balance: bool, at: Option<Place> },
    Other(String),
}

const WORDS: &str = " all and any array as asc between bigint boolean by case cast coalesce current_date current_timestamp date day decimal \
desc distinct double else end exists extract false filter first float following from hour if in int integer interval is last like long minute month not null \
nullif nulls or order over partition preceding quarter range row rows second string then timestamp true try_cast unbounded week when where within year ";

fn total(w: &str) -> Option<&'static str> {
    Some(match w {
        "sum" => "sum",
        "avg" | "average" | "mean" => "avg",
        "min" => "min",
        "max" => "max",
        "count" => "count",
        _ => return None,
    })
}

fn read(m: &Feeds, formula: &str, from: &[(usize, usize)]) -> Formula {
    let mut f = Formula::default();
    let mut simple = true;
    let mut bits = Vec::new();
    let rs: Vec<char> = formula.chars().collect();
    let letter = |c: char| c == '_' || c.is_alphabetic();
    let mut i = 0;
    while i < rs.len() {
        let c = rs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '\'' {
            let from = i;
            i += 1;
            while i < rs.len() && rs[i] != c {
                i += 1;
            }
            i = (i + 1).min(rs.len());
            bits.push(Bit::Other(rs[from..i].iter().collect()));
            simple = false;
        } else if c.is_ascii_digit() {
            let from = i;
            while i < rs.len() && (rs[i].is_ascii_digit() || rs[i] == '.') {
                i += 1;
            }
            bits.push(Bit::Other(rs[from..i].iter().collect()));
        } else if letter(c) {
            let word = |i: &mut usize| {
                let from = *i;
                while *i < rs.len() && (letter(rs[*i]) || rs[*i].is_ascii_digit()) {
                    *i += 1;
                }
                rs[from..*i].iter().collect::<String>()
            };
            let (mut w, mut table) = (word(&mut i), String::new());
            while i + 1 < rs.len() && rs[i] == '.' && letter(rs[i + 1]) {
                i += 1;
                table = std::mem::take(&mut w);
                w = word(&mut i);
            }
            let call = rs[i..].iter().find(|c| !c.is_whitespace()) == Some(&'(');
            let low = w.to_lowercase();
            if table.is_empty() && (call || WORDS.contains(&format!(" {low} "))) {
                simple &= total(&low).is_some() || low == "distinct";
                bits.push(Bit::Word(total(&low).map_or(low, String::from)));
            } else {
                bits.push(column(m, from, &table, &w, &mut f));
            }
        } else {
            simple &= "+-*/()".contains(c);
            bits.push(Bit::Other(c.into()));
            i += 1;
        }
    }
    let text: Vec<&str> = bits
        .iter()
        .map(|b| match b {
            Bit::Word(t) | Bit::Other(t) | Bit::Col { text: t, .. } => t.as_str(),
        })
        .collect();
    f.text = text.join(" ");
    if simple {
        let unit = Units { f: &mut f, b: &bits, i: 0, depth: 0 }.sum("");
        f.unit = unit;
    }
    f
}

/// A name is a column of something that feeds the metric, or another metric.
fn column(m: &Feeds, from: &[(usize, usize)], table: &str, name: &str, f: &mut Formula) -> Bit {
    let full = if table.is_empty() { name.to_lowercase() } else { format!("{table}.{name}").to_lowercase() };
    let hits = m.named(from, table, name);
    // Naming the only source it has says nothing new.
    let full = if hits.is_empty() && m.only(from, table) { name.to_lowercase() } else { full };
    if hits.is_empty() && m.described(from, table) && !f.missing.contains(&full) {
        f.missing.push(full.clone());
    }
    match <[Bit; 1]>::try_from(hits) {
        Ok([b]) => {
            if let Bit::Col { at: Some(at), .. } = &b {
                f.uses.push(*at);
            }
            b
        }
        Err(_) => Bit::Col { text: full, unit: String::new(), balance: false, at: None }, // could be either, so nothing is assumed
    }
}

/// What each element is drawn from. A line from a container is one fact, so
/// it's kept as one, and columns inside the container are found by position.
pub(crate) struct Feeds<'a> {
    m: &'a Model,
    tree: Spans,
    from: BTreeMap<Id, Vec<Id>>,
    /// Positions of columns, metrics and datasets by name, in drawing order.
    columns: BTreeMap<String, Vec<(usize, usize)>>,
    metrics: BTreeMap<String, Vec<usize>>,
    sets: BTreeMap<String, Vec<usize>>,
    /// How many elements with columns come before each position.
    before: Vec<usize>,
}

/// The parts of a sorted list that fall in some stretches of the drawing.
fn within<'a, T>(list: &'a [T], from: &'a [(usize, usize)], at: impl Fn(&T) -> usize + Copy + 'a) -> impl Iterator<Item = &'a T> {
    from.iter().flat_map(move |&(a, b)| list[list.partition_point(|x| at(x) < a)..].iter().take_while(move |x| at(x) < b))
}

impl<'a> Feeds<'a> {
    pub fn new(m: &'a Model) -> Self {
        let mut f = Self { m, tree: m.spans(), from: BTreeMap::new(), columns: BTreeMap::new(), metrics: BTreeMap::new(), sets: BTreeMap::new(), before: vec![0] };
        let mut seen = BTreeSet::new();
        // A decision doesn't feed a metric, and an inferred line only repeats a
        // `from`.
        for e in m.edges.iter().filter(|e| e.relation != "addresses" && !e.origin.is_inferred()) {
            let (from, to) = e.flow();
            for (to, from) in [Some((to, from)), e.both.then_some((from, to))].into_iter().flatten() {
                if f.tree.has(from) && seen.insert((to, from)) {
                    f.from.entry(to).or_default().push(from);
                }
            }
        }
        for (i, &id) in f.tree.order.iter().enumerate() {
            let n = &m[id];
            for (k, c) in n.fields.iter().enumerate() {
                f.columns.entry(c.name.to_ascii_lowercase()).or_default().push((i, k));
            }
            if !n.formula.is_empty() {
                f.metrics.entry(n.name.to_ascii_lowercase()).or_default().push(i);
            }
            if !n.fields.is_empty() {
                f.sets.entry(n.name.to_ascii_lowercase()).or_default().push(i);
            }
            f.before.push(f.before[i] + usize::from(!n.fields.is_empty()));
        }
        f
    }

    /// What lines lead from, to an element or to a container around it.
    pub fn sources(&self, to: Id) -> Vec<Id> {
        let (mut out, mut seen, mut up) = (Vec::new(), BTreeSet::new(), Some(to));
        while let Some(i) = up {
            out.extend(self.from.get(&i).into_iter().flatten().filter(|f| seen.insert(**f)));
            up = self.m[i].parent;
        }
        out
    }

    /// The positions of those sources and everything in them, without overlaps.
    fn stretches(&self, to: Id) -> Vec<(usize, usize)> {
        let mut all: Vec<_> = self.sources(to).into_iter().map(|i| self.tree.of(i)).collect();
        all.sort_unstable();
        let mut end = 0;
        all.retain(|s| {
            let new = s.1 > end;
            end = end.max(s.1);
            new
        });
        all
    }

    /// Columns and metrics with a name. It stops at two, which is one too many.
    fn named(&self, from: &[(usize, usize)], table: &str, name: &str) -> Vec<Bit> {
        let low = name.to_ascii_lowercase();
        let at = |i: usize| &self.m[self.tree.order[i]];
        let columns = self.columns.get(&low).map_or(&[][..], |v| v);
        let hits = within(columns, from, |c| c.0).filter(|c| table.is_empty() || at(c.0).name.eq_ignore_ascii_case(table)).map(|c| {
            let (n, f) = (at(c.0), &at(c.0).fields[c.1]);
            Bit::Col { text: format!("{}.{}", n.path, f.name).to_lowercase(), unit: f.unit.clone(), balance: f.balance, at: Some((self.tree.order[c.0], c.1)) }
        });
        let metrics = self.metrics.get(&low).filter(|_| table.is_empty()).map_or(&[][..], |v| v);
        let others = within(metrics, from, |i| *i).filter(|i| at(**i).field(name).is_none());
        hits.chain(others.map(|i| Bit::Col { text: at(*i).path.to_lowercase(), unit: at(*i).unit.clone(), balance: false, at: None })).take(2).collect()
    }

    /// Whether a table is the one source, and doesn't list its columns.
    fn only(&self, from: &[(usize, usize)], table: &str) -> bool {
        matches!(from, [(a, b)] if b - a == 1 && self.m[self.tree.order[*a]].name.eq_ignore_ascii_case(table)) && !self.described(from, table)
    }

    /// Whether any source says what columns it has.
    fn described(&self, from: &[(usize, usize)], table: &str) -> bool {
        if table.is_empty() {
            return from.iter().any(|s| self.before[s.1] > self.before[s.0]);
        }
        self.sets.get(&table.to_ascii_lowercase()).is_some_and(|v| within(v, from, |i| *i).next().is_some())
    }
}

/// Follows a simple formula. An empty unit means unknown, and is never
/// reported.
struct Units<'a> {
    f: &'a mut Formula,
    b: &'a [Bit],
    i: usize,
    depth: usize,
}

impl Units<'_> {
    fn sign(&self) -> &str {
        match self.b.get(self.i) {
            Some(Bit::Other(s)) => s,
            _ => "",
        }
    }
    fn sum(&mut self, inside: &str) -> String {
        let mut unit = self.product(inside);
        while matches!(self.sign(), "+" | "-") {
            self.i += 1;
            let next = self.product(inside);
            if !unit.is_empty() && !next.is_empty() && !unit.eq_ignore_ascii_case(&next) {
                self.f.mixed.push(format!("{unit} to {next}"));
            }
            if unit.is_empty() {
                unit = next;
            }
        }
        unit
    }
    fn product(&mut self, inside: &str) -> String {
        let mut unit = self.part(inside);
        while matches!(self.sign(), "*" | "/") {
            self.i += 1;
            self.part(inside);
            unit.clear();
        }
        unit
    }
    fn part(&mut self, inside: &str) -> String {
        let Some(b) = self.b.get(self.i).cloned() else { return String::new() };
        self.i += 1;
        if self.depth > 100 {
            return String::new();
        }
        self.depth += 1;
        let out = match b {
            Bit::Other(s) if s == "-" || s == "+" => self.part(inside),
            Bit::Other(s) if s == "(" => {
                let u = self.sum(inside);
                if self.sign() == ")" {
                    self.i += 1;
                }
                u
            }
            Bit::Word(w) if w == "distinct" => self.part(inside),
            Bit::Word(w) if self.sign() == "(" => {
                let u = self.part(&w);
                if w == "count" { String::new() } else { u }
            }
            Bit::Col { text, unit, balance, .. } => {
                if balance && inside == "sum" && !self.f.balances.contains(&text) {
                    self.f.balances.push(text);
                }
                unit
            }
            _ => String::new(),
        };
        self.depth -= 1;
        out
    }
}
