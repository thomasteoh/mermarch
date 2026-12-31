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
    pub fn what(&self) -> &'static str {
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
pub(crate) struct Links {
    ends: BTreeMap<(Id, &'static str), Vec<Id>>,
    /// Every element by its path, with those an environment leaves out.
    paths: BTreeMap<String, Id>,
}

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
        let paths = m.elements.iter().enumerate().skip(1).map(|(i, e)| (e.path.clone(), Id(i as u32))).collect();
        Self { ends: all, paths }
    }
    /// The element a written path stands for.
    pub fn named(&self, path: &str) -> Option<Id> {
        self.paths.get(path).copied()
    }
    /// An element with a name like this one, by its whole path.
    pub fn near(&self, m: &Model, name: &str) -> Option<String> {
        let last = name.rsplit('.').next().unwrap_or(name);
        let same = self.paths.values().find(|i| m[**i].name.eq_ignore_ascii_case(last)).map(|i| m[*i].path.clone());
        same.filter(|p| p != name).or_else(|| closest(name, self.paths.keys().map(String::as_str)))
    }
    /// What an element's own lines lead to, and those of the containers around
    /// it, with everything in what they lead to. A line to or from a container
    /// is about everything in it, whichever end you ask from.
    pub fn from(&self, m: &Model, mut of: Id, name: &'static str) -> Vec<Id> {
        let (mut out, mut seen) = (Vec::new(), BTreeSet::new());
        loop {
            for &i in self.ends.get(&(of, name)).into_iter().flatten() {
                // One to a container is about everything in it as well.
                out.extend(std::iter::once(i).chain(m.walk(i)).filter(|i| seen.insert(*i)));
            }
            match m[of].parent {
                Some(p) if p != ROOT => of = p,
                _ => return out,
            }
        }
    }

    /// What `from` finds, and through roles inside roles as well. Joining a
    /// role gives what that role has, so a rule that saw one step would miss
    /// people. `grants` and `granted_to` add only roles, because `p.grants`
    /// is how a rule finds what was granted straight to a person.
    fn reach(&self, m: &Model, of: Id, name: &'static str, spend: impl Fn(usize) -> Result<()>) -> Result<Vec<Id>> {
        let own = self.from(m, of, name);
        spend(1 + own.len())?;
        let role = |i: Id| m.is(i, "role");
        let next = match name {
            "members" | "member_of" => return self.joined(m, of, name, spend),
            "granted_to" => "members",
            "grants" if role(of) => "member_of",
            _ => return Ok(own),
        };
        let mut seen: BTreeSet<Id> = own.iter().copied().collect();
        let mut out = own;
        let starts = if name == "grants" { vec![of] } else { out.clone() };
        for i in starts {
            for r in self.joined(m, i, next, &spend)?.into_iter().filter(|r| role(*r)) {
                let more = if name == "grants" { self.from(m, r, name) } else { vec![r] };
                spend(1 + more.len())?;
                out.extend(more.into_iter().filter(|i| seen.insert(*i)));
            }
        }
        Ok(out)
    }

    /// Everyone in a role or team, or every role someone is in, at any depth.
    fn joined(&self, m: &Model, of: Id, name: &'static str, spend: impl Fn(usize) -> Result<()>) -> Result<Vec<Id>> {
        let who = |i: Id| ["role", "team", "person"].iter().any(|k| m.is(i, k));
        let (mut out, mut seen, mut todo) = (Vec::new(), BTreeSet::from([of]), vec![of]);
        while let Some(i) = todo.pop() {
            let mut near = self.from(m, i, name);
            // Whoever is inside a role or a team belongs to it.
            if name == "members" && who(i) {
                near.extend(m.walk(i).into_iter().filter(|c| who(*c)));
            } else if name == "member_of" && who(i) {
                near.extend(std::iter::successors(m[i].parent, |p| m[*p].parent).filter(|p| *p != ROOT && who(*p)));
            }
            spend(1 + near.len())?;
            for n in near {
                if seen.insert(n) {
                    out.push(n);
                    todo.push(n);
                }
            }
        }
        Ok(out)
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
    /// Groups that modules made, whose settings can still be on their way.
    pub walls: Option<&'a BTreeSet<Id>>,
}

/// The element that a dotted name in a rule starts with, and how many of its
/// parts that takes. The longest name wins.
fn starts(p: &[String], cx: Cx) -> Option<(Id, usize)> {
    let links = cx.links?;
    (1..=p.len()).rev().find_map(|n| links.named(&p[..n].iter().map(|s| crate::eval::path_part(s)).collect::<Vec<_>>().join(".")).map(|i| (i, n)))
}

/// What a dotted name in a rule or pattern says when it isn't a variable, such
/// as `shop.db` or `shop.db.owner`. None leaves it as text.
fn far(p: &[String], at: &Span, cx: Cx) -> Result<Option<Val>> {
    let Some(m) = cx.m.filter(|m| p.len() > 1 && m.kinds.get(&p.join(".")).is_none()) else { return Ok(None) };
    let Some((i, n)) = starts(p, cx) else { return Ok(None) };
    let mut v = Val::E(i);
    for (k, name) in p.iter().enumerate().skip(n) {
        let column = match v {
            Val::E(i) if k == n => m[i].fields.iter().position(|f| f.name == *name).map(|c| Val::C(i, c)),
            _ => None,
        };
        v = match column {
            Some(c) => c,
            None if matches!(v, Val::E(_) | Val::C(..) | Val::N(_)) => fact(&v, name, at, cx)?,
            None => return fail("E202", at, format!("`{}` has no field `{name}`", p[..k].join("."))),
        };
    }
    Ok(Some(v))
}

/// Whether a name was written without quotes, and isn't a variable.
fn bare(e: &Expr, cx: Cx) -> bool {
    match &e.value {
        Value::Path(p) => !cx.env.contains_key(&p[0]),
        Value::Named(_) => true,
        _ => false,
    }
}

/// The element a bare name stands for where only an element makes sense.
fn meant(v: Val, e: &Expr, cx: Cx) -> Result<Val> {
    let (Val::S(s), Some(links), Some(m)) = (&v, cx.links, cx.m) else { return Ok(v) };
    if !bare(e, cx) {
        return Ok(v);
    }
    match links.named(s) {
        Some(i) => Ok(Val::E(i)),
        None => Err(Box::new(Diagnostic::error("E217", &e.at, format!("nothing here is called `{s}`")).suggest(links.near(m, s)))),
    }
}

/// Turns the bare names in a rule's list into the elements they stand for.
/// `[gold, silver]` stays as words, because not all of them are elements.
pub(crate) fn elements(v: Val, e: &Expr, cx: Cx) -> Val {
    let (Val::L(l, d), Some(links)) = (&v, cx.links) else { return v };
    let quoted = |i: usize| matches!(&e.value, Value::List(all) if all.get(i).is_some_and(|x| matches!(x.value, Value::Str(_))));
    let got: Option<Vec<Val>> = l
        .iter()
        .enumerate()
        .map(|(i, v)| match v {
            Val::S(s) if !quoted(i) => links.named(s).map(Val::E),
            v => Some(v.clone()),
        })
        .collect();
    got.map_or(v.clone(), |all| Val::L(all.into(), *d))
}

/// Finds what's wrong in a rule or pattern before it runs, because a part that
/// no match reaches would keep quiet. `vars` holds each `for` variable and the
/// kind it goes through, or an empty word when that isn't known.
pub(crate) fn vet(e: &Expr, vars: &BTreeMap<&str, &str>, cx: Cx, bad: &mut Vec<Diagnostic>) {
    let known = |n: &str| vars.contains_key(n) || cx.env.contains_key(n);
    let Some(m) = cx.m else { return };
    match &e.value {
        Value::Path(p) if p.len() > 1 && !known(&p[0]) => {
            if m.kinds.get(&p.join(".")).is_none() && starts(p, cx).is_none() && !p[0].starts_with(|c: char| c.is_ascii_digit()) {
                let near = closest(&p[0], vars.keys().copied()).map(|n| format!("{n}.{}", p[1..].join(".")));
                bad.push(Diagnostic::error("E202", &e.at, format!("nothing here is called `{}`. Text with a dot in it goes in quotes", p[0])).suggest(near));
            }
        }
        Value::Path(p) if p.len() > 1 => {
            if let Some(kind) = vars.get(p[0].as_str()).filter(|k| !k.is_empty())
                && let Some(d) = no_fact(kind, &p[1], &e.at, m)
            {
                bad.push(d);
            }
        }
        Value::Str(parts) => {
            for n in parts.iter().filter_map(|p| if let Part::Hole(n) = p { Some(n) } else { None }) {
                let first = n.split('.').next().unwrap_or(n);
                if !known(first) {
                    let near = closest(first, vars.keys().copied());
                    bad.push(Diagnostic::error("E202", &e.at, format!("`{n}` isn't defined here. Write `\\{{` for a brace that isn't a variable")).suggest(near));
                }
            }
        }
        Value::List(l) | Value::Call(_, l) | Value::All(l) | Value::Any(l) => l.iter().for_each(|x| vet(x, vars, cx, bad)),
        Value::Record(r) => r.values().for_each(|x| vet(x, vars, cx, bad)),
        Value::Not(x) => vet(x, vars, cx, bad),
        Value::Test(t) => {
            let (a, op, b) = &**t;
            let before = bad.len();
            vet(a, vars, cx, bad);
            vet(b, vars, cx, bad);
            if bad.len() > before {
                return;
            }
            let free = |e: &Expr| matches!(&e.value, Value::Path(p) if p.len() == 1 && !known(&p[0]) && !p[0].starts_with(|c: char| c.is_ascii_digit()));
            let still = |e: &Expr| free(e) || matches!(&e.value, Value::Str(p) if !p.iter().any(|p| matches!(p, Part::Hole(_))));
            if still(a) && still(b) && (free(a) || free(b)) || free(a) && !matches!(op, Op::Eq | Op::Ne) {
                let word = if free(a) { a } else { b };
                if let Value::Path(p) = &word.value {
                    let fix = vars.keys().next().map_or(String::new(), |v| format!(". To read a setting, start with the variable, as in `{v}.{}`", p[0]));
                    bad.push(Diagnostic::error("E202", &word.at, format!("`{}` isn't a variable here, so this test is about two words{fix}", p[0])));
                }
                return;
            }
            let kind = |e: &Expr| match &e.value {
                Value::Path(p) if p.len() == 1 => vars.get(p[0].as_str()).copied().filter(|k| !k.is_empty()),
                _ => None,
            };
            match op {
                Op::Is if free(b) || matches!(&b.value, Value::Path(p) if !known(&p[0])) => {
                    let Value::Path(p) = &b.value else { return };
                    if let Err(d) = kind_of(&p.join(".").as_str().into(), b, cx) {
                        bad.push(*d);
                    }
                }
                Op::Relation(_) if free(b) => {
                    if let Value::Path(p) = &b.value
                        && let Err(d) = end_of(p[0].as_str().into(), b, cx)
                    {
                        bad.push(*d);
                    }
                }
                Op::Has => {
                    if let (Some(kind), Some(w)) = (kind(a), literal(b, cx).filter(|w| !known(w)))
                        && let Some(d) = no_mark(kind, w, &b.at, m)
                    {
                        bad.push(d);
                    }
                }
                Op::Eq | Op::Ne => {
                    for (x, y) in [(a, b), (b, a)] {
                        if free(y)
                            && let Some(k) = kind(x)
                            && !matches!(k, "column" | "entity")
                            && let Value::Path(p) = &y.value
                            && let Err(d) = meant(p[0].as_str().into(), y, cx)
                        {
                            bad.push(*d);
                        }
                    }
                }
                _ => {}
            }
        }
        Value::Named(_) | Value::Path(_) | Value::Every(_) => {}
    }
}

/// Whether a rule could read this from an element.
pub(crate) fn is_fact(m: &Model, i: Id, name: &str) -> bool {
    FACTS.contains(&name) || m[i].props.contains_key(name) || m.kinds.prop(&m[i].kind, name).is_some() || relation_word(name).is_some()
}

/// Why nothing of this kind has a setting called this, or None when it might.
fn no_fact(kind: &str, name: &str, at: &Span, m: &Model) -> Option<Diagnostic> {
    let e = match kind {
        "column" if !COLUMN.contains(&name) => unknown::<()>("a column", name, at, COLUMN.iter().copied()),
        "entity" if m.kinds.get(kind).is_none() && !ENTITY.contains(&name) => unknown("an entity", name, at, ENTITY.iter().copied()),
        "column" | "entity" => return None,
        _ if FACTS.contains(&name) || m.kinds.any_prop(name) || relation_word(name).is_some() || m.elements.iter().any(|e| e.props.contains_key(name)) => return None,
        _ => unknown(&format!("`{kind}`"), name, at, FACTS.iter().copied().chain(m.kinds.props(kind).into_iter().map(|p| p.name.as_str()))),
    };
    e.err().map(|e| *e)
}

/// A warning when `has` asks for something that no class, tag, setting or
/// column is called, so it can never hold.
fn no_mark(kind: &str, word: &str, at: &Span, m: &Model) -> Option<Diagnostic> {
    let facts = match kind {
        "column" => COLUMN,
        "entity" => ENTITY,
        _ => FACTS,
    };
    let there = facts.contains(&word)
        || m.classes.iter().any(|c| c.name == word)
        || m.kinds.any_prop(word)
        || relation_word(word).is_some()
        || m.elements.iter().any(|e| e.props.contains_key(word) || e.tags.iter().any(|t| t == word) || e.fields.iter().any(|f| f.name == word));
    // A file of rules on its own has nothing to look at yet.
    let any = !m.classes.is_empty() || m.elements.iter().any(|e| !e.tags.is_empty());
    if there || !any {
        return None;
    }
    let tags = m.elements.iter().flat_map(|e| e.tags.iter().map(String::as_str));
    let near = closest(word, m.classes.iter().map(|c| c.name.as_str()).chain(tags).chain(facts.iter().copied()));
    Some(Diagnostic::warning("W811", at, format!("no class, tag or setting here is called `{word}`, so nothing can have it")).suggest(near))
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
            None if cx.env.contains_key(&p[0]) => {
                let what = match &cx.env[&p[0]] {
                    Val::S(s) if s.len() < 60 => format!("`{}` is the text `{s}`, so it", p[0]),
                    _ => format!("`{}`", p[0]),
                };
                fail("E202", &e.at, format!("{what} has no field `{}`", p[1..].join(".")))
            }
            None => {
                sum(&p[0], e, cx)?;
                Ok(far(p, &e.at, cx)?.unwrap_or_else(|| Val::S(p.join(".").into())))
            }
        },
        Value::Named(r) => named(r, e, cx),
        Value::Call(name, args) => call(name, args, e, cx).and_then(nest),
        Value::Every(kind) => fail("E228", &e.at, format!("`every {kind}` works only in patterns and rules, which run after everything is declared")),
        Value::All(l) => Ok(l.iter().try_fold(true, |a, x| Ok::<_, Box<Diagnostic>>(a && truth(x, cx)?))?.into()),
        Value::Any(l) => Ok(l.iter().try_fold(false, |a, x| Ok::<_, Box<Diagnostic>>(a || truth(x, cx)?))?.into()),
        Value::Not(x) => Ok((!truth(x, cx)?).into()),
        Value::Test(t) => Ok(test(&t.0, &t.1, &t.2, &e.at, cx)?.into()),
    }
}

/// `n-1` is one word, because names can have a `-` in them.
fn sum(word: &str, e: &Expr, cx: Cx) -> Result<()> {
    match word.split_once('-') {
        Some((n, by)) if cx.env.contains_key(n) && !by.is_empty() && by.bytes().all(|b| b.is_ascii_digit()) => {
            fail("E202", &e.at, format!("`{word}` is one word, and there's no arithmetic here. If you want that text, put it in quotes, as in \"{{{n}}}-{by}\""))
        }
        _ => Ok(()),
    }
}

/// `r["a"]` reads a field of a record. Any other name with a key is an element.
fn named(r: &Ref, e: &Expr, cx: Cx) -> Result<Val> {
    let first = &r.segs[0];
    if !first.index.is_empty()
        && let Value::Str(parts) = &first.name.value
        && let [Part::Text(name)] = &parts[..]
        && let Some(v) = cx.env.get(name)
    {
        let key = flat(&first.index[0], cx)?;
        return match v {
            Val::R(fields, _) if r.segs.len() == 1 && first.index.len() == 1 => match fields.get(&key) {
                Some(v) => Ok(v.clone()),
                None => Err(Box::new(Diagnostic::error("E202", &e.at, format!("`{name}` has no field `{key}`")).suggest(closest(&key, fields.keys().map(String::as_str))))),
            },
            Val::L(..) => fail("E202", &e.at, format!("`{name}` is a list, and one item can't be picked out by its place. Go through it with `for`")),
            _ => Ok(Val::S(written(r, cx)?.into())),
        };
    }
    let path = written(r, cx)?;
    Ok(cx.links.and_then(|l| l.named(&path)).map_or_else(|| Val::S(path.as_str().into()), Val::E))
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
        Val::S(s) if values::yes_no(&s).is_some() => Ok(values::yes_no(&s) == Some(true)),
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
        Val::S(s) if !words && values::yes_no(s) == Some(false) => false,
        Val::S(s) => !s.trim().is_empty(),
        Val::L(l, _) => !l.is_empty(),
        Val::R(r, _) => !r.is_empty(),
        Val::E(_) | Val::C(..) | Val::N(_) => true,
        Val::Unset => false,
    })
}

fn test(a: &Expr, op: &Op, b: &Expr, at: &Span, cx: Cx) -> Result<bool> {
    let (mut x, mut y) = (eval(a, cx)?, eval(b, cx)?);
    let cannot = |v: &Val| fail("E227", at, format!("{} can't be compared this way", v.what()));
    match op {
        Op::Has => {
            if matches!(&x, Val::L(l, _) if l.iter().any(|v| matches!(v, Val::E(_)))) {
                y = meant(y, b, cx)?;
            }
            return has(&x, &y, at, cx);
        }
        Op::Is => return is(&x, &y, b, cx),
        Op::Relation(name) => return related(&x, name, &y, b, cx),
        _ => {}
    }
    let (left, right) = (sort(a, cx)?, sort(b, cx)?);
    // Where only a few words fit, one of them always means itself.
    for (sort, e, v) in [(&left, b, &mut y), (&right, a, &mut x)] {
        if let (Sort::Words(all), Value::Path(p)) = (sort, &e.value)
            && let [word] = &p[..]
            && all.contains(word)
        {
            *v = word.as_str().into();
        }
    }
    // Only the same element is equal to an element, so a name means one.
    if matches!(x, Val::E(_)) {
        y = meant(y, b, cx)?;
    } else if matches!(y, Val::E(_)) {
        x = meant(x, a, cx)?;
    }
    for (sort, other) in [(&left, b), (&right, a)] {
        if let (Sort::Words(all), Some(w)) = (sort, literal(other, cx))
            && !all.iter().any(|x| x == w)
        {
            let near = closest(w, all.iter().map(String::as_str));
            return Err(Box::new(Diagnostic::error("E227", &other.at, format!("this can be {}, so it's never `{w}`", all.join(", "))).suggest(near)));
        }
    }
    let (s, t) = match (&x, &y) {
        // A setting that nobody gave is as good as empty.
        (Val::Unset, Val::S(s)) | (Val::S(s), Val::Unset) if s.is_empty() && matches!(op, Op::Eq | Op::Ne) => return Ok(*op == Op::Eq),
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
    let version = matches!(left, Sort::Version) || matches!(right, Sort::Version);
    if version
        && matches!(op, Op::Eq | Op::Ne)
        && let Some(o) = values::versions(s, t)
    {
        return Ok(o.is_eq() == (*op == Op::Eq));
    }
    if matches!(op, Op::Eq | Op::Ne) && (matches!(left, Sort::Type) || matches!(right, Sort::Type)) {
        return Ok((crate::checks::plain_type(s) == crate::checks::plain_type(t)) == (*op == Op::Eq));
    }
    // What's declared as text isn't weighed up as a number.
    let text = version || matches!(left, Sort::Text) || matches!(right, Sort::Text);
    if text && matches!(op, Op::Eq | Op::Ne) {
        return Ok((s == t) == (*op == Op::Eq));
    }
    if matches!(op, Op::Eq | Op::Ne) {
        return Ok(values::same(s, t).map_err(clash)? == (*op == Op::Eq));
    }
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
    /// The type of a column, which can be spelt more than one way.
    Type,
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
        Some(Val::C(..)) if name == "type" => Sort::Type,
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
const STATED: &[&str] = &[
    "label", "detail", "meta", "product", "tip", "icon", "owner", "domain", "layer", "tone", "unit", "formula", "means", "grain", "tag", "tags", "class", "columns", "entities",
    "inside", "parent",
];

/// Everything a rule can read from any element.
const FACTS: &[&str] = &[
    "name", "path", "label", "kind", "detail", "meta", "product", "tip", "icon", "owner", "domain", "layer", "tone", "status", "tags", "tag", "class", "unit", "formula", "means",
    "grain", "columns", "entities", "inside", "parent",
];
const COLUMN: &[&str] = &["name", "label", "path", "dataset", "type", "key", "unit", "means", "note", "entity", "null", "values", "balance", "watermark", "how", "class", "masks"];
const ENTITY: &[&str] = &["name", "label", "means", "owner", "domain", "key", "parent", "related", "tables"];

/// Whether a setting has something in it.
fn stated(v: &Val, name: &str, at: &Span, cx: Cx) -> Result<bool> {
    let known = match (v, cx.m) {
        (Val::E(i), Some(m)) if name == "status" => return Ok(m[*i].status.is_some()),
        (Val::E(_), _) => STATED.contains(&name) || relation_word(name).is_some(),
        (Val::C(..), _) => ["type", "class", "key", "unit", "means", "note", "entity", "null", "values", "balance", "watermark", "how", "masks"].contains(&name),
        (Val::N(_), _) => ["means", "owner", "domain", "key", "parent", "related", "tables"].contains(&name),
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
    match end_of(y.clone(), b, cx)? {
        Val::E(j) => Ok(all.contains(&j)),
        Val::S(kind) => Ok(all.iter().any(|j| m.is(*j, &kind))),
        _ => fail("E227", &b.at, format!("`{name}` needs an element or a kind after it")),
    }
}

/// What comes after a relation: an element, or the name of a kind.
fn end_of(y: Val, e: &Expr, cx: Cx) -> Result<Val> {
    let (Val::S(s), Some(m)) = (&y, cx.m) else { return Ok(y) };
    if m.kinds.get(s).is_some() {
        return Ok(y);
    }
    if let (Some(i), true) = (cx.links.and_then(|l| l.named(s)), bare(e, cx)) {
        return Ok(Val::E(i));
    }
    let near = cx.links.and_then(|l| l.near(m, s)).or_else(|| closest(s, m.kinds.names()));
    Err(Box::new(Diagnostic::error("E209", &e.at, format!("there's no kind or element called `{s}`")).suggest(near)))
}

fn leads(i: Id, name: &str, at: &Span, cx: Cx) -> Result<Vec<Id>> {
    let (Some(m), Some(links)) = (cx.m, cx.links) else {
        return fail("E228", at, format!("`{name}` follows connections, so it works only in patterns and rules, which run after everything is declared"));
    };
    let Some((r, inverse)) = relation_word(name) else { return Ok(vec![]) };
    links.reach(m, i, if inverse { r.inverse } else { r.name }, |n| cx.steps.part(n, at))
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
        ("lower" | "upper", [Val::Unset]) => return Ok(Val::Unset),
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
    for (i, s) in stmts.iter().enumerate() {
        if let Node::Let { name, value } = &s.node {
            let later = |w: &str| !vars.contains_key(w) && stmts[i + 1..].iter().any(|s| matches!(&s.node, Node::Let { name, .. } if name == w));
            if let Some(w) = words(value).into_iter().find(|w| later(w)) {
                bad.push(Diagnostic::error("E202", &s.at, format!("`{w}` gets its value further down, so move this line below it")));
                continue;
            }
            if vars.contains_key(name) {
                let old = stmts[..i].iter().find(|s| matches!(&s.node, Node::Let { name: n, .. } if n == name));
                let at = old.map_or(String::new(), |o| format!(", from {}", o.at));
                bad.push(Diagnostic::error("E206", &s.at, format!("`{name}` already has a value{at}")));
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

/// The bare names in a value.
fn words(e: &Expr) -> Vec<&str> {
    match &e.value {
        Value::Path(p) => vec![&p[0]],
        Value::List(l) | Value::Call(_, l) => l.iter().flat_map(words).collect(),
        Value::Record(r) => r.values().flat_map(words).collect(),
        _ => vec![],
    }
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
                "note" => some(&f.note),
                "entity" => some(&f.entity),
                "null" => some(&f.null),
                "values" => Val::texts(&f.values),
                "balance" => f.balance.into(),
                "watermark" => f.watermark.into(),
                "how" => some(&f.how),
                "class" => marks(&f.classes),
                "masks" => Val::texts(&f.masks),
                _ => {
                    return unknown("a column", name, at, COLUMN.iter().copied());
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
    let waits = cx.walls.is_some_and(|w| w.contains(&i)) && !matches!(name, "label" | "kind" | "detail");
    if cx.links.is_none() && (e.origin.is_generated() || waits) {
        // A later line could still change it, and order mustn't matter.
        return fail("E228", at, format!("`{}` was made by a module, so `{name}` can be read only in patterns and rules", e.path));
    }
    // Before everything is declared, nothing has been handed down yet. After
    // that, an element without an owner is one that was told to have none.
    let above = |of: fn(&Element) -> &str| {
        if cx.links.is_some() {
            return some(of(e));
        }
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
        _ => return unknown("an entity", name, at, ENTITY.iter().copied()),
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
