//! Finds metrics and columns whose meanings clash. It says nothing about a
//! formula it can't follow. The checks on data, in `checks`, run with it.

use crate::diag::Diagnostic;
use crate::expr::column_path;
use crate::kinds::Follow;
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
    let mut first: BTreeMap<&str, (Id, String, String)> = BTreeMap::new();
    for i in m.walk(ROOT) {
        let n = &m[i];
        if n.formula.is_empty() {
            continue;
        }
        let f = read(&feeds, &n.formula, &feeds.stretches(i));
        for x in &f.missing {
            out.push(Diagnostic::warning("W303", &n.at, format!("`{}` uses `{x}`, which nothing feeding it has", n.path)));
        }
        for (x, [a, b]) in &f.either {
            let say = format!("`{}` uses `{x}`, which could be `{a}` or `{b}`. Write which in the formula, such as `{a}`", n.path);
            out.push(Diagnostic::warning("W303", &n.at, say));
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
                let from = f.uses.iter().map(|u| place(m, *u)).collect::<BTreeSet<_>>();
                first.insert(&n.term, (i, f.text, from.into_iter().collect::<Vec<_>>().join(", ")));
            }
            Some((a, _, from)) if m[*a].formula.eq_ignore_ascii_case(&n.formula) && !from.is_empty() && !f.uses.is_empty() => {
                let mine = f.uses.iter().map(|u| place(m, *u)).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ");
                // The same words can still be about two tables.
                if *from != mine {
                    let say = format!("`{}` and `{}` both mean `{}`, but use the same formula on different data: {from} | {mine}", m[*a].path, n.path, n.term);
                    out.push(Diagnostic::error("E304", &n.at, say));
                }
            }
            Some((a, text, _)) if *text != f.text => {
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

/// The columns and metrics each formula names, and whether that's surely all
/// it reads. One that could be either of two columns is left out.
pub(crate) fn uses(m: &Model) -> Vec<(Id, Vec<Place>, bool)> {
    let told: Vec<Id> = m.walk(ROOT).into_iter().filter(|&i| !m[i].formula.is_empty()).collect();
    if told.is_empty() {
        return Vec::new();
    }
    let feeds = Feeds::new(m);
    let one = |i: Id| {
        let from = feeds.stretches(i);
        let f = read(&feeds, &m[i].formula, &from);
        let sure = f.followed && f.missing.is_empty() && f.either.is_empty() && !f.uses.is_empty() && feeds.listed(&from);
        (i, f.uses, sure)
    };
    told.into_iter().map(one).collect()
}

/// A column or metric, as a path.
fn place(m: &Model, (i, k): Place) -> String {
    k.map_or(m[i].path.clone(), |k| column_path(m, i, k))
}

#[derive(Default)]
struct Formula {
    text: String, // canonical, so two spellings of one formula match
    unit: String,
    missing: Vec<String>,
    mixed: Vec<String>,
    balances: Vec<String>,
    /// Names found in two places, with both.
    either: Vec<(String, [String; 2])>,
    /// The columns and metrics it names, each found in only one place.
    uses: Vec<Place>,
    /// Whether every name in it was understood.
    followed: bool,
}

/// A column, by its position in an element, or a whole metric.
type Place = (Id, Option<usize>);

#[derive(Clone, PartialEq)]
enum Bit {
    Word(String),
    Col { text: String, unit: String, balance: bool, at: Option<Place> },
    Other(String),
}

/// Words of SQL that can't be a column unless they're in quotes.
const FIXED: &str = " all and any as asc between by case cast desc distinct else end exists false following from if in interval is like not null nulls or over \
preceding then true unbounded when where ";
/// Words of SQL that are also good names for a column.
const LOOSE: &str = " array bigint boolean coalesce current current_date current_timestamp date day decimal double extract filter first float hour int integer \
last long minute month nullif order partition quarter range row rows second string timestamp try_cast week within year ";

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
    let mut f = Formula { followed: true, ..Formula::default() };
    let (mut simple, mut query) = (true, false);
    let mut bits = Vec::new();
    let rs: Vec<char> = formula.chars().collect();
    let letter = |c: char| c == '_' || c.is_alphabetic();
    // Where a name in quotes ends. Each platform has its own marks.
    let quoted = |i: usize| {
        let end = match rs.get(i)? {
            c @ ('"' | '`') => *c,
            '[' if rs.get(i + 1).is_some_and(|c| letter(*c)) => ']',
            _ => return None,
        };
        rs[i + 1..].iter().position(|c| *c == end).filter(|n| *n > 0).map(|n| i + 1 + n)
    };
    // The next name, and whether it's in quotes.
    let word = |i: &mut usize| {
        if let Some(end) = quoted(*i) {
            let from = std::mem::replace(i, end + 1);
            return (rs[from + 1..end].iter().collect::<String>(), true);
        }
        let from = *i;
        while *i < rs.len() && (letter(rs[*i]) || rs[*i].is_ascii_digit()) {
            *i += 1;
        }
        // A key, as in `site[north].sales`.
        if let Some(end) = quoted(*i).filter(|e| rs[*i] == '[' && rs.get(e + 1) == Some(&'.')) {
            *i = end + 1;
        }
        (rs[from..*i].iter().collect::<String>(), false)
    };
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
            // `1e-5` is one number.
            while i < rs.len() && (letter(rs[i]) || rs[i].is_ascii_digit() || rs[i] == '.' || ("+-".contains(rs[i]) && matches!(rs[from..i], [.., 'e' | 'E']))) {
                i += 1;
            }
            bits.push(Bit::Other(rs[from..i].iter().collect()));
        } else if letter(c) || quoted(i).is_some() {
            let (mut w, mut marked) = word(&mut i);
            let mut table = Vec::new();
            while i + 1 < rs.len() && rs[i] == '.' && (letter(rs[i + 1]) || quoted(i + 1).is_some()) {
                i += 1;
                table.push(std::mem::take(&mut w));
                (w, marked) = word(&mut i);
            }
            let after = rs[i..].iter().position(|c| !c.is_whitespace()).map_or(rs.len(), |n| i + n);
            let next = rs.get(after).copied().unwrap_or(' ');
            let low = w.to_lowercase();
            let before = match bits.last() {
                Some(Bit::Word(b)) => b.as_str(),
                _ => "",
            };
            // What comes after `as` is a type, or a name made up here.
            let made = bits.iter().rev().map_while(|b| if let Bit::Word(w) = b { Some(w) } else { None }).any(|w| w == "as");
            let fixed = next == '(' || made || matches!(before, "nulls" | "current" | "interval") || FIXED.contains(&format!(" {low} "));
            let loose = || {
                let then: String = rs[after..].iter().take_while(|c| letter(**c)).collect::<String>().to_lowercase();
                let span = matches!(&bits[..], [.., Bit::Word(b), Bit::Other(_)] if b == "interval");
                let used = next == '\'' || span || matches!(then.as_str(), "by" | "from" | "between" | "unbounded" | "current");
                LOOSE.contains(&format!(" {low} ")) && (used || m.named(from, &[], &w).is_empty())
            };
            if table.is_empty() && !marked && (fixed || loose()) {
                simple &= total(&low).is_some() || low == "distinct";
                bits.push(Bit::Word(total(&low).map_or(low, String::from)));
            } else if table.is_empty() && !marked && low == "select" {
                query = true;
                bits.push(Bit::Word(low));
            } else {
                bits.push(column(m, from, &table, &w, &mut f));
            }
        } else {
            simple &= "+-*/()".contains(c);
            bits.push(Bit::Other(c.into()));
            i += 1;
        }
    }
    if query {
        // It names tables, and makes up names of its own.
        (simple, f.followed) = (false, false);
        f.missing.clear();
        f.either.clear();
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
fn column(m: &Feeds, from: &[(usize, usize)], table: &[String], name: &str, f: &mut Formula) -> Bit {
    let full = if table.is_empty() { name.to_lowercase() } else { format!("{}.{name}", table.join(".")).to_lowercase() };
    let mut hits = m.named(from, table, name);
    // A part of a column that holds a record, such as `address.city`.
    if let (true, [table @ .., name]) = (hits.is_empty(), table) {
        hits = m.named(from, table, name);
    }
    // Naming the only source it has says nothing new.
    let full = if hits.is_empty() && m.only(from, table) { name.to_lowercase() } else { full };
    if hits.is_empty() && m.lacks(from, table) && !f.missing.contains(&full) {
        f.missing.push(full.clone());
    }
    f.followed &= !hits.is_empty() || f.missing.contains(&full);
    if let [Bit::Col { at: Some(a), .. }, Bit::Col { at: Some(b), .. }] = hits[..]
        && f.either.iter().all(|e| e.0 != full)
    {
        f.either.push((full.clone(), [place(m.m, a), place(m.m, b)]));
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
    /// How many things that could hold columns, and list none, come before
    /// each position.
    blank: Vec<usize>,
}

/// Whether data could come along a line. People, rules and hosts are joined to
/// a metric without feeding it.
fn feeds(m: &Model, e: &Edge, from: Id) -> bool {
    let plain = || !matches!(m[from].layer.as_str(), "intent" | "business" | "governance") || !m[from].is_leaf();
    e.rel().is_some_and(|r| r.follow == Follow::Data || (r.follow == Follow::Request && plain()))
}

/// The parts of a sorted list that fall in some stretches of the drawing.
fn within<'a, T>(list: &'a [T], from: &'a [(usize, usize)], at: impl Fn(&T) -> usize + Copy + 'a) -> impl Iterator<Item = &'a T> {
    from.iter().flat_map(move |&(a, b)| list[list.partition_point(|x| at(x) < a)..].iter().take_while(move |x| at(x) < b))
}

impl<'a> Feeds<'a> {
    pub fn new(m: &'a Model) -> Self {
        let mut f = Self { m, tree: m.spans(), from: BTreeMap::new(), columns: BTreeMap::new(), metrics: BTreeMap::new(), sets: BTreeMap::new(), blank: vec![0] };
        let mut seen = BTreeSet::new();
        // An inferred line only repeats a `from`.
        for e in m.edges.iter().filter(|e| !e.origin.is_inferred()) {
            let (from, to) = e.flow();
            for (to, from) in [Some((to, from)), e.both.then_some((from, to))].into_iter().flatten() {
                if f.tree.has(from) && feeds(m, e, from) && seen.insert((to, from)) {
                    f.from.entry(to).or_default().push(from);
                }
            }
        }
        for (i, &id) in f.tree.order.iter().enumerate() {
            let n = &m[id];
            for (k, c) in n.fields.iter().enumerate() {
                f.columns.entry(c.name.to_lowercase()).or_default().push((i, k));
            }
            if !n.formula.is_empty() {
                f.metrics.entry(n.name.to_lowercase()).or_default().push(i);
            }
            f.sets.entry(n.name.to_lowercase()).or_default().push(i);
            if let Some(last) = n.meta.rsplit('.').next().filter(|l| !l.is_empty()) {
                f.sets.entry(last.to_lowercase()).or_default().push(i);
            }
            f.blank.push(f.blank[i] + usize::from(n.is_leaf() && n.fields.is_empty() && n.formula.is_empty()));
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

    /// Whether an element goes by these names, which can start partway along
    /// its path, or along the real name in its `meta`.
    fn called(&self, mut i: Id, table: &[String]) -> bool {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let meta: Vec<&str> = self.m[i].meta.split('.').collect();
        if table.len() <= meta.len() && meta[meta.len() - table.len()..].iter().zip(table).all(|(a, b)| same(a, b)) {
            return true;
        }
        for (n, name) in table.iter().enumerate().rev() {
            if i == ROOT || !same(&self.m[i].name, name) {
                return false;
            }
            i = self.m[i].parent.filter(|_| n > 0).unwrap_or(ROOT);
        }
        true
    }

    /// Columns and metrics with a name. It stops at two, which is one too many.
    fn named(&self, from: &[(usize, usize)], table: &[String], name: &str) -> Vec<Bit> {
        let low = name.to_lowercase();
        let at = |i: usize| (self.tree.order[i], &self.m[self.tree.order[i]]);
        let columns = self.columns.get(&low).map_or(&[][..], |v| v);
        let hits = within(columns, from, |c| c.0).filter(|c| table.is_empty() || self.called(at(c.0).0, table)).map(|c| {
            let ((i, n), k) = (at(c.0), c.1);
            let f = &n.fields[k];
            Bit::Col { text: format!("{}.{}", n.path, f.name).to_lowercase(), unit: f.unit.clone(), balance: f.balance, at: Some((i, Some(k))) }
        });
        let metrics = self.metrics.get(&low).map_or(&[][..], |v| v);
        // A metric can be named by its whole path as well.
        let inside = |i: Id| table.is_empty() || self.m[i].parent.is_some_and(|p| p != ROOT && self.called(p, table));
        let others = within(metrics, from, |i| *i).map(|i| at(*i)).filter(|(i, n)| n.field(name).is_none() && inside(*i));
        hits.chain(others.map(|(i, n)| Bit::Col { text: n.path.to_lowercase(), unit: n.unit.clone(), balance: false, at: Some((i, None)) })).take(2).collect()
    }

    /// The feeding elements that a table's name could mean.
    fn tables<'b>(&'b self, from: &'b [(usize, usize)], table: &'b [String]) -> impl Iterator<Item = &'b Element> {
        let all = table.last().and_then(|t| self.sets.get(&t.to_lowercase())).map_or(&[][..], |v| v);
        within(all, from, |i| *i).map(|i| self.tree.order[*i]).filter(|i| self.called(*i, table)).map(|i| &self.m[i])
    }

    /// Whether a table is the one source, and doesn't list its columns.
    fn only(&self, from: &[(usize, usize)], table: &[String]) -> bool {
        matches!(from, [(a, b)] if b - a == 1) && self.tables(from, table).any(|e| e.fields.is_empty())
    }

    /// Whether everything that feeds it says what columns it has.
    fn listed(&self, from: &[(usize, usize)]) -> bool {
        !from.is_empty() && from.iter().all(|s| self.blank[s.1] == self.blank[s.0])
    }

    /// Whether a name nothing has is surely a mistake. It isn't when it could
    /// be in something that doesn't list its columns.
    fn lacks(&self, from: &[(usize, usize)], table: &[String]) -> bool {
        let mut known = self.tables(from, table).peekable();
        if known.peek().is_some() { known.all(|e| !e.fields.is_empty()) } else { self.listed(from) }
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
