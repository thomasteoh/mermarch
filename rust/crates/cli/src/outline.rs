//! Which names a source declares and where it uses them, read from tokens. It
//! still works when the source has mistakes, and finds the exact words that a
//! rename has to change.

use crate::tokens::{Kind, Token, tokens};
use crate::words::Where;
use std::collections::{BTreeMap, BTreeSet};

/// Names from the outside in, without quotes or loop keys. What a module makes
/// is under its name with `MODULE` in front, which no name can hold.
pub type Path = Vec<String>;
const MODULE: char = '\0';

/// What a name stands for. Each sort has its own names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Element,
    Column,
    Term,
    Entity,
    Source,
    Style,
    View,
    Trace,
    Kind,
    Module,
    Environment,
    Rule,
    Pattern,
    Class,
    Control,
    Value,
}

/// A place in a file, in characters from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub file: usize,
    pub line: u32,
    pub col: u32,
    pub len: u32,
}

/// A word that names something, with the whole way to it.
#[derive(Clone, Debug)]
pub struct Use {
    pub sort: Sort,
    pub path: Path,
    pub at: Place,
}

/// A name as it's written, before anyone knows what it means.
struct Mention {
    sort: Sort,
    path: Path,
    at: Vec<Place>,
    /// Where it can be seen from.
    scope: Path,
    how: Seen,
}

#[derive(Clone, Debug, PartialEq)]
enum Seen {
    Plain,
    /// An arrow makes an element when there's none.
    Makes,
    /// It could be plain words, so it only counts when there's such a thing.
    Maybe,
    /// Whatever a module is given by this name.
    Given(String, String),
}

#[derive(Clone, Debug)]
pub struct Declared {
    pub sort: Sort,
    pub path: Path,
    pub kind: String,
    pub label: String,
    pub at: Place,
    /// The last line it covers.
    pub end: u32,
}

/// Files that are read together, the first being the one that was asked for.
#[derive(Default)]
pub struct Outline {
    pub declared: Vec<Declared>,
    /// Properties that the file's own kinds declare, and what its modules are
    /// given: whose it is, the name, and the type as it's written.
    pub props: Vec<(String, String, String)>,
    pub used: Vec<Use>,
    said: Vec<Mention>,
}

/// What an open brace holds.
#[derive(Clone)]
enum Block {
    /// Statements, inside an element or the same place as around it.
    In {
        scope: Path,
        declared: Option<usize>,
        place: Where,
    },
    Record,
}

const MOST_FILES: usize = 1000;

/// Gives the number and text of a file by its path from another file's number.
type Load<'l, 'a> = &'l mut dyn FnMut(usize, &str) -> Option<(usize, &'a str)>;

/// Reads a file and what it includes.
pub fn outline<'a>(file: usize, src: &str, load: Load<'_, 'a>) -> Outline {
    let mut out = Outline::default();
    let mut seen = BTreeSet::from([file]);
    let mut todo = read(file, src, vec![], &mut out);
    while let Some((from, path, scope)) = todo.pop() {
        if let Some((n, text)) = load(from, &path)
            && seen.len() < MOST_FILES
            && seen.insert(n)
        {
            todo.extend(read(n, text, scope, &mut out));
        }
    }
    out.settle();
    out
}

type Include = (usize, String, Path);

struct Reader<'a, 'b> {
    file: usize,
    t: Vec<Token<'a>>,
    out: &'b mut Outline,
    open: Vec<Block>,
    more: Vec<Include>,
}

fn read(file: usize, src: &str, scope: Path, out: &mut Outline) -> Vec<Include> {
    let t: Vec<Token> = tokens(src).into_iter().filter(|t| t.kind != Kind::Comment).collect();
    let mut r = Reader { file, t, out, open: vec![Block::In { place: if scope.is_empty() { Where::Top } else { Where::Element }, scope, declared: None }], more: vec![] };
    let mut i = 0;
    while i < r.t.len() {
        i = r.statement(i).max(i + 1);
    }
    r.notes();
    r.more
}

/// What can be written at the end of a cut off source: the names around it,
/// and the settings that go there.
pub fn end(src: &str) -> (Path, Where) {
    let mut out = Outline::default();
    let t: Vec<Token> = tokens(src).into_iter().filter(|t| t.kind != Kind::Comment).collect();
    let mut r = Reader { file: 0, t, out: &mut out, open: vec![Block::In { scope: vec![], declared: None, place: Where::Top }], more: vec![] };
    let mut i = 0;
    while i < r.t.len() {
        i = r.statement(i).max(i + 1);
    }
    r.scope()
}

impl Reader<'_, '_> {
    fn place(&self, i: usize) -> Place {
        let t = &self.t[i];
        Place { file: self.file, line: t.line, col: t.col, len: t.len() }
    }
    fn sign(&self, i: usize, s: &str) -> bool {
        self.t.get(i).is_some_and(|t| t.is(s))
    }
    fn name(&self, i: usize) -> Option<String> {
        self.t.get(i)?.name()
    }
    fn word(&self, i: usize) -> &str {
        self.t.get(i).filter(|t| t.kind == Kind::Word).map_or("", |t| t.text)
    }
    fn text(&self, i: usize) -> String {
        self.t.get(i).filter(|t| t.kind == Kind::Text).and_then(Token::name).unwrap_or_default()
    }
    fn over(&self, i: usize) -> bool {
        self.t.get(i).is_none_or(|t| matches!(t.kind, Kind::Line | Kind::End))
    }

    /// `[^policy]` in a label cites a source.
    fn notes(&mut self) {
        for t in self.t.iter().filter(|t| t.kind == Kind::Text) {
            let mut from = 0;
            while let Some(a) = t.text[from..].find("[^").map(|a| from + a + 2) {
                let Some(b) = t.text[a..].find(']').map(|b| a + b) else { break };
                let at = Place { file: self.file, line: t.line, col: t.col + t.text[..a].chars().count() as u32, len: t.text[a..b].chars().count() as u32 };
                self.out.used.push(Use { sort: Sort::Source, path: vec![t.text[a..b].into()], at });
                from = b;
            }
        }
    }

    /// `a.b[key].c`, and the token after it.
    fn path(&self, mut i: usize) -> Option<(Path, Vec<Place>, usize)> {
        let (mut path, mut at) = (vec![], vec![]);
        loop {
            path.push(self.name(i)?);
            at.push(self.place(i));
            i += 1;
            if self.sign(i, "[") {
                i = self.close(i);
            }
            if !(self.sign(i, ".") && self.name(i + 1).is_some()) {
                return Some((path, at, i));
            }
            i += 1;
        }
    }

    /// `azure.sql_database` is one name, dots and all.
    fn dotted(&self, i: usize) -> Option<(String, Place, usize)> {
        let (path, at, next) = self.path(i)?;
        let (a, b) = (at[0], at[at.len() - 1]);
        let place = if a.line == b.line { Place { len: b.col + b.len - a.col, ..a } } else { a };
        Some((path.join("."), place, next))
    }

    /// The token after the bracket that closes this one, or the end.
    fn close(&self, mut i: usize) -> usize {
        let mut deep = 0i32;
        while let Some(t) = self.t.get(i) {
            i += 1;
            if t.kind == Kind::Sign {
                match t.text {
                    "[" | "(" | "{" => deep += 1,
                    "]" | ")" | "}" => deep -= 1,
                    _ => {}
                }
            }
            if deep <= 0 {
                break;
            }
        }
        i
    }

    fn scope(&self) -> (Path, Where) {
        self.open
            .iter()
            .rev()
            .find_map(|b| match b {
                Block::In { scope, place, .. } => Some((scope.clone(), *place)),
                Block::Record => None,
            })
            .unwrap_or((vec![], Where::Top))
    }

    fn declare(&mut self, sort: Sort, path: Path, at: Place, kind: String, label: String) -> usize {
        self.out.used.push(Use { sort, path: path.clone(), at });
        self.out.declared.push(Declared { sort, path, kind, label, at, end: at.line });
        self.out.declared.len() - 1
    }

    /// Notes a use of a name, and gives the token after it.
    fn mention(&mut self, sort: Sort, i: usize, how: Seen) -> Option<(Path, usize)> {
        let (path, at, next) = match sort {
            Sort::Kind => self.dotted(i).map(|(name, at, next)| (vec![name], vec![at], next))?,
            _ => self.path(i)?,
        };
        self.out.said.push(Mention { sort, path: path.clone(), at, scope: self.scope().0, how });
        Some((path, next))
    }

    /// Names with commas between them, which may be in brackets.
    fn mentions(&mut self, sort: Sort, mut i: usize, how: Seen) -> usize {
        i += usize::from(self.sign(i, "["));
        while let Some((_, next)) = self.mention(sort, i, how.clone()) {
            i = next;
            if self.sign(i, ",") {
                i += 1;
                while self.t.get(i).is_some_and(|t| t.kind == Kind::Line) {
                    i += 1;
                }
            }
        }
        i + usize::from(self.sign(i, "]"))
    }

    /// Kinds and classes in a test, such as `every dataset where d has pii`.
    fn test(&mut self, i: usize) {
        match self.word(i) {
            "every" | "is" if self.name(i + 1).is_some() => drop(self.mention(Sort::Kind, i + 1, Seen::Plain)),
            "has" if self.name(i + 1).is_some() => drop(self.mention(Sort::Class, i + 1, Seen::Maybe)),
            _ => {}
        }
    }

    /// `word name "Label" { ... }`, or nothing when it's about something else.
    fn definition(&mut self, word: &str, i: usize, scope: &Path) -> Option<(Block, usize)> {
        use Sort::*;
        let (sort, place) = match word {
            "term" => (Term, Where::Term),
            "entity" => (Entity, Where::Term),
            "class" => (Class, Where::Term),
            "ref" => (Source, Where::Top),
            "style" => (Style, Where::Look),
            "view" => (View, Where::View),
            "trace" => (Trace, Where::Trace),
            "kind" => (Kind, Where::Kind),
            "module" => (Module, Where::Element),
            "environment" => (Environment, Where::Top),
            "rule" => (Rule, Where::Rule),
            "pattern" => (Pattern, Where::Pattern),
            "control" => (Control, Where::Control),
            _ => return None,
        };
        let (name, at, next) = self.dotted(i + 1)?;
        let text = self.t.get(next).is_some_and(|t| t.kind == crate::tokens::Kind::Text);
        let block = self.sign(next + usize::from(text), "{");
        // `view layers`, `trace x up` and `style all { }` name nothing new.
        let new = match sort {
            Style => !(name.contains('.') || text || is_pick(&name)),
            View | Trace | Environment | Rule | Pattern | Module => block,
            _ => true,
        };
        if !new && sort != Style {
            return None;
        }
        if !new {
            self.mention(Kind, i + 1, Seen::Maybe);
            return Some((Block::In { scope: scope.clone(), declared: None, place }, next));
        }
        // A kind's own kind is what it's built on.
        let parent = (matches!(sort, Kind | Entity) && self.sign(next, ":")).then(|| self.dotted(next + 1)).flatten();
        let next = match &parent {
            Some(_) => self.mention(sort, next + 1, Seen::Plain).map_or(next, |m| m.1),
            None => next,
        };
        let label = self.text(next);
        let d = self.declare(sort, vec![name.clone()], at, parent.filter(|_| sort == Kind).map_or(word.to_string(), |p| p.0), label);
        let scope = if sort == Module { vec![format!("{MODULE}{name}")] } else { scope.clone() };
        Some((Block::In { scope, declared: Some(d), place }, next))
    }

    /// Reads one statement and gives where the next one starts.
    fn statement(&mut self, start: usize) -> usize {
        let mut i = start;
        if self.over(i) {
            return i + 1;
        }
        if self.sign(i, "}") {
            if self.open.len() > 1
                && let Some(Block::In { declared: Some(d), .. }) = self.open.pop()
            {
                self.out.declared[d].end = self.t[i].line;
            }
            return i + 1;
        }
        let (scope, place) = self.scope();
        let around = self.open.last().and_then(|b| if let Block::In { declared, .. } = b { *declared } else { None });
        let mut inner = Block::In { scope: scope.clone(), declared: None, place };
        let within = |place| Block::In { scope: scope.clone(), declared: None, place };
        let word = self.word(i).to_string();
        let follows = self.name(i + 1).is_some();
        let listed = follows || self.sign(i + 1, "[");
        let draws = matches!(place, Where::Top | Where::Element);
        let mut test = false;
        if follows
            && place == Where::Top
            && scope.is_empty()
            && let Some((b, next)) = self.definition(&word, i, &scope)
        {
            return self.rest(next, b, false);
        }
        match (word.as_str(), place) {
            ("let", _) if follows => {
                self.declare(Sort::Value, vec![self.name(i + 1).unwrap_or_default()], self.place(i + 1), "value".into(), String::new());
                inner = Block::Record;
                i += 2;
            }
            ("for", _) if follows => {
                self.declare(Sort::Value, vec![self.name(i + 1).unwrap_or_default()], self.place(i + 1), "loop value".into(), String::new());
                (i, test) = (i + 2, true);
            }
            ("if" | "else" | "needs", _) => (i, test) = (i + 1, true),
            ("make", Where::Pattern) => {
                inner = within(Where::Top);
                i += 1;
            }
            ("given", Where::Element) if follows && self.sign(i + 2, ":") => {
                let (name, at) = (self.name(i + 1).unwrap_or_default(), self.place(i + 1));
                let (kind, next) = self.kind_of_value(i + 3);
                let module = scope.first().map_or("", |s| s.trim_start_matches(MODULE)).to_string();
                self.out.props.push((module, name.clone(), kind.clone()));
                self.declare(Sort::Value, vec![name], at, format!("given, {kind}"), String::new());
                inner = within(Where::Prop);
                i = next;
            }
            ("type", Where::Top) if follows && self.sign(i + 2, ":") => {
                let (name, at) = (self.name(i + 1).unwrap_or_default(), self.place(i + 1));
                let (kind, next) = self.kind_of_value(i + 3);
                self.declare(Sort::Value, vec![name], at, format!("type, {kind}"), String::new());
                inner = within(Where::Column);
                i = next;
            }
            ("include", _) if follows => {
                let path = self.text(i + 1);
                self.more.push((self.file, path, scope.clone()));
                i += 2;
            }
            ("row" | "column" | "only" | "focus" | "without" | "why", Where::Top | Where::Element | Where::View) if follows => i = self.mentions(Sort::Element, i + 1, Seen::Plain),
            ("trace", Where::Top | Where::View) if follows => i = self.mention(Sort::Element, i + 1, Seen::Plain).map_or(i + 1, |m| m.1),
            ("extend", _) if follows && draws => {
                if let Some((path, next)) = self.mention(Sort::Element, i + 1, Seen::Plain) {
                    // Settled later, so what's inside is looked up from here.
                    inner = Block::In { scope: [scope.clone(), path].concat(), declared: None, place: Where::Element };
                    i = next;
                }
            }
            ("moved", Where::Top) if follows => {
                // The old name has nothing behind it any more.
                let next = self.path(i + 1).map_or(i + 1, |p| p.2);
                i = if self.word(next) == "to" { self.mention(Sort::Element, next + 1, Seen::Plain).map_or(next, |m| m.1) } else { next };
            }
            ("waive", Where::Top) if follows => {
                let next = self.mention(Sort::Rule, i + 1, Seen::Plain).map_or(i + 1, |m| m.1);
                i = if self.word(next) == "on" { self.mention(Sort::Element, next + 1, Seen::Plain).map_or(next, |m| m.1) } else { next };
                inner = within(Where::Waiver);
            }
            ("use", Where::Top | Where::View) if follows => i = self.mentions(Sort::Environment, i + 1, Seen::Plain),
            ("follow", Where::Top | Where::View) if follows => i = self.mentions(Sort::Trace, i + 1, Seen::Plain),
            ("class", Where::Element | Where::Column) | ("masks", Where::Column) if listed => i = self.mentions(Sort::Class, i + 1, Seen::Plain),
            ("means", Where::Element | Where::Column) if listed => i = self.mentions(Sort::Term, i + 1, Seen::Plain),
            ("ref", Where::Element) if listed => i = self.mentions(Sort::Source, i + 1, Seen::Plain),
            ("style", Where::Element) if listed => i = self.mentions(Sort::Style, i + 1, Seen::Plain),
            ("evidence", Where::Control) if listed => i = self.mentions(Sort::Rule, i + 1, Seen::Maybe),
            ("addresses", Where::Element) | ("from", Where::Column) if listed => i = self.mentions(Sort::Element, i + 1, Seen::Plain),
            ("choose" | "over", Where::Element) if listed => i = self.mentions(Sort::Pattern, i + 1, Seen::Maybe),
            ("grain", Where::Element) if listed => i = self.mentions(Sort::Column, i + 1, Seen::Maybe),
            _ if self.sign(i + 1, ":") => {
                let (name, at) = (self.name(i).unwrap_or_default(), self.place(i));
                let (kind, next) = self.kind_of_value(i + 2);
                i = next;
                if place == Where::Kind {
                    let of = around.map_or(String::new(), |d| self.out.declared[d].path.join("."));
                    self.out.props.push((of, name, kind));
                    inner = within(Where::Prop);
                } else {
                    let d = self.declare(Sort::Column, [scope.clone(), vec![name]].concat(), at, kind, String::new());
                    if self.sign(i, "->") {
                        i = self.mention(Sort::Entity, i + 1, Seen::Plain).map_or(i + 1, |m| m.1);
                    }
                    inner = Block::In { scope: scope.clone(), declared: Some(d), place: Where::Column };
                }
            }
            ("interact", _) => inner = within(Where::Page),
            _ if draws || place == Where::Trace => return self.drawn(i, scope, around, place),
            _ => {}
        }
        self.rest(i, inner, test)
    }

    /// The type of a column or property as it's written, up to its block.
    fn kind_of_value(&self, from: usize) -> (String, usize) {
        let to = (from..self.t.len()).find(|&k| self.over(k) || ["{", "}", "->"].iter().any(|s| self.sign(k, s))).unwrap_or(self.t.len());
        let mut out = String::new();
        for t in &self.t[from.min(to)..to] {
            if t.kind == Kind::Word && out.ends_with(|c: char| c.is_alphanumeric() || c == ')') {
                out.push(' ');
            }
            out += if t.is(",") { ", " } else { t.text };
        }
        (out, to.max(from.min(self.t.len())))
    }

    /// `name = kind`, a connection, or a setting of a kind's own.
    fn drawn(&mut self, mut i: usize, scope: Path, around: Option<usize>, place: Where) -> usize {
        let mut inner = Block::In { scope: scope.clone(), declared: None, place };
        let Some((path, at, next)) = self.path(i) else { return self.rest(i, inner, false) };
        if self.sign(next, "=") && path.len() == 1 {
            let kind = self.dotted(next + 1).map_or(String::new(), |k| k.0);
            let after = self.mention(Sort::Kind, next + 1, Seen::Plain).map_or(next + 1, |m| m.1);
            let full = [scope, path].concat();
            let d = self.declare(Sort::Element, full.clone(), at[0], kind, self.text(after));
            inner = Block::In { scope: full, declared: Some(d), place: Where::Element };
            i = after;
        } else if is_arrow(self.t.get(next)) {
            // A trace follows what's there, and makes nothing.
            let how = if place == Where::Trace { Seen::Plain } else { Seen::Makes };
            self.mention(Sort::Element, i, how.clone());
            i = next;
            while is_arrow(self.t.get(i)) {
                if !["->", "<-", "<->", "--"].iter().any(|s| self.sign(i, s)) {
                    // The relation, or a verb and how many, and the bracket.
                    while !self.over(i + 1) && !self.sign(i, "]->") {
                        i += 1;
                    }
                }
                i = self.mention(Sort::Element, i + 1, how.clone()).map_or(i + 1, |m| m.1);
                i += usize::from(self.t.get(i).is_some_and(|t| t.kind == Kind::Text));
            }
            inner = Block::In { scope, declared: None, place: Where::Line };
        } else if let (Some(d), true) = (around, path.len() == 1 && next == i + 1) {
            // `lake core` gives a module the element called `core`, which is
            // looked up from around it.
            let kind = self.out.declared[d].kind.clone();
            let own = self.open.pop();
            i = self.mentions(Sort::Element, next, Seen::Given(kind, path[0].clone()));
            self.open.extend(own);
        }
        self.rest(i, inner, false)
    }

    /// Values, up to a block or the end of the line.
    fn rest(&mut self, mut i: usize, inner: Block, test: bool) -> usize {
        while !self.over(i) && !self.sign(i, "}") {
            if test {
                self.test(i);
            }
            if self.sign(i, "[") || self.sign(i, "(") && !test {
                i = self.close(i);
            } else if self.sign(i, "{") {
                if matches!(inner, Block::Record) {
                    i = self.close(i);
                    continue;
                }
                self.open.push(inner);
                return i + 1;
            } else {
                i += 1;
            }
        }
        i
    }
}

/// Words after `style` that pick elements, and aren't the name of a style.
fn is_pick(s: &str) -> bool {
    matches!(s, "all" | "containers" | "tag" | "layer" | "domain" | "owner" | "status" | "tone") || mermarch_core::kinds::kind(s).is_some()
}

fn is_arrow(t: Option<&Token>) -> bool {
    t.is_some_and(|t| t.kind == Kind::Sign && matches!(t.text, "->" | "<-" | "<->" | "--" | "-[" | "<-["))
}

impl Outline {
    /// Works out what each name means, looking outwards from where it is, as
    /// the language does.
    fn settle(&mut self) {
        let said = std::mem::take(&mut self.said);
        let mut kinds: BTreeMap<Path, String> = self.declared.iter().filter(|d| d.sort == Sort::Element).map(|d| (d.path.clone(), d.kind.clone())).collect();
        let known: BTreeSet<(Sort, Path)> = self.declared.iter().filter(|d| d.sort != Sort::Element).map(|d| (d.sort, d.path.clone())).collect();
        let given: BTreeSet<(&str, &str)> = self.props.iter().filter(|p| p.2.starts_with("element")).map(|p| (p.0.as_str(), p.1.as_str())).collect();
        let has = |sort: Sort, path: &[String]| known.contains(&(sort, path.to_vec()));
        for x in said {
            let mut sort = x.sort;
            match (&x.how, sort) {
                (Seen::Given(k, n), _) if !given.contains(&(k.as_str(), n.as_str())) => continue,
                (Seen::Maybe, Sort::Rule) if !has(sort, &x.path) => sort = Sort::Element,
                (Seen::Maybe, Sort::Column) => {
                    let path = [&x.scope[..], &x.path].concat();
                    if has(sort, &path) {
                        self.used.push(Use { sort, path, at: x.at[0] });
                    }
                    continue;
                }
                (Seen::Maybe, _) if !has(sort, &x.path) => continue,
                (_, Sort::Kind) if !has(sort, &x.path) && has(Sort::Module, &x.path) => sort = Sort::Module,
                _ => {}
            }
            if sort != Sort::Element {
                self.used.push(Use { sort, path: x.path, at: x.at[0] });
                continue;
            }
            let first = &x.path[0];
            let found = (0..=x.scope.len()).rev().map(|n| [&x.scope[..n], std::slice::from_ref(first)].concat()).find(|p| kinds.contains_key(p));
            let mut path = match found {
                Some(p) => p,
                None if has(Sort::Value, std::slice::from_ref(first)) => {
                    self.used.push(Use { sort: Sort::Value, path: vec![first.clone()], at: x.at[0] });
                    continue;
                }
                // The language never makes a box for a name that's an entity's.
                None if x.path.len() == 1 && has(Sort::Entity, &x.path) => {
                    self.used.push(Use { sort: Sort::Entity, path: x.path, at: x.at[0] });
                    continue;
                }
                None if x.how == Seen::Makes && x.path.len() == 1 => {
                    let p = [x.scope, x.path.clone()].concat();
                    kinds.insert(p.clone(), String::new());
                    p
                }
                None => vec![first.clone()],
            };
            self.used.push(Use { sort, path: path.clone(), at: x.at[0] });
            for (name, at) in x.path.iter().zip(&x.at).skip(1) {
                let module = kinds.get(&path).filter(|k| has(Sort::Module, std::slice::from_ref(k))).map(|k| format!("{MODULE}{k}"));
                path.push(name.clone());
                let column = !kinds.contains_key(&path) && has(Sort::Column, &path);
                if let Some(m) = module.filter(|_| !column && !kinds.contains_key(&path)) {
                    path = vec![m, name.clone()];
                }
                self.used.push(Use { sort: if column { Sort::Column } else { sort }, path: path.clone(), at: *at });
            }
        }
    }

    /// The name at a place, as its sort and the whole way to it.
    pub fn at(&self, file: usize, line: u32, col: u32) -> Option<(Sort, Path, Place)> {
        let u = self.used.iter().find(|Use { at: p, .. }| p.file == file && p.line == line && p.col <= col && col <= p.col + p.len)?;
        Some((u.sort, u.path.clone(), u.at))
    }

    pub fn find(&self, sort: Sort, path: &[String]) -> impl Iterator<Item = &Declared> {
        self.declared.iter().filter(move |d| d.sort == sort && d.path == path)
    }

    /// Every word that names one thing.
    pub fn words(&self, sort: Sort, path: &[String]) -> BTreeSet<Place> {
        self.used.iter().filter(|u| u.sort == sort && u.path == path).map(|u| u.at).collect()
    }

    /// What an element holds, by name. One made by a module holds what that
    /// makes.
    pub fn inside(&self, path: &[String]) -> BTreeMap<String, &Declared> {
        let within = |path: &[String]| -> BTreeMap<String, &Declared> {
            let child = |d: &&Declared| d.sort == Sort::Element && d.path.len() == path.len() + 1 && d.path.starts_with(path) && !d.path[0].starts_with(MODULE) | !path.is_empty();
            self.declared.iter().rev().filter(child).map(|d| (d.path[path.len()].clone(), d)).collect()
        };
        let mut out = within(path);
        if let Some(d) = self.find(Sort::Element, path).find(|d| self.find(Sort::Module, std::slice::from_ref(&d.kind)).next().is_some()) {
            out.extend(within(&[format!("{MODULE}{}", d.kind)]));
        }
        out
    }

    pub fn columns(&self, path: &[String]) -> impl Iterator<Item = &Declared> {
        self.declared.iter().filter(move |d| d.sort == Sort::Column && d.path.len() == path.len() + 1 && d.path.starts_with(path))
    }
}

/// The path that holds what a module makes.
pub fn made_by(module: &str) -> Path {
    vec![format!("{MODULE}{module}")]
}

/// A path for people to read.
pub fn shown(path: &[String]) -> String {
    path.join(".").replace(MODULE, "")
}
