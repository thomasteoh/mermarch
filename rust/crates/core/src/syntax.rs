//! Source text to statements. A bad line is reported and skipped, so one
//! mistake doesn't hide the next.

use crate::diag::{Diagnostic, Result, Span, fail};
use crate::kinds::relation_word;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Quoted text, with its escapes read and its `{name}` holes found.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Hole(String),
}

#[derive(Clone, Debug)]
pub enum Value {
    Str(Vec<Part>),
    Path(Vec<String>),
    /// A name with a loop key in it, such as `lake.bronze[f]`.
    Named(Ref),
    List(Vec<Expr>),
    Record(BTreeMap<String, Expr>),
    /// A function such as `count(feeds)`.
    Call(String, Vec<Expr>),
    /// `every dataset`, which only patterns and rules can ask for.
    Every(String),
    All(Vec<Expr>),
    Any(Vec<Expr>),
    Not(Box<Expr>),
    Test(Box<(Expr, Op, Expr)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Has,
    Is,
    /// A relation between two elements, such as `governed_by`.
    Relation(String),
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub at: Span,
    pub value: Value,
}

#[derive(Clone, Debug)]
pub struct Seg {
    /// Always text. A quoted name may have holes.
    pub name: Expr,
    pub index: Vec<Expr>,
}

#[derive(Clone, Debug)]
pub struct Ref {
    pub at: Span,
    pub segs: Vec<Seg>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Right,
    Left,
    Both,
    Plain,
}

#[derive(Clone, Debug)]
pub struct Hop {
    pub arrow: Arrow,
    pub relation: String,
    /// Words in the arrow that can't be a relation, because they're in quotes.
    /// They're for entities.
    pub verb: Option<Expr>,
    /// How many of each, such as "one to many", which is for entities too.
    pub ratio: Option<Expr>,
    pub to: Ref,
    pub label: Option<Expr>,
}

#[derive(Debug)]
pub struct Link {
    pub from: Ref,
    /// What a trace says about where it starts.
    pub start: Option<Expr>,
    pub hops: Vec<Hop>,
    pub props: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub at: Span,
    pub node: Node,
}

/// `name: type key -> entity { ... }`. A dataset's column, a kind's property
/// and what a module is given are all written this way.
#[derive(Clone, Debug)]
pub struct Column {
    pub name: Expr,
    /// As written, such as `decimal(18, 2)`.
    pub kind: String,
    /// The word before the brackets, and what's in them.
    pub word: String,
    pub inside: Vec<String>,
    pub key: bool,
    pub entity: Option<Expr>,
    pub body: Vec<Stmt>,
}

/// Something named that isn't drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Head {
    Module,
    Environment,
    View,
    Trace,
    Rule,
    Pattern,
}

impl Head {
    pub fn word(self) -> &'static str {
        ["module", "environment", "view", "trace", "rule", "pattern"][self as usize]
    }
    fn read(s: &str) -> Option<Self> {
        use Head::*;
        [Module, Environment, View, Trace, Rule, Pattern].into_iter().find(|h| h.word() == s)
    }
}

/// The setting that holds what an entity is a kind of. Nobody can write it,
/// because a name can't be a sign.
pub const PARENT: &str = ":";

/// Bodies that run later, or more than once, are shared.
pub type Body = Arc<Vec<Stmt>>;

#[derive(Clone, Debug)]
pub enum Node {
    Decl {
        name: Seg,
        kind: String,
        label: Option<Expr>,
        detail: Option<Expr>,
        body: Body,
    },
    /// Shared, because a loop connects the same thing many times.
    Edge(Arc<Link>),
    /// A word and its values, with an optional block.
    Set {
        name: String,
        args: Vec<Expr>,
        body: Option<Vec<Stmt>>,
    },
    Let {
        name: String,
        value: Expr,
    },
    For {
        var: String,
        list: Expr,
        cond: Option<Expr>,
        body: Vec<Stmt>,
    },
    /// The first test that holds picks its block.
    If {
        arms: Vec<(Expr, Vec<Stmt>)>,
        other: Vec<Stmt>,
    },
    Rule {
        row: bool,
        refs: Arc<Vec<Ref>>,
    },
    /// `only` or `focus`, with the elements it names.
    Pick {
        focus: bool,
        refs: Vec<Ref>,
    },
    Field(Column),
    Include {
        path: String,
    },
    /// `word name "Label" { ... }`
    Block {
        head: Head,
        name: String,
        label: Option<Expr>,
        body: Body,
    },
    Kind {
        name: String,
        parent: Option<String>,
        body: Vec<Stmt>,
    },
    Given(Column),
    /// `type money: decimal(18, 2) { unit AUD }`
    Type(Column),
    Extend {
        target: Ref,
        body: Body,
    },
    Without {
        refs: Vec<Ref>,
    },
    Moved {
        from: Ref,
        to: Ref,
    },
    Waive {
        rule: String,
        on: Ref,
        body: Vec<Stmt>,
    },
    /// `trace x up` or `down`.
    Along {
        of: Ref,
        up: bool,
    },
    Why {
        of: Ref,
    },
    /// `for x in every dataset where ...` in a rule or pattern, without a block.
    Each {
        var: String,
        list: Expr,
        cond: Option<Expr>,
    },
    Needs(Expr),
    Make(Body),
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Id(String),
    Str(Vec<Part>),
    P(&'static str),
    Nl,
    Eof,
}

impl Tok {
    fn show(&self) -> String {
        match self {
            Tok::Nl => "end of line".into(),
            Tok::Eof => "end of file".into(),
            Tok::Id(s) => format!("`{s}`"),
            Tok::Str(s) => format!("`{}`", written(s)),
            Tok::P(p) => format!("`{p}`"),
        }
    }
}

fn written(parts: &[Part]) -> String {
    let say = |p: &Part| match p {
        Part::Text(s) => s.clone(),
        Part::Hole(s) => format!("{{{s}}}"),
    };
    parts.iter().map(say).collect()
}

/// Whether a drawing can hold this character. The others make an SVG that
/// won't open.
fn drawable(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || !(c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}'))
}

/// Takes out what can't be drawn, and reports it once a line.
fn clean(file: &Arc<str>, src: &str, bad: &mut Vec<Diagnostic>) -> Vec<char> {
    let mut rs: Vec<char> = src.strip_prefix('\u{FEFF}').unwrap_or(src).chars().collect();
    let (mut line, mut start, mut said) = (1u32, 0, 0);
    for (i, c) in rs.iter_mut().enumerate() {
        if !drawable(*c) {
            if said != line {
                let at = Span { file: file.clone(), line, col: (i - start) as u32 + 1, len: 1 };
                bad.push(Diagnostic::error("E111", &at, format!("this line has a control character, U+{:04X}, which can't be drawn. Take it out", *c as u32)));
                said = line;
            }
            *c = ' ';
        } else if *c == '\n' {
            (line, start) = (line + 1, i + 1);
        }
    }
    rs
}

/// Finds the closing `$` by pandoc's rule, so "$5 to $10" stays money.
pub(crate) fn math_end(rs: &[char], i: usize) -> Option<usize> {
    if rs.get(i + 1).is_none_or(|c| c.is_whitespace() || *c == '$') {
        return None;
    }
    let mut j = i + 1;
    while j < rs.len() {
        match rs[j] {
            '\\' => j += 1,
            '$' => return (!rs[j - 1].is_whitespace() && !rs.get(j + 1).is_some_and(|c| c.is_numeric())).then_some(j),
            _ => {}
        }
        j += 1;
    }
    None
}

/// Reads escapes and holes in quoted text. `whole` marks a backslash that was
/// itself escaped. Formulas are left alone, because their braces and
/// backslashes are LaTeX. A backslash before anything else stays, for `rich`.
fn cook(rs: &[char], whole: &[bool]) -> (Vec<Part>, Option<String>) {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut wrong = None;
    let mut i = 0;
    while i < rs.len() {
        let next = rs.get(i + 1).copied();
        match rs[i] {
            '\\' if !whole[i] => {
                i += 1;
                match next {
                    Some('n') => text.push('\n'),
                    Some(c @ ('{' | '}')) => text.push(c),
                    Some('u') if rs.get(i + 1) == Some(&'{') => {
                        let end = rs[i..].iter().take(12).position(|c| *c == '}').map_or(rs.len().min(i + 12), |n| i + n);
                        let hex: String = rs[i + 2..end].iter().collect();
                        match u32::from_str_radix(&hex, 16).ok().filter(|_| end < rs.len() && rs[end] == '}').and_then(char::from_u32) {
                            Some(c) if drawable(c) && c != '\n' && c != '\r' => text.push(c),
                            _ => {
                                wrong.get_or_insert(format!("`\\u{{{hex}}}` isn't a character that can be drawn. Write its code, such as `\\u{{2192}}` for an arrow"));
                            }
                        }
                        i = end;
                    }
                    Some(c) => text.extend(['\\', c]),
                    None => text.push('\\'),
                }
            }
            '\\' if next == Some('$') => {
                text.push_str("\\$");
                i += 1;
            }
            '$' => {
                let end = math_end(rs, i).unwrap_or(i);
                text.extend(&rs[i..=end]);
                i = end;
            }
            '{' => {
                let word = rs[i + 1..].iter().take_while(|c| **c == '_' || **c == '.' || c.is_ascii_alphanumeric()).count();
                let end = i + 1 + word;
                if rs.get(end) == Some(&'}') && next.is_some_and(|c| c == '_' || c.is_ascii_alphabetic()) {
                    if !text.is_empty() {
                        out.push(Part::Text(std::mem::take(&mut text)));
                    }
                    out.push(Part::Hole(rs[i + 1..end].iter().collect()));
                    i = end;
                } else {
                    text.push('{');
                }
            }
            c => text.push(c),
        }
        i += 1;
    }
    if !text.is_empty() || out.is_empty() {
        out.push(Part::Text(text));
    }
    (out, wrong)
}

// Longest first.
const SIGNS: &[&str] = &["<->", "]->", "<-[", "<-", "->", "--", "-[", "==", "!=", "<=", ">=", "=", "<", ">", "{", "}", "[", "]", "(", ")", ",", ".", ":"];

fn lex(file: &Arc<str>, src: &str, bad: &mut Vec<Diagnostic>) -> Vec<(Tok, Span)> {
    let rs = clean(file, src, bad);
    let mut out = Vec::new();
    let (mut i, mut line, mut start) = (0, 1u32, 0);
    let id = |c: char| c == '_' || c.is_alphanumeric();
    let mut open = Vec::new();
    while i < rs.len() {
        let c = rs[i];
        let from = i;
        let at = |len: usize| Span { file: file.clone(), line, col: (from - start) as u32 + 1, len: len as u32 };
        if c == '\n' {
            out.push((Tok::Nl, at(1)));
            i += 1;
            line += 1;
            start = i;
        } else if c == ';' {
            out.push((Tok::Nl, at(1)));
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '#' || (c == '/' && rs.get(i + 1) == Some(&'/')) {
            while i < rs.len() && rs[i] != '\n' {
                i += 1;
            }
        } else if c == '"' {
            let (mut s, mut whole) = (Vec::new(), Vec::new());
            let mut put = |c: char, w: bool| {
                s.push(c);
                whole.push(w);
            };
            i += 1;
            loop {
                match rs.get(i) {
                    None | Some('\n') => {
                        bad.push(Diagnostic::error("E101", &at(i - from), "this string is missing its closing quote"));
                        break;
                    }
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some('\\') if matches!(rs.get(i + 1), Some('"' | '\\')) => {
                        put(rs[i + 1], rs[i + 1] == '\\');
                        i += 2;
                    }
                    Some(&c) => {
                        put(c, false);
                        i += 1;
                    }
                }
            }
            let (parts, wrong) = cook(&s, &whole);
            bad.extend(wrong.map(|w| Diagnostic::error("E112", &at(i - from), w)));
            out.push((Tok::Str(parts), at(i - from)));
        } else if let Some(p) = SIGNS.iter().find(|p| p.chars().enumerate().all(|(k, c)| rs.get(i + k) == Some(&c))) {
            // `]->` ends a relation, but in `web[e]->db` it's a bracket and an arrow.
            let p = if *p == "]->" && open.last() == Some(&"[") { "]" } else { *p };
            match p {
                "[" | "-[" | "<-[" => open.push(p),
                "]" | "]->" => drop(open.pop()),
                _ => {}
            }
            out.push((Tok::P(p), at(p.len())));
            i += p.len();
        } else if id(c) {
            while i < rs.len() && (id(rs[i]) || (rs[i] == '-' && rs.get(i + 1).is_some_and(|&c| id(c)))) {
                i += 1;
            }
            out.push((Tok::Id(rs[from..i].iter().collect()), at(i - from)));
        } else {
            bad.push(Diagnostic::error("E102", &at(1), format!("unexpected character `{c}`")));
            i += 1;
        }
    }
    let end = Span { file: file.clone(), line, col: (i - start) as u32 + 1, len: 0 };
    out.push((Tok::Nl, end.clone()));
    out.push((Tok::Eof, end));
    out
}

/// Deeper nesting than anyone writes. Without a limit, a hostile file could
/// overflow the stack, which ends the whole program.
const DEEPEST: u32 = 64;

/// Words the parser reads for itself, so no property can have their name.
pub(crate) const RESERVED: &[&str] = &[
    "let",
    "for",
    "if",
    "else",
    "include",
    "row",
    "column",
    "only",
    "focus",
    "kind",
    "module",
    "environment",
    "view",
    "trace",
    "rule",
    "pattern",
    "given",
    "extend",
    "without",
    "moved",
    "waive",
    "why",
    "needs",
    "make",
];

struct Parser {
    toks: Vec<(Tok, Span)>,
    i: usize,
    depth: u32,
    look: bool,  // inside a block where every line is a setting
    path: bool,  // inside a trace, where the first name can say something too
    query: bool, // inside a rule or pattern, where `for` needs no block
    /// Where each `[` closes, by position.
    pairs: Vec<u32>,
    bad: Vec<Diagnostic>,
}

fn start(file: &str, src: &str, look: bool) -> Parser {
    let mut bad = Vec::new();
    let toks = lex(&file.into(), src, &mut bad);
    let mut pairs = vec![u32::MAX; toks.len()];
    let mut open = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        match t.0 {
            Tok::P("[" | "-[" | "<-[") => open.push(i),
            Tok::P("]" | "]->") => {
                if let Some(o) = open.pop() {
                    pairs[o] = i as u32;
                }
            }
            _ => {}
        }
    }
    Parser { toks, i: 0, depth: 0, look, path: false, query: false, pairs, bad }
}

fn all(mut p: Parser) -> (Vec<Stmt>, Vec<Diagnostic>) {
    let out = p.block(None);
    p.bad.sort_by(|a, b| a.at.cmp(&b.at));
    (out, p.bad)
}

pub fn parse(file: &str, src: &str) -> (Vec<Stmt>, Vec<Diagnostic>) {
    all(start(file, src, false))
}

/// A theme file holds settings and no elements.
pub fn parse_theme(file: &str, src: &str) -> (Vec<Stmt>, Vec<Diagnostic>) {
    all(start(file, src, true))
}

/// One value on its own. JSON objects and lists of text read as values too.
pub fn parse_value(file: &str, src: &str) -> Result<Expr> {
    let mut p = start(file, src, true);
    p.skip_nl();
    let v = p.expr()?;
    p.skip_nl();
    match p.bad.pop() {
        Some(e) => Err(Box::new(e)),
        None if *p.peek() != Tok::Eof => p.found("the end of the file"),
        None => Ok(v),
    }
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].0
    }
    fn after(&self) -> &Tok {
        self.ahead(1)
    }
    fn ahead(&self, n: usize) -> &Tok {
        &self.toks[(self.i + n).min(self.toks.len() - 1)].0
    }
    fn at(&self) -> Span {
        self.toks[self.i].1.clone()
    }
    fn next(&mut self) -> Tok {
        let t = self.toks[self.i].0.clone();
        if self.i < self.toks.len() - 1 {
            self.i += 1;
        }
        t
    }
    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Tok::Id(s) if s == w)
    }
    fn word(&mut self, w: &str) -> Result<()> {
        if self.is_word(w) {
            self.next();
            return Ok(());
        }
        self.found(&format!("`{w}`"))
    }
    fn is(&self, p: &str) -> bool {
        matches!(self.peek(), Tok::P(q) if *q == p)
    }
    fn eat(&mut self, p: &str) -> bool {
        let yes = self.is(p);
        if yes {
            self.next();
        }
        yes
    }
    fn skip_nl(&mut self) {
        while *self.peek() == Tok::Nl {
            self.next();
        }
    }
    fn found<T>(&self, why: &str) -> Result<T> {
        fail("E103", &self.at(), format!("expected {why}, found {}", self.peek().show()))
    }
    fn sign(&mut self, p: &str) -> Result<()> {
        if self.eat(p) { Ok(()) } else { self.found(&format!("`{p}`")) }
    }
    fn id(&mut self, why: &str) -> Result<String> {
        match self.peek() {
            Tok::Id(_) => match self.next() {
                Tok::Id(s) => Ok(s),
                _ => unreachable!(),
            },
            _ => self.found(why),
        }
    }

    /// A name, plain or in quotes.
    fn name(&mut self, why: &str) -> Result<Expr> {
        let at = self.at();
        Ok(Expr { at, value: Value::Str(self.quotable(why)?) })
    }
    fn quotable(&mut self, why: &str) -> Result<Vec<Part>> {
        let parts = match self.peek() {
            Tok::Id(s) => vec![Part::Text(s.clone())],
            Tok::Str(s) => s.clone(),
            _ => return self.found(why),
        };
        self.next();
        Ok(parts)
    }
    fn named(&self) -> bool {
        matches!(self.peek(), Tok::Id(_) | Tok::Str(_))
    }
    fn comma(&mut self) -> bool {
        let yes = self.eat(",");
        if yes {
            self.skip_nl();
        }
        yes
    }

    /// Reads to the closing brace, or to the end of the file.
    fn block(&mut self, open: Option<Span>) -> Vec<Stmt> {
        let mut out = Vec::new();
        loop {
            self.skip_nl();
            if open.is_some() && self.eat("}") {
                return out;
            }
            if *self.peek() == Tok::Eof {
                if let Some(at) = &open {
                    self.bad.push(Diagnostic::error("E104", at, "this `{` is never closed"));
                }
                return out;
            }
            let was = self.i;
            match self.stmt() {
                Ok(s) => {
                    out.push(s);
                    if *self.peek() != Tok::Nl && !(open.is_some() && self.is("}")) {
                        let e = self.found::<()>("a new line").unwrap_err();
                        self.bad.push(*e);
                        self.recover(self.i);
                    }
                }
                Err(e) => {
                    self.bad.push(*e);
                    self.recover(was);
                }
            }
        }
    }

    /// Skips the rest of a bad line, with any block it opens.
    fn recover(&mut self, from: usize) {
        let mut depth = 0i32;
        self.i = from;
        loop {
            match self.peek() {
                Tok::Eof => return,
                Tok::Nl if depth <= 0 => return,
                Tok::P("{") => depth += 1,
                Tok::P("}") if depth <= 0 && self.i > from => return,
                Tok::P("}") => depth -= 1,
                _ => {}
            }
            self.next();
        }
    }

    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= DEEPEST {
            return fail("E110", &self.at(), format!("this is nested more than {DEEPEST} deep"));
        }
        self.depth += 1;
        let out = f(self);
        self.depth -= 1;
        out
    }
    fn body(&mut self) -> Result<Vec<Stmt>> {
        self.deeper(|p| {
            let at = p.at();
            p.sign("{")?;
            Ok(p.block(Some(at)))
        })
    }
    fn look_body(&mut self) -> Result<Vec<Stmt>> {
        let was = std::mem::replace(&mut self.look, true);
        let b = self.body();
        self.look = was;
        b
    }
    fn query_body(&mut self, query: bool) -> Result<Body> {
        let was = std::mem::replace(&mut self.query, query);
        let b = self.body();
        self.query = was;
        Ok(b?.into())
    }
    /// A block, or nothing.
    fn maybe(&mut self) -> Result<Body> {
        if self.is("{") { Ok(self.body()?.into()) } else { Ok(Body::default()) }
    }
    fn dotted(&mut self, why: &str) -> Result<String> {
        let mut out = self.id(why)?;
        while self.eat(".") {
            out = format!("{out}.{}", self.id("the rest of the name")?);
            if out.len() > 1000 {
                return self.found("a shorter name");
            }
        }
        Ok(out)
    }
    fn refs(&mut self) -> Result<Vec<Ref>> {
        let mut refs = Vec::new();
        while self.named() {
            refs.push(self.reference()?);
            self.comma();
        }
        Ok(refs)
    }

    fn stmt(&mut self) -> Result<Stmt> {
        let at = self.at();
        // A quoted name is never one of the language's own words.
        let word = match self.peek() {
            Tok::Id(s) => s.clone(),
            Tok::Str(_) => String::new(),
            _ => return self.found("a name"),
        };
        if self.path
            && let Some(n) = self.start()?
        {
            return Ok(Stmt { at, node: n });
        }
        let after = self.after().clone();
        let takes = matches!(after, Tok::Id(_) | Tok::Str(_));
        let done = |node| Ok(Stmt { at: at.clone(), node });
        if takes || matches!(after, Tok::P("[" | "(")) {
            match word.as_str() {
                "let" => {
                    self.next();
                    let name = self.id("a name")?;
                    self.sign("=")?;
                    return done(Node::Let { name, value: self.cond()? });
                }
                "for" => return done(self.each()?),
                "if" => return done(self.branch()?),
                "include" => {
                    self.next();
                    let Tok::Str(path) = self.peek().clone() else { return self.found("a file name in quotes") };
                    self.next();
                    return done(Node::Include { path: written(&path) });
                }
                "row" | "column" if !self.look && takes => {
                    self.next();
                    let mut refs = vec![self.reference()?];
                    while self.comma() {
                        refs.push(self.reference()?);
                    }
                    if refs.len() < 2 {
                        return fail("E106", &at, format!("`{word}` needs two or more names with commas between them"));
                    }
                    return done(Node::Rule { row: word == "row", refs: refs.into() });
                }
                "only" | "focus" if !self.look && takes => {
                    self.next();
                    return done(Node::Pick { focus: word == "focus", refs: self.refs()? });
                }
                "needs" if !self.look => {
                    self.next();
                    return done(Node::Needs(self.cond()?));
                }
                _ if !self.look && takes => {
                    if let Some(n) = self.definition(&word)? {
                        return done(n);
                    }
                }
                _ => {}
            }
        }
        if word == "make" && after == Tok::P("{") && !self.look {
            self.next();
            return done(Node::Make(self.query_body(false)?));
        }
        // `feeds ["a", "b"]` sets a list, and `feeds["a"] -> b` names an element.
        let list = after == Tok::P("[") && {
            let end = self.pairs[self.i + 1] as usize;
            matches!(self.toks.get(end.saturating_add(1)), Some((Tok::Nl | Tok::Eof | Tok::Id(_) | Tok::Str(_) | Tok::P("}" | "," | "{" | "["), _)))
        };
        // `entity wholesale : customer "Wholesale buyer" { ... }`
        if word == "entity" && takes && !self.look && *self.ahead(2) == Tok::P(":") {
            self.next();
            let name = self.name("a name")?;
            self.next();
            let at = self.at();
            let parent = Stmt { at, node: Node::Set { name: PARENT.into(), args: vec![self.name("the entity it's a kind of")?], body: None } };
            let mut args = vec![name];
            while matches!(self.peek(), Tok::Str(_)) {
                args.push(self.expr()?);
            }
            let mut body = if self.is("{") { self.look_body()? } else { Vec::new() };
            body.push(parent);
            return done(Node::Set { name: word, args, body: Some(body) });
        }
        if self.look || takes || list || (after == Tok::P("{") && (word == "theme" || word == "interact")) {
            let s = self.setting()?;
            if !self.look && matches!(self.peek(), Tok::P("->" | "-[" | "<-" | "<->" | "<-[" | "--" | "=")) {
                return fail("E108", &at, format!("`{word}` needs `= kind` to declare it, or an arrow to connect it"));
            }
            return done(s);
        }
        if after == Tok::P(":") {
            return done(Node::Field(self.field()?));
        }
        let r = self.reference()?;
        if self.eat("=") {
            let Ok([name]) = <[Seg; 1]>::try_from(r.segs) else {
                return fail("E107", &at, "declare one name at a time, without dots");
            };
            return done(self.decl(name)?);
        }
        if matches!(self.peek(), Tok::P("->" | "-[" | "<-" | "<->" | "<-[" | "--")) {
            return done(self.edge(r)?);
        }
        let word = if word.is_empty() { "this name" } else { &format!("`{word}`") };
        fail("E108", &at, format!("{word} needs `= kind` to declare it, or an arrow to connect it"))
    }

    /// Lines that start with a word of the language and hold names, not values.
    fn definition(&mut self, word: &str) -> Result<Option<Node>> {
        let at = self.at();
        if let Some(head) = Head::read(word) {
            // `view layers` and `trace x up` are about this drawing instead.
            let block = if matches!(self.ahead(2), Tok::Str(_)) { 3 } else { 2 };
            let block = *self.ahead(block) == Tok::P("{") && matches!(self.after(), Tok::Id(_));
            if head == Head::View && !block {
                return Ok(None);
            }
            self.next();
            if head == Head::Trace && !block {
                let of = self.reference()?;
                let up = match self.peek() {
                    Tok::Id(s) if s == "up" => true,
                    Tok::Id(s) if s == "down" => false,
                    _ => return self.found("`up` or `down`, as in `trace sales up`"),
                };
                self.next();
                return Ok(Some(Node::Along { of, up }));
            }
            let name = if head == Head::Module { self.dotted("a name")? } else { self.id("a name")? };
            let label = if matches!(self.peek(), Tok::Str(_)) { Some(self.expr()?) } else { None };
            if !self.is("{") {
                return fail("E103", &at, format!("write `{word} name \"Label\" {{ ... }}`"));
            }
            let was = std::mem::replace(&mut self.path, head == Head::Trace);
            let body = self.query_body(matches!(head, Head::Rule | Head::Pattern));
            self.path = was;
            let body = body?;
            return Ok(Some(Node::Block { head, name, label, body }));
        }
        // A property can be called `type`, so only `type money: ...` defines one.
        if word == "type" && *self.ahead(2) != Tok::P(":") {
            return Ok(None);
        }
        let known = ["kind", "type", "given", "extend", "without", "moved", "waive", "why"];
        if !known.contains(&word) {
            return Ok(None);
        }
        self.next();
        Ok(Some(match word {
            "kind" => {
                let name = self.dotted("a name for this kind")?;
                let parent = if self.eat(":") { Some(self.dotted("the kind it's built on")?) } else { None };
                let body = if self.is("{") { self.body()? } else { Vec::new() };
                Node::Kind { name, parent, body }
            }
            "given" => Node::Given(self.field()?),
            "type" => Node::Type(self.field()?),
            "extend" => Node::Extend { target: self.reference()?, body: self.query_body(false)? },
            "without" => Node::Without { refs: self.refs()? },
            "moved" => {
                let from = self.reference()?;
                self.word("to")?;
                Node::Moved { from, to: self.reference()? }
            }
            "waive" => {
                let rule = self.id("the name of a rule")?;
                self.word("on")?;
                let on = self.reference()?;
                Node::Waive { rule, on, body: if self.is("{") { self.look_body()? } else { Vec::new() } }
            }
            _ => Node::Why { of: self.reference()? },
        }))
    }

    /// `for x in list where test { ... }`
    fn each(&mut self) -> Result<Node> {
        let at = self.at();
        self.next();
        let var = self.id("a loop name")?;
        if self.next() != Tok::Id("in".into()) {
            return fail("E105", &at, "expected `in` after the loop name");
        }
        let list = match (self.peek(), self.after()) {
            (Tok::Id(w), Tok::Id(_)) if w == "every" => {
                let at = self.at();
                self.next();
                Expr { at, value: Value::Every(self.dotted("a kind")?) }
            }
            _ => self.expr()?,
        };
        let cond = if self.is_word("where") {
            self.next();
            Some(self.cond()?)
        } else {
            None
        };
        if self.query && !self.is("{") {
            return Ok(Node::Each { var, list, cond });
        }
        Ok(Node::For { var, list, cond, body: self.body()? })
    }

    /// `if test { ... } else if test { ... } else { ... }`
    fn branch(&mut self) -> Result<Node> {
        let (mut arms, mut other) = (Vec::new(), Vec::new());
        self.next();
        loop {
            let test = self.cond()?;
            arms.push((test, self.body()?));
            // `else` may start the next line.
            let lines = (0..).take_while(|n| *self.ahead(*n) == Tok::Nl && self.i + n < self.toks.len() - 1).count();
            let more = matches!(self.ahead(lines), Tok::Id(s) if s == "else");
            let elif = matches!(self.ahead(lines + 1), Tok::Id(s) if s == "if");
            if !more || !(elif || *self.ahead(lines + 1) == Tok::P("{")) {
                break;
            }
            self.skip_nl();
            self.next();
            if !elif {
                other = self.body()?;
                break;
            }
            self.next();
        }
        Ok(Node::If { arms, other })
    }

    /// Something that's yes or no, or a plain value.
    pub(crate) fn cond(&mut self) -> Result<Expr> {
        self.deeper(|p| p.joined("or", |p| p.joined("and", Self::not)))
    }
    /// Kept as one list, so a long chain can't nest.
    fn joined(&mut self, word: &str, part: impl Fn(&mut Self) -> Result<Expr>) -> Result<Expr> {
        let at = self.at();
        let first = part(self)?;
        if !self.is_word(word) {
            return Ok(first);
        }
        let mut all = vec![first];
        while self.is_word(word) {
            self.next();
            self.skip_nl();
            all.push(part(self)?);
        }
        Ok(Expr { at, value: if word == "or" { Value::Any(all) } else { Value::All(all) } })
    }
    fn not(&mut self) -> Result<Expr> {
        let at = self.at();
        let mut not = false;
        while self.is_word("not") && matches!(self.after(), Tok::Id(_) | Tok::Str(_) | Tok::P("(" | "[")) {
            self.next();
            not = !not;
        }
        let e = self.test()?;
        Ok(if not { Expr { at, value: Value::Not(Box::new(e)) } } else { e })
    }
    fn test(&mut self) -> Result<Expr> {
        let at = self.at();
        if self.eat("(") {
            let e = self.cond()?;
            self.sign(")")?;
            return Ok(e);
        }
        let left = self.expr()?;
        let op = match self.peek() {
            Tok::P("==") => Op::Eq,
            Tok::P("!=") => Op::Ne,
            Tok::P("<") => Op::Lt,
            Tok::P("<=") => Op::Le,
            Tok::P(">") => Op::Gt,
            Tok::P(">=") => Op::Ge,
            Tok::Id(w) if w == "has" => Op::Has,
            Tok::Id(w) if w == "is" => Op::Is,
            Tok::Id(w) if relation_word(w).is_some() => Op::Relation(w.clone()),
            _ => return Ok(left),
        };
        self.next();
        let right = self.expr()?;
        Ok(Expr { at, value: Value::Test(Box::new((left, op, right))) })
    }

    fn setting(&mut self) -> Result<Node> {
        let at = self.at();
        let name = self.id("a setting")?;
        let mut args = Vec::new();
        while self.named() || self.is("[") {
            args.push(self.expr()?);
            self.comma();
        }
        let body = if self.is("{") { Some(self.look_body()?) } else { None };
        if args.is_empty() && body.is_none() {
            return fail("E109", &at, format!("`{name}` needs a value. Colours go in quotes, because # starts a comment"));
        }
        Ok(Node::Set { name, args, body })
    }

    fn field(&mut self) -> Result<Column> {
        let name = self.name("a column name")?;
        self.sign(":")?;
        let word = self.id("a type such as `string` or `decimal(18, 2)`")?;
        let (mut kind, mut inside) = (word.clone(), Vec::new());
        if self.eat("(") {
            loop {
                inside.push(written(&self.quotable("a number or a word")?));
                if !self.comma() {
                    break;
                }
            }
            self.sign(")")?;
            kind = format!("{kind}({})", inside.join(", "));
        }
        let key = self.is_word("key");
        if key {
            self.next();
        }
        let entity = if self.eat("->") { Some(self.name("the name of an entity")?) } else { None };
        let body = if self.is("{") { self.look_body()? } else { Vec::new() };
        Ok(Column { name, kind, word, inside, key, entity, body })
    }

    fn decl(&mut self, name: Seg) -> Result<Node> {
        let kind = self.dotted("a kind such as `database`")?;
        let mut text = [None, None];
        for t in &mut text {
            if matches!(self.peek(), Tok::Str(_)) {
                *t = Some(self.expr()?);
            }
        }
        let [label, detail] = text;
        let body = self.maybe()?;
        Ok(Node::Decl { name, kind, label, detail, body })
    }

    /// `shop "Opens at 6am" -> raw`, or nothing when the line isn't like that.
    fn start(&mut self) -> Result<Option<Node>> {
        let from = self.i;
        let r = self.reference()?;
        if !matches!(self.peek(), Tok::Str(_)) || !matches!(self.after(), Tok::P("->")) {
            self.i = from;
            return Ok(None);
        }
        let words = self.expr()?;
        let Node::Edge(l) = self.edge(r)? else { return Ok(None) };
        Ok(Arc::into_inner(l).map(|l| Node::Edge(Arc::new(Link { start: Some(words), ..l }))))
    }

    fn edge(&mut self, from: Ref) -> Result<Node> {
        let mut hops = Vec::new();
        loop {
            let (arrow, named) = match self.peek() {
                Tok::P("->") => (Arrow::Right, false),
                Tok::P("<-") => (Arrow::Left, false),
                Tok::P("<->") => (Arrow::Both, false),
                Tok::P("--") => (Arrow::Plain, false),
                Tok::P("-[") => (Arrow::Right, true),
                Tok::P("<-[") => (Arrow::Both, true),
                _ => break,
            };
            self.next();
            let (mut relation, mut verb, mut ratio) = (String::new(), None, None);
            if named {
                if matches!(self.peek(), Tok::Str(_)) {
                    verb = Some(self.expr()?);
                } else {
                    relation = self.id("a relation such as `writes`")?;
                }
                if matches!(self.peek(), Tok::Str(_)) {
                    ratio = Some(self.expr()?);
                }
                self.sign("]->")?;
            }
            let to = self.reference()?;
            let label = if matches!(self.peek(), Tok::Str(_)) { Some(self.expr()?) } else { None };
            hops.push(Hop { arrow, relation, verb, ratio, to, label });
        }
        let props = if self.is("{") { self.look_body()? } else { Vec::new() };
        Ok(Node::Edge(Arc::new(Link { from, start: None, hops, props })))
    }

    fn reference(&mut self) -> Result<Ref> {
        let at = self.at();
        let mut segs = Vec::new();
        loop {
            let name = self.name("a name")?;
            let mut index = Vec::new();
            if self.eat("[") {
                index.push(self.expr()?);
                while self.eat(",") {
                    index.push(self.expr()?);
                }
                self.sign("]")?;
            }
            segs.push(Seg { name, index });
            if !self.eat(".") {
                return Ok(Ref { at, segs });
            }
        }
    }

    /// Whether there's a space before this token.
    fn apart(&self) -> bool {
        let (a, b) = (&self.toks[self.i.saturating_sub(1)].1, &self.toks[self.i].1);
        a.line != b.line || a.col + a.len != b.col
    }
    fn long_name(&mut self, from: usize) -> Result<Expr> {
        self.i = from;
        let at = self.at();
        Ok(Expr { at, value: Value::Named(self.reference()?) })
    }
    fn expr(&mut self) -> Result<Expr> {
        self.deeper(Self::value)
    }
    fn value(&mut self) -> Result<Expr> {
        let at = self.at();
        let value = match self.peek().clone() {
            Tok::Str(s) => {
                let from = self.i;
                self.next();
                // `"a b".c` and `"a b"[c]` name something, as they do elsewhere.
                if matches!(self.peek(), Tok::P("." | "[")) && !self.apart() {
                    return self.long_name(from);
                }
                Value::Str(s)
            }
            Tok::Id(s) if *self.after() == Tok::P("(") => {
                self.next();
                self.next();
                let mut args = Vec::new();
                self.skip_nl();
                while !self.eat(")") {
                    args.push(self.expr()?);
                    self.skip_nl();
                    if !self.comma() && !self.is(")") {
                        return self.found("`,` or `)` after this value");
                    }
                }
                Value::Call(s, args)
            }
            Tok::Id(s) => {
                let from = self.i;
                self.next();
                let mut path = vec![s];
                while self.eat(".") {
                    path.push(match self.peek() {
                        // A quoted name in the middle, or a loop key further on.
                        Tok::Str(_) => return self.long_name(from),
                        _ => self.id("a name")?,
                    });
                }
                if self.is("[") && !self.apart() {
                    return self.long_name(from);
                }
                Value::Path(path)
            }
            Tok::P("[") => {
                self.next();
                let mut list = Vec::new();
                loop {
                    self.skip_nl();
                    if self.eat("]") {
                        break;
                    }
                    list.push(self.expr()?);
                    self.skip_nl();
                    if !self.eat(",") && !self.is("]") {
                        return self.found("`,` or `]` in this list");
                    }
                }
                Value::List(list)
            }
            Tok::P("{") => {
                self.next();
                let mut rec = BTreeMap::new();
                loop {
                    self.skip_nl();
                    if self.eat("}") {
                        break;
                    }
                    let k = written(&self.quotable("a field name")?);
                    self.sign(":")?;
                    rec.insert(k, self.expr()?);
                    self.skip_nl();
                    if !self.eat(",") && !self.is("}") {
                        return self.found("`,` or `}` in this record");
                    }
                }
                Value::Record(rec)
            }
            _ => return self.found("a value"),
        };
        Ok(Expr { at, value })
    }
}
