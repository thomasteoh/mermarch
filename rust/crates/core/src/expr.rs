//! Works out what expressions are worth. Nothing here changes the model.

use crate::concepts::Held;
use crate::diag::{Diagnostic, Result, Span, fail};
use crate::kinds::{LAYERS, Status, Tone, closest, relation_word};
use crate::model::*;
use crate::syntax::{Expr, Node, Op, Part, Ref, Seg, Stmt, Value};
use crate::types::PropType;
use crate::values;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const MOST_STEPS: usize = 1_000_000;
/// Reading a value is a small part of a step.
const PART: usize = 16;

/// Text built from other text can double at every step.
const LONGEST: usize = 100_000;
const LONGEST_RANGE: usize = 10_000;

/// Shared, because loops copy their variables on every turn. Lists and records
/// know how deep they go, so none can be too deep to take apart. Yes and no
/// are the text `yes` and `no`.
#[derive(Clone, Debug)]
pub(crate) enum Val {
    S(Arc<str>),
    L(Arc<Vec<Val>>, u32),
    R(Arc<BTreeMap<String, Val>>, u32),
    /// An element.
    E(Id),
    /// A column, by its position in the element's `fields`.
    C(Id, usize),
    /// An entity, by its position in the model's.
    N(usize),
    /// A setting that nobody gave. It's equal to nothing.
    Unset,
}

impl Val {
    fn depth(&self) -> u32 {
        match self {
            Val::L(_, d) | Val::R(_, d) => *d,
            _ => 0,
        }
    }
    pub fn list(all: Vec<Val>) -> Self {
        let d = all.iter().map(Val::depth).max().unwrap_or(0) + 1;
        Val::L(all.into(), d)
    }
    pub fn texts<'a>(all: impl IntoIterator<Item = &'a String>) -> Self {
        Val::list(all.into_iter().map(|s| s.as_str().into()).collect())
    }
    fn what(&self) -> &'static str {
        match self {
            Val::S(_) => "text",
            Val::L(..) => "a list",
            Val::R(..) => "a record",
            Val::E(_) => "an element",
            Val::C(..) => "a column",
            Val::N(_) => "an entity",
            Val::Unset => "a setting that isn't there",
        }
    }
}

impl From<&str> for Val {
    fn from(s: &str) -> Self {
        Val::S(s.into())
    }
}
impl From<bool> for Val {
    fn from(b: bool) -> Self {
        if b { "yes" } else { "no" }.into()
    }
}

pub(crate) type Env = Arc<BTreeMap<String, Val>>;

/// Counts work, so a small file can't ask for the impossible.
#[derive(Debug, Default)]
pub(crate) struct Steps {
    parts: Cell<usize>,
    told: Cell<bool>,
}

impl Steps {
    /// Fails once there's been too much.
    pub fn spend(&self, n: usize, at: &Span) -> Result<()> {
        self.part(n.saturating_mul(PART), at)
    }
    pub fn part(&self, n: usize, at: &Span) -> Result<()> {
        self.parts.set(self.parts.get().saturating_add(n));
        if self.over() { fail(TOO_MANY, at, "this model takes too many steps, look for loops inside loops") } else { Ok(()) }
    }
    pub fn over(&self) -> bool {
        self.parts.get() > MOST_STEPS * PART
    }
    pub fn stop(&self) {
        self.parts.set(MOST_STEPS * PART + 1);
        self.told.set(true);
    }
    /// Whether a problem is worth adding. Too many steps is said once.
    pub fn news(&self, d: &Diagnostic) -> bool {
        d.code != TOO_MANY || !d.message.contains("too many steps") || !self.told.replace(true)
    }
    /// A later stage gets its own allowance.
    pub fn renew(&self) {
        if !self.over() {
            self.parts.set(0);
        }
    }
}
const TOO_MANY: &str = "E207";

/// Lines by the element they start or end at, for expressions such as
/// `r.applies_to`.
#[derive(Debug, Default)]
pub(crate) struct Links(BTreeMap<(Id, &'static str), Vec<Id>>);

impl Links {
    pub fn new(m: &Model) -> Self {
        let mut all = BTreeMap::new();
        for e in &m.edges {
            let Some(r) = e.rel().filter(|r| !r.name.is_empty()) else { continue };
            for (a, b) in [Some((e.from, e.to)), e.both.then_some((e.to, e.from))].into_iter().flatten() {
                all.entry((a, r.name)).or_insert_with(Vec::new).push(b);
                all.entry((b, r.inverse)).or_insert_with(Vec::new).push(a);
            }
        }
        Self(all)
    }
    /// What an element's own lines lead to, and those of the containers around
    /// it, with everything in what they lead to. A line to or from a container
    /// is about everything in it, whichever end you ask from.
    pub fn from(&self, m: &Model, mut of: Id, name: &'static str) -> Vec<Id> {
        let (mut out, mut seen) = (Vec::new(), BTreeSet::new());
        loop {
            for &i in self.0.get(&(of, name)).into_iter().flatten() {
                // One to a container is about everything in it as well.
                out.extend(std::iter::once(i).chain(m.walk(i)).filter(|i| seen.insert(*i)));
            }
            match m[of].parent {
                Some(p) if p != ROOT => of = p,
                _ => return out,
            }
        }
    }
}

/// What an expression can see.
#[derive(Clone, Copy)]
pub(crate) struct Cx<'a> {
    pub env: &'a Env,
    pub steps: &'a Steps,
    /// None in a theme, which has no elements.
    pub m: Option<&'a Model>,
    /// Only once everything is declared, for patterns and rules.
    pub links: Option<&'a Links>,
}

pub(crate) fn eval(e: &Expr, cx: Cx) -> Result<Val> {
    cx.steps.part(1, &e.at)?;
    let nest = |v: Val| if v.depth() > 64 { fail("E110", &e.at, "these lists are nested more than 64 deep") } else { Ok(v) };
    match &e.value {
        Value::Str(parts) => Ok(Val::S(fill(parts, e, cx)?.into())),
        Value::List(l) => cx.steps.part(l.len(), &e.at).and_then(|()| nest(Val::list(l.iter().map(|x| eval(x, cx)).collect::<Result<_>>()?))),
        Value::Record(r) => {
            let r: BTreeMap<String, Val> = r.iter().map(|(k, x)| Ok((k.clone(), eval(x, cx)?))).collect::<Result<_>>()?;
            let d = r.values().map(Val::depth).max().unwrap_or(0) + 1;
            nest(Val::R(r.into(), d))
        }
        Value::Path(p) => match lookup(p.iter().map(String::as_str), cx, &e.at)? {
            Some(v) => Ok(v),
            None if cx.env.contains_key(&p[0]) => fail("E202", &e.at, format!("`{}` has no field `{}`", p[0], p[1..].join("."))),
            None => Ok(Val::S(p.join(".").into())),
        },
        Value::Named(r) => Ok(Val::S(written(r, cx)?.into())),
        Value::Call(name, args) => call(name, args, e, cx).and_then(nest),
        Value::Every(kind) => fail("E228", &e.at, format!("`every {kind}` works only in patterns and rules, which run after everything is declared")),
        Value::All(l) => Ok(l.iter().try_fold(true, |a, x| Ok::<_, Box<Diagnostic>>(a && truth(x, cx)?))?.into()),
        Value::Any(l) => Ok(l.iter().try_fold(false, |a, x| Ok::<_, Box<Diagnostic>>(a || truth(x, cx)?))?.into()),
        Value::Not(x) => Ok((!truth(x, cx)?).into()),
        Value::Test(t) => Ok(test(&t.0, &t.1, &t.2, &e.at, cx)?.into()),
    }
}

/// Whether a test holds.
pub(crate) fn truth(e: &Expr, cx: Cx) -> Result<bool> {
    let v = eval(e, cx)?;
    if let Value::Path(p) = &e.value
        && cx.env.contains_key(&p[0])
    {
        return is_set(&v, p, e, cx);
    }
    match v {
        Val::S(s) if matches!(&*s, "yes" | "true") => Ok(true),
        Val::S(s) if matches!(&*s, "no" | "false") => Ok(false),
        Val::Unset => Ok(false),
        Val::S(s) => fail("E227", &e.at, format!("`{s}` isn't yes or no. Compare it with something, such as `x == {}`", if s.len() < 30 { &s } else { "\"text\"" })),
        v => fail("E227", &e.at, format!("this is {}, not yes or no. Compare it with something", v.what())),
    }
}

/// Whether a setting or variable has something in it. One that holds yes or no
/// means what it says.
fn is_set(v: &Val, p: &[String], e: &Expr, cx: Cx) -> Result<bool> {
    let words = match (p, cx.m) {
        ([up @ .., name], Some(m)) if !up.is_empty() => match lookup(up.iter().map(String::as_str), cx, &e.at)? {
            Some(Val::E(i)) => m.kinds.prop(&m[i].kind, name).is_none_or(|d| matches!(d.of, PropType::Text)),
            Some(Val::C(..)) => !matches!(name.as_str(), "key" | "balance" | "watermark"),
            _ => false,
        },
        _ => false,
    };
    // Live is what an element is when nobody says, so it isn't set by itself.
    if let ([up @ .., last], Some(m)) = (p, cx.m)
        && last == "status"
        && let Some(Val::E(i)) = lookup(up.iter().map(String::as_str), cx, &e.at)?
    {
        return Ok(m[i].status.is_some());
    }
    Ok(match v {
        Val::S(s) if !words && matches!(&**s, "no" | "false") => false,
        Val::S(s) => !s.trim().is_empty(),
        Val::L(l, _) => !l.is_empty(),
        Val::R(r, _) => !r.is_empty(),
        Val::E(_) | Val::C(..) | Val::N(_) => true,
        Val::Unset => false,
    })
}

fn test(a: &Expr, op: &Op, b: &Expr, at: &Span, cx: Cx) -> Result<bool> {
    let (x, y) = (eval(a, cx)?, eval(b, cx)?);
    let cannot = |v: &Val| fail("E227", at, format!("{} can't be compared this way", v.what()));
    match op {
        Op::Has => return has(&x, &y, at, cx),
        Op::Is => return is(&x, &y, b, cx),
        Op::Relation(name) => return related(&x, name, &y, b, cx),
        _ => {}
    }
    let (left, right) = (sort(a, cx)?, sort(b, cx)?);
    for (sort, other) in [(&left, b), (&right, a)] {
        if let (Sort::Words(all), Some(w)) = (sort, literal(other, cx))
            && !all.iter().any(|x| x == w)
        {
            let near = closest(w, all.iter().map(String::as_str));
            return Err(Box::new(Diagnostic::error("E227", &other.at, format!("this can be {}, so it's never `{w}`", all.join(", "))).suggest(near)));
        }
    }
    let (s, t) = match (&x, &y) {
        // Nobody said, so nothing about it holds.
        (Val::Unset, _) | (_, Val::Unset) => return Ok(*op == Op::Ne),
        (Val::E(_) | Val::C(..) | Val::N(_), _) | (_, Val::E(_) | Val::C(..) | Val::N(_)) if matches!(op, Op::Eq | Op::Ne) => {
            return Ok((show(&x, a, cx)? == show(&y, b, cx)?) == (*op == Op::Eq));
        }
        (Val::S(s), Val::S(t)) => (s, t),
        (Val::S(_), v) | (v, _) => return cannot(v),
    };
    cx.steps.part((s.len() + t.len()) / 100, at)?;
    let clash = |why| Box::new(Diagnostic::error("E227", at, why));
    // What's declared as text isn't weighed up as a number.
    let text = matches!(left, Sort::Text | Sort::Version) || matches!(right, Sort::Text | Sort::Version);
    if text && matches!(op, Op::Eq | Op::Ne) {
        return Ok((s == t) == (*op == Op::Eq));
    }
    if matches!(op, Op::Eq | Op::Ne) {
        return Ok(values::same(s, t).map_err(clash)? == (*op == Op::Eq));
    }
    let version = matches!(left, Sort::Version) || matches!(right, Sort::Version);
    let o = match values::versions(s, t).filter(|_| version) {
        Some(o) => o,
        None => values::compare(s, t).map_err(clash)?,
    };
    Ok(match op {
        Op::Lt => o.is_lt(),
        Op::Le => o.is_le(),
        Op::Gt => o.is_gt(),
        _ => o.is_ge(),
    })
}

/// How a fact about an element or column compares.
enum Sort {
    Text,
    /// Text that has an order of its own.
    Version,
    /// One of a few words.
    Words(Vec<String>),
    /// By what it's worth.
    Other,
}

fn sort(e: &Expr, cx: Cx) -> Result<Sort> {
    let (Value::Path(p), Some(m)) = (&e.value, cx.m) else { return Ok(Sort::Other) };
    let [up @ .., name] = &p[..] else { return Ok(Sort::Other) };
    if up.is_empty() || !cx.env.contains_key(&up[0]) {
        return Ok(Sort::Other);
    }
    let words = |l: &[&str]| Sort::Words(l.iter().map(|w| w.to_string()).collect());
    Ok(match lookup(up.iter().map(String::as_str), cx, &e.at)? {
        Some(Val::E(i)) => match (name.as_str(), m.kinds.prop(&m[i].kind, name).map(|d| &d.of)) {
            ("tone", _) => words(Tone::WORDS),
            ("status", _) => words(Status::WORDS),
            ("layer", _) => words(LAYERS),
            ("version", _) => Sort::Version,
            (_, Some(PropType::OneOf(l))) => Sort::Words(l.clone()),
            (_, Some(PropType::Text)) | ("name" | "label" | "path" | "detail" | "meta" | "product" | "tip" | "icon" | "owner" | "domain", _) => Sort::Text,
            _ => Sort::Other,
        },
        Some(Val::N(_)) => Sort::Text,
        Some(Val::C(..)) if !matches!(name.as_str(), "key" | "balance" | "watermark") => Sort::Text,
        _ => Sort::Other,
    })
}

/// A value that's written out where it's compared.
fn literal<'a>(e: &'a Expr, cx: Cx) -> Option<&'a str> {
    match &e.value {
        Value::Path(p) if p.len() == 1 && !cx.env.contains_key(&p[0]) => Some(&p[0]),
        Value::Str(parts) => match &parts[..] {
            [Part::Text(s)] => Some(s),
            _ => None,
        },
        _ => None,
    }
}

/// Settings that are facts about every element, so `props` doesn't hold them.
const STATED: &[&str] = &["label", "detail", "meta", "product", "tip", "icon", "owner", "domain", "layer", "tone", "unit", "formula", "means", "grain"];

/// Whether a setting has something in it.
fn stated(v: &Val, name: &str, at: &Span, cx: Cx) -> Result<bool> {
    let known = match (v, cx.m) {
        (Val::E(i), Some(m)) if name == "status" => return Ok(m[*i].status.is_some()),
        (Val::E(_), _) => STATED.contains(&name),
        (Val::C(..), _) => ["key", "unit", "means", "entity", "null", "values", "balance", "watermark", "how", "masks"].contains(&name),
        (Val::N(_), _) => ["means", "owner", "domain", "key", "parent"].contains(&name),
        _ => false,
    };
    Ok(known
        && match fact(v, name, at, cx)? {
            Val::Unset => false,
            Val::L(l, _) => !l.is_empty(),
            Val::S(s) => !(s.is_empty() || (matches!(v, Val::C(..)) && matches!(name, "key" | "balance" | "watermark") && &*s == "no")),
            _ => true,
        })
}

/// A list has an item, a record has a field, and an element or column has a
/// class, a tag or a setting.
fn has(x: &Val, y: &Val, at: &Span, cx: Cx) -> Result<bool> {
    let want = match (y, cx.m) {
        (Val::S(s), _) => s.to_string(),
        (Val::E(i), Some(m)) => m[*i].path.clone(),
        (Val::N(n), Some(m)) => entity(m, *n).to_string(),
        _ => return fail("E227", at, format!("`has` needs a name after it, not {}", y.what())),
    };
    let marked = |l: &[Mark]| l.iter().any(|c| c.class == want);
    Ok(match (x, cx.m) {
        (Val::L(l, _), m) => {
            cx.steps.part(l.len(), at)?;
            l.iter().any(|v| match v {
                Val::S(s) => **s == *want,
                Val::E(i) => m.is_some_and(|m| m[*i].path == want),
                Val::N(n) => m.is_some_and(|m| entity(m, *n) == want),
                Val::C(i, k) => m.is_some_and(|m| m[*i].fields.get(*k).is_some_and(|f| f.name == want) || column_path(m, *i, *k) == want),
                _ => false,
            })
        }
        (Val::R(r, _), _) => r.contains_key(&want),
        (Val::E(i), Some(m)) => {
            let e = &m[*i];
            marked(&e.classes) || e.tags.contains(&want) || e.props.contains_key(&want) || e.fields.iter().any(|f| f.name == want) || stated(x, &want, at, cx)?
        }
        (Val::C(i, k), Some(m)) => m[*i].fields.get(*k).is_some_and(|f| marked(&f.classes)) || stated(x, &want, at, cx)?,
        (Val::N(_), _) => stated(x, &want, at, cx)?,
        (Val::Unset, _) => false,
        _ => return fail("E227", at, "`has` works on lists, elements and columns"),
    })
}

/// The kind a name stands for, checked.
fn kind_of(v: &Val, e: &Expr, cx: Cx) -> Result<Option<String>> {
    let (Val::S(k), Some(m)) = (v, cx.m) else { return Ok(None) };
    if m.kinds.get(k).is_none() {
        let near = closest(k, m.kinds.names());
        return Err(Box::new(Diagnostic::error("E209", &e.at, format!("there's no kind called `{k}`")).suggest(near)));
    }
    Ok(Some(k.to_string()))
}

fn is(x: &Val, y: &Val, b: &Expr, cx: Cx) -> Result<bool> {
    let Some(kind) = kind_of(y, b, cx)? else { return fail("E227", &b.at, "`is` needs a kind after it, such as `d is database`") };
    match (x, cx.m) {
        (Val::E(i), Some(m)) => Ok(m.is(*i, &kind)),
        (Val::Unset, _) => Ok(false),
        _ => fail("E227", &b.at, format!("only an element has a kind, and this is {}", x.what())),
    }
}

/// `d governed_by policy` holds when one of its lines leads to that element, or
/// to one of that kind.
fn related(x: &Val, name: &str, y: &Val, b: &Expr, cx: Cx) -> Result<bool> {
    let (Val::E(i), Some(m)) = (x, cx.m) else {
        return if matches!(x, Val::Unset) { Ok(false) } else { fail("E227", &b.at, format!("`{name}` starts from an element, and this is {}", x.what())) };
    };
    let all = leads(*i, name, &b.at, cx)?;
    match y {
        Val::E(j) => Ok(all.contains(j)),
        _ => match kind_of(y, b, cx)? {
            Some(kind) => Ok(all.iter().any(|j| m.is(*j, &kind))),
            None => fail("E227", &b.at, format!("`{name}` needs an element or a kind after it")),
        },
    }
}

fn leads(i: Id, name: &str, at: &Span, cx: Cx) -> Result<Vec<Id>> {
    let (Some(m), Some(links)) = (cx.m, cx.links) else {
        return fail("E228", at, format!("`{name}` follows connections, so it works only in patterns and rules, which run after everything is declared"));
    };
    let Some((r, inverse)) = relation_word(name) else { return Ok(vec![]) };
    let all = links.from(m, i, if inverse { r.inverse } else { r.name });
    cx.steps.part(1 + all.len(), at)?;
    Ok(all)
}

fn call(name: &str, args: &[Expr], e: &Expr, cx: Cx) -> Result<Val> {
    const ALL: &[(&str, &str)] = &[
        ("count", "count(list)"),
        ("lower", "lower(text)"),
        ("upper", "upper(text)"),
        ("replace", "replace(text, from, to)"),
        ("join", "join(list, \", \")"),
        ("range", "range(1, 5)"),
    ];
    let Some((_, how)) = ALL.iter().find(|f| f.0 == name) else {
        let near = closest(name, ALL.iter().map(|f| f.0));
        let all: Vec<_> = ALL.iter().map(|f| f.0).collect();
        return Err(Box::new(Diagnostic::error("E202", &e.at, format!("there's no function called `{name}`, only {}", all.join(", "))).suggest(near)));
    };
    let wrong = || fail("E214", &e.at, format!("write `{how}`"));
    let vals: Vec<Val> = args.iter().map(|a| eval(a, cx)).collect::<Result<_>>()?;
    let say = |i: usize| show(&vals[i], &args[i], cx);
    let out = match (name, &vals[..]) {
        ("count", [Val::L(l, _)]) => return Ok(l.len().to_string().as_str().into()),
        ("count", [Val::R(r, _)]) => return Ok(r.len().to_string().as_str().into()),
        ("count", [Val::Unset]) => return Ok("0".into()),
        ("lower", [Val::S(s)]) => s.to_lowercase(),
        ("upper", [Val::S(s)]) => s.to_uppercase(),
        ("replace", [Val::S(s), Val::S(from), Val::S(to)]) if !from.is_empty() => {
            // Counted first, because a short text can grow past any memory.
            let grown = s.matches(&**from).count().saturating_mul(to.len());
            if grown > LONGEST {
                return too_long(e);
            }
            s.replace(&**from, to)
        }
        ("join", [Val::L(l, _), Val::S(by)]) => {
            let mut out = String::new();
            for (i, v) in l.iter().enumerate() {
                if i > 0 {
                    out += by;
                }
                out += &show(v, &args[0], cx)?;
                if out.len() > LONGEST {
                    return too_long(e);
                }
            }
            out
        }
        ("range", [_] | [_, _]) => {
            let n = |i: usize| say(i)?.parse::<usize>().or_else(|_| fail("E204", &args[i].at, "`range` needs whole numbers, such as `range(1, 5)`"));
            let (from, to) = if vals.len() == 1 { (1, n(0)?) } else { (n(0)?, n(1)?) };
            let many = to.saturating_add(1).saturating_sub(from);
            if many > LONGEST_RANGE || to == usize::MAX {
                return fail("E207", &e.at, format!("a range can hold {LONGEST_RANGE} numbers at most"));
            }
            cx.steps.part(4 * many, &e.at)?;
            return Ok(Val::list((from..=to).map(|n| n.to_string().as_str().into()).collect()));
        }
        _ => return wrong(),
    };
    cx.steps.part(out.len() / 100, &e.at)?;
    if out.len() > LONGEST { too_long(e) } else { Ok(Val::S(out.into())) }
}

fn too_long<T>(e: &Expr) -> Result<T> {
    fail("E207", &e.at, format!("this text is longer than {LONGEST} characters"))
}

/// Puts values in the holes in some text.
fn fill(parts: &[Part], e: &Expr, cx: Cx) -> Result<String> {
    let mut out = String::new();
    for p in parts {
        match p {
            Part::Text(s) => out += s,
            Part::Hole(n) => match lookup(n.split('.'), cx, &e.at)? {
                Some(Val::L(..) | Val::R(..)) => return fail("E203", &e.at, format!("`{n}` is a list or record, so it can't go in text")),
                Some(v) => out += &show(&v, e, cx)?,
                None if n.split_once('-').is_some_and(|(a, _)| cx.env.contains_key(a)) => {
                    return fail("E202", &e.at, format!("`{n}` isn't defined here. There's no arithmetic, so work the number out and write that"));
                }
                None => return fail("E202", &e.at, format!("`{n}` isn't defined here. Write `\\{{` for a brace that isn't a variable")),
            },
        }
        if out.len() > LONGEST {
            return too_long(e);
        }
    }
    cx.steps.part(out.len() / 100, &e.at)?;
    Ok(out)
}

/// None when the name isn't a variable, or a record has no such field.
fn lookup<'b>(mut path: impl Iterator<Item = &'b str>, cx: Cx, at: &Span) -> Result<Option<Val>> {
    let Some(mut v) = path.next().and_then(|p| cx.env.get(p)).cloned() else { return Ok(None) };
    for p in path {
        v = match v {
            Val::R(r, _) => match r.get(p) {
                Some(v) => v.clone(),
                None => return Ok(None),
            },
            Val::E(_) | Val::C(..) | Val::N(_) => fact(&v, p, at, cx)?,
            Val::Unset => Val::Unset,
            _ => return Ok(None),
        };
    }
    Ok(Some(v))
}

/// A value as one piece of text. An element or column gives its path.
pub(crate) fn show(v: &Val, e: &Expr, cx: Cx) -> Result<String> {
    Ok(match (v, cx.m) {
        (Val::S(s), _) => s.to_string(),
        (Val::E(i), Some(m)) => m[*i].path.clone(),
        (Val::N(n), Some(m)) => entity(m, *n).to_string(),
        (Val::C(i, k), Some(m)) => column_path(m, *i, *k),
        (Val::Unset, _) => String::new(),
        _ => return fail("E203", &e.at, "expected text here, found a list or record"),
    })
}

fn entity(m: &Model, n: usize) -> &str {
    m.entities.get(n).map_or("", |e| &e.name)
}

pub(crate) fn column_path(m: &Model, i: Id, k: usize) -> String {
    let name = m[i].fields.get(k).map_or("", |f| f.name.as_str());
    format!("{}.{}", m[i].path, crate::eval::path_part(name))
}

pub(crate) fn text(e: &Expr, cx: Cx) -> Result<String> {
    show(&eval(e, cx)?, e, cx)
}

/// Text for a place that holds one line.
pub(crate) fn flat(e: &Expr, cx: Cx) -> Result<String> {
    Ok(text(e, cx)?.replace('\n', " "))
}

pub(crate) fn seg_name(s: &Seg, cx: Cx) -> Result<String> {
    let mut name = text(&s.name, cx)?;
    if name.trim().is_empty() || name.contains('\n') {
        return fail("E107", &s.name.at, "a name needs some text, all on one line");
    }
    if !s.index.is_empty() {
        let keys: Vec<String> = s.index.iter().map(|e| flat(e, cx)).collect::<Result<_>>()?;
        name = format!("{name}[{}]", keys.join(","));
    }
    Ok(name)
}

/// A name as it's written in a path, with its loop keys worked out.
pub(crate) fn written(r: &Ref, cx: Cx) -> Result<String> {
    let parts: Vec<String> = r.segs.iter().map(|s| Ok(crate::eval::path_part(&seg_name(s, cx)?))).collect::<Result<_>>()?;
    Ok(parts.join("."))
}

/// Reads the `let` lines of a block, each able to use the ones above it.
pub(crate) fn lets(stmts: &[Stmt], cx: Cx, bad: &mut Vec<Diagnostic>) -> Env {
    let mut vars = cx.env.clone();
    for s in stmts {
        if let Node::Let { name, value } = &s.node {
            if vars.contains_key(name) {
                bad.push(Diagnostic::error("E206", &s.at, format!("`{name}` already has a value")));
                continue;
            }
            match eval(value, Cx { env: &vars, ..cx }) {
                Ok(v) => {
                    Arc::make_mut(&mut vars).insert(name.clone(), v);
                }
                Err(e) if cx.steps.news(&e) => bad.push(*e),
                Err(_) => {}
            }
        }
    }
    vars
}

/// The variables for each turn of a loop. A loop key names what the loop makes,
/// so none can come twice.
pub(crate) fn bind(var: &str, list: &Expr, cx: Cx, at: &Span) -> Result<impl Iterator<Item = Env> + use<>> {
    let Val::L(items, _) = eval(list, cx)? else {
        return fail("E210", at, "`for` needs a list to loop over");
    };
    if cx.env.contains_key(var) {
        return fail("E206", at, format!("`{var}` already has a value"));
    }
    cx.steps.part(items.len(), at)?;
    let mut seen = BTreeSet::new();
    for v in items.iter() {
        if let Val::S(s) = v
            && !seen.insert(&**s)
        {
            return fail("E221", &list.at, format!("`{s}` is in this loop twice, and each turn needs its own key"));
        }
    }
    drop(seen);
    let (var, env) = (var.to_string(), cx.env.clone());
    Ok((0..items.len()).map(move |i| {
        let mut inner = env.clone();
        Arc::make_mut(&mut inner).insert(var.clone(), items[i].clone());
        inner
    }))
}

/// A setting or fact about an element or column, by name.
fn fact(v: &Val, name: &str, at: &Span, cx: Cx) -> Result<Val> {
    let Some(m) = cx.m else { return Ok(Val::Unset) };
    let some = |s: &str| if s.is_empty() { Val::Unset } else { s.into() };
    let marks = |l: &[Mark]| Val::texts(l.iter().map(|c| &c.class));
    let i = match v {
        Val::C(i, k) => {
            let Some(f) = m[*i].fields.get(*k) else { return Ok(Val::Unset) };
            return Ok(match name {
                "name" | "label" => f.name.as_str().into(),
                "path" => column_path(m, *i, *k).as_str().into(),
                "dataset" => Val::E(*i),
                "type" => some(&f.kind),
                "key" => f.key.into(),
                "unit" => some(&f.unit),
                "means" => some(&f.term),
                "entity" => some(&f.entity),
                "null" => some(&f.null),
                "values" => Val::texts(&f.values),
                "balance" => f.balance.into(),
                "watermark" => f.watermark.into(),
                "how" => some(&f.how),
                "class" => marks(&f.classes),
                "masks" => Val::texts(&f.masks),
                _ => {
                    let all = ["name", "path", "dataset", "type", "key", "unit", "means", "entity", "null", "values", "balance", "watermark", "how", "class", "masks"];
                    return unknown("a column", name, at, all.into_iter());
                }
            });
        }
        Val::N(n) => return about_entity(m, *n, name, at, cx),
        Val::E(i) => *i,
        _ => return Ok(Val::Unset),
    };
    let e = &m[i];
    if name == "name" {
        return Ok(e.name.as_str().into());
    }
    if name == "path" {
        return Ok(e.path.as_str().into());
    }
    if cx.links.is_none() && e.origin.is_generated() {
        // A later line could still change it, and order mustn't matter.
        return fail("E228", at, format!("`{}` was made by a module, so `{name}` can be read only in patterns and rules", e.path));
    }
    // Before everything is declared, nothing has been handed down yet.
    let above = |of: fn(&Element) -> &str| {
        let mut at = Some(i);
        while let Some(i) = at {
            if !of(&m[i]).is_empty() {
                return of(&m[i]).into();
            }
            at = m[i].parent;
        }
        Val::Unset
    };
    Ok(match name {
        "label" => e.label.plain.as_str().into(),
        "kind" => e.kind.as_str().into(),
        "detail" => some(&e.detail),
        "meta" => some(&e.meta),
        "product" => some(&e.product),
        "tip" => some(&e.tip),
        "icon" => some(&e.icon),
        "owner" => above(|e| &e.owner),
        "domain" => above(|e| &e.domain),
        "layer" if e.layer.is_empty() => m.kinds.layer(&e.kind).into(),
        "layer" => e.layer.as_str().into(),
        "tone" => e.tone.map_or(Val::Unset, |t| t.word().into()),
        "status" => e.status.unwrap_or(Status::Live).word().into(),
        "tags" | "tag" => Val::texts(&e.tags),
        "class" => marks(&e.classes),
        "unit" => some(&e.unit),
        "formula" => some(&e.formula),
        "means" => some(&e.term),
        "grain" => Val::texts(&e.grain),
        "columns" => Val::list((0..e.fields.len()).map(|k| Val::C(i, k)).collect()),
        "inside" => Val::list(e.children.iter().map(|&c| Val::E(c)).collect()),
        "parent" => e.parent.filter(|&p| p != ROOT).map_or(Val::Unset, Val::E),
        _ => {
            if let Some(p) = e.props.get(name) {
                return Ok(prop(&p.value));
            }
            if let Some(d) = m.kinds.prop(&e.kind, name) {
                return Ok(d.default.as_ref().map_or(Val::Unset, prop));
            }
            if name == "entities" {
                cx.steps.part(m.entities.len() + e.fields.len(), at)?;
                return Ok(Val::list(Held::new(m).of(e).into_iter().map(|h| Val::N(h.0)).collect()));
            }
            if relation_word(name).is_some() {
                return Ok(Val::list(leads(i, name, at, cx)?.into_iter().map(Val::E).collect()));
            }
            if e.kind == "box" || m.kinds.any_prop(name) {
                return Ok(Val::Unset);
            }
            let words = ["label", "kind", "detail", "owner", "domain", "layer", "tone", "status", "tags", "class", "columns", "entities", "inside", "parent"];
            return unknown(&format!("`{}`", e.kind), name, at, words.into_iter().chain(m.kinds.props(&e.kind).into_iter().map(|p| p.name.as_str())));
        }
    })
}

/// A setting or fact about an entity, by name.
fn about_entity(m: &Model, n: usize, name: &str, at: &Span, cx: Cx) -> Result<Val> {
    let Some(e) = m.entities.get(n) else { return Ok(Val::Unset) };
    let some = |s: &str| if s.is_empty() { Val::Unset } else { s.into() };
    let find = |name: &str| m.entities.iter().position(|x| x.name == name);
    Ok(match name {
        "name" => e.name.as_str().into(),
        "label" => e.label.as_str().into(),
        "means" => some(&e.means),
        "owner" => some(&e.owner),
        "domain" => some(&e.domain),
        "key" => Val::texts(&e.key),
        "parent" => {
            cx.steps.part(m.entities.len(), at)?;
            find(&e.parent).map_or(Val::Unset, Val::N)
        }
        // Either way round, as both are about it.
        "related" => {
            cx.steps.part(m.relationships.len() + m.entities.len(), at)?;
            let other = |r: &Relationship| if r.from == e.name { Some(r.to.clone()) } else { (r.to == e.name).then(|| r.from.clone()) };
            let near: BTreeSet<String> = m.relationships.iter().filter_map(other).collect();
            Val::list(m.entities.iter().enumerate().filter(|(_, x)| near.contains(&x.name)).map(|(i, _)| Val::N(i)).collect())
        }
        "tables" => {
            cx.steps.part(m.entities.len(), at)?;
            let held = Held::new(m);
            let mut out = Vec::new();
            for i in m.walk(ROOT) {
                cx.steps.part(1 + m[i].fields.len(), at)?;
                if held.of(&m[i]).iter().any(|h| h.0 == n) {
                    out.push(Val::E(i));
                }
            }
            Val::list(out)
        }
        _ => return unknown("an entity", name, at, ["name", "label", "means", "owner", "domain", "key", "parent", "related", "tables"].into_iter()),
    })
}

fn unknown<'a, T>(what: &str, name: &str, at: &Span, all: impl Iterator<Item = &'a str>) -> Result<T> {
    Err(Box::new(Diagnostic::error("E202", at, format!("{what} has no setting called `{name}`")).suggest(closest(name, all))))
}

pub(crate) fn prop(v: &PropValue) -> Val {
    match v {
        PropValue::Yes(b) => (*b).into(),
        PropValue::Number(n) => values::show(*n).as_str().into(),
        PropValue::Text(s) => s.as_str().into(),
        PropValue::List(l) => Val::list(l.iter().map(prop).collect()),
    }
}
