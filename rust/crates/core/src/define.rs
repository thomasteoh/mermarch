//! Statements that define something: kinds, modules, environments, views,
//! rules and the rest. Definitions are read before anything runs, so their
//! order never matters.

use crate::diag::{Diagnostic, Result, Severity, Span, fail};
use crate::eval::{Eval, join, path_part};
use crate::expr::{Env, Val, eval, flat};
use crate::kinds::{View, closest, near};
use crate::model::*;
use crate::syntax::{self, Arrow, Body, Column, Expr, Head, Node, Ref, Seg, Stmt, Value};
use crate::theme::{Change, folder, once};
use crate::types::{self, PropDef, SETTINGS};
use crate::values;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const DEEPEST: usize = 64;
const DEEPEST_INCLUDE: usize = 32;

/// What a module is given.
enum GivenType {
    Value(Box<PropDef>),
    List(Option<Expr>),
    Element,
    Elements,
}

struct Given {
    name: String,
    of: GivenType,
    at: Span,
}

pub(crate) struct Module {
    name: String,
    given: Vec<Given>,
    body: Body,
    dir: String,
    /// Uses itself, so it can't run.
    circular: bool,
    at: Span,
}

/// A module in use. It runs once everything written out is declared, so what
/// it's given can come later in the file.
pub(crate) struct Call {
    module: Arc<Module>,
    id: Id,
    given: BTreeMap<String, (Vec<Expr>, Span)>,
    scope: Id,
    env: Env,
    maker: Origin,
    deep: usize,
    at: Span,
}

pub(crate) struct Extending {
    target: Ref,
    body: Body,
    env: Env,
    dir: String,
    /// An environment may change what's already set.
    over: bool,
}

/// An environment's body.
pub(crate) struct Shared {
    body: Body,
    env: Env,
    dir: String,
}

/// Something that names elements, kept until they're all known.
pub(crate) struct Held {
    at: Span,
    scope: Id,
    env: Env,
    what: What,
}

pub(crate) enum What {
    From { field: usize, of: Vec<Expr> },
    Addresses { decision: usize, of: Vec<Expr> },
    View { name: String, label: Option<Expr>, body: Body, dir: String },
    Trace { name: String, label: Option<Expr>, body: Body },
    Waive { rule: String, on: Ref, body: Vec<Stmt> },
    Evidence { control: usize, of: Vec<Expr> },
    Moved { from: Ref, to: Ref },
    Along { of: Ref, up: bool },
    Why(Ref),
    Follow(String),
}

/// Calls `f` on every statement, however deep.
fn every<'a>(stmts: &'a [Stmt], f: &mut impl FnMut(&'a Stmt)) {
    for s in stmts {
        f(s);
        match &s.node {
            Node::Decl { body, .. } | Node::Extend { body, .. } | Node::Make(body) => every(body, f),
            Node::For { body, .. } => every(body, f),
            Node::If { arms, other } => {
                arms.iter().for_each(|a| every(&a.1, f));
                every(other, f);
            }
            _ => {}
        }
    }
}

/// A written value as the name it could be.
fn as_ref(e: &Expr) -> Option<Ref> {
    let seg = |s: &str| Seg { name: Expr { at: e.at.clone(), value: Value::Str(vec![syntax::Part::Text(s.into())]) }, index: vec![] };
    let segs = match &e.value {
        Value::Named(r) => return Some(r.clone()),
        Value::Path(p) => p.iter().map(|s| seg(s)).collect(),
        Value::Str(_) => vec![Seg { name: e.clone(), index: vec![] }],
        _ => return None,
    };
    Some(Ref { at: e.at.clone(), segs })
}

/// A property nobody declared, so it's kept as text.
fn free(v: &Val, e: &Expr, ev: &Eval) -> Result<PropValue> {
    let env = Env::default();
    Ok(PropValue::Text(crate::expr::show(v, e, ev.cx(&env))?.replace('\n', " ")))
}

impl Eval<'_> {
    /// Reads the kinds and modules of a file and everything it includes.
    pub fn hoist(&mut self, stmts: &[Stmt], dir: &str, deep: usize) {
        let (env, mut bad) = (Env::default(), Vec::new());
        for s in stmts {
            match &s.node {
                // `every column` goes through the columns of every dataset.
                Node::Kind { name, .. } if name == "column" => {
                    self.defined.insert(s.at.clone());
                    bad.push(Diagnostic::error("E601", &s.at, "`column` already means the columns of a dataset, so a kind needs another name"));
                }
                Node::Kind { name, parent, body } => {
                    let k = types::define(name, parent.as_deref(), body, &s.at, self.cx(&env), &mut bad);
                    self.fresh.push(k);
                    self.defined.insert(s.at.clone());
                }
                Node::Type(c) => {
                    self.defined.insert(s.at.clone());
                    let r = self.column_type(c, &s.at);
                    self.note(r);
                }
                Node::Block { head: Head::Module, name, body, .. } => {
                    self.defined.insert(s.at.clone());
                    let r = self.module(name, body, &s.at, dir);
                    self.note(r);
                }
                Node::Include { path } => {
                    if let Some(full) = join(dir, path)
                        && !self.hoisted.contains_key(&full)
                    {
                        self.fetch(&full, true, deep + 1);
                    }
                }
                _ => {}
            }
        }
        self.bad.extend(bad);
    }

    /// Reads a file that's included, if it's there.
    pub fn fetch(&mut self, full: &str, top: bool, deep: usize) {
        let Some(src) = self.loader.load(full) else { return };
        let (stmts, bad) = syntax::parse(full, &src);
        self.bad.extend(bad);
        // A file that's too deep counts as empty, so what it includes is never read.
        let stmts: Body = if deep > DEEPEST_INCLUDE { Body::default() } else { stmts.into() };
        self.hoisted.insert(full.into(), stmts.clone());
        if deep > DEEPEST_INCLUDE {
            let at = Span { file: full.into(), line: 1, col: 1, len: 0 };
            self.bad.push(Diagnostic::error("E110", &at, format!("this file is included through more than {DEEPEST_INCLUDE} others")));
        } else if top {
            self.hoist(&stmts, folder(full), deep);
        }
    }

    fn column_type(&mut self, c: &syntax::Column, at: &Span) -> Result<()> {
        let name = flat(&c.name, self.cx(&Env::default()))?;
        if let Some((_, old)) = self.types.get(&name) {
            return fail("E208", at, format!("the type `{name}` is already defined at {old}"));
        }
        if c.key {
            return fail("E214", at, "a type can't be a key, so write `key` on the column");
        }
        if let Some(s) = c.body.iter().find(|s| matches!(&s.node, Node::Set { name, .. } if name == "from")) {
            return fail("E214", &s.at, "`from` belongs on a column, not on a type");
        }
        self.types.insert(name, (c.clone(), at.clone()));
        Ok(())
    }

    /// A column with what its type says filled in. The column's own words win.
    pub fn typed(&self, c: &syntax::Column, at: &Span, env: &Env) -> Result<syntax::Column> {
        let (mut c, mut seen) = (c.clone(), vec![]);
        while c.inside.is_empty()
            && let Some((t, _)) = self.types.get(&c.word)
        {
            if seen.contains(&c.word) {
                return fail("E601", at, format!("the type `{}` is built on itself", c.word));
            }
            seen.push(std::mem::replace(&mut c.word, t.word.clone()));
            (c.kind, c.inside) = (t.kind.clone(), t.inside.clone());
            c.entity = c.entity.or_else(|| t.entity.clone());
            let own: Vec<&str> = c.body.iter().filter_map(|s| if let Node::Set { name, .. } = &s.node { Some(name.as_str()) } else { None }).collect();
            let mut more: Vec<Stmt> = Vec::new();
            for s in &t.body {
                match &s.node {
                    // Classes add up, unless the column says one stops here.
                    Node::Set { name, args, body: None } if name == "class" || name == "masks" => {
                        let mut said = Vec::new();
                        for s in &c.body {
                            if let Node::Set { name, args, .. } = &s.node
                                && (name == "class" || name == "masks")
                            {
                                said.extend(args.iter().filter_map(|a| flat(a, self.cx(env)).ok()));
                            }
                        }
                        let args: Vec<Expr> = args.iter().filter(|a| flat(a, self.cx(env)).map_or(true, |v| !said.contains(&v))).cloned().collect();
                        if !args.is_empty() {
                            more.push(Stmt { at: s.at.clone(), node: Node::Set { name: name.clone(), args, body: None } });
                        }
                    }
                    Node::Set { name, .. } if own.contains(&name.as_str()) => {}
                    _ => more.push(s.clone()),
                }
            }
            c.body.extend(more);
        }
        Ok(c)
    }

    /// Reads a type as if a column used it, so a mistake shows even when no
    /// column does.
    fn check_type(&mut self, c: &Column, at: &Span, env: &Env) -> Result<()> {
        if let Some((s, _)) = c.body.iter().find_map(|s| if let Node::Set { name, .. } = &s.node { (name == "key").then_some((s, name)) } else { None }) {
            return fail("E214", &s.at, "a type can't be a key, so write `key` on the column");
        }
        let c = self.typed(c, at, env)?;
        let name = flat(&c.name, self.cx(env))?;
        let f = self.column(&c, name, &c.body, env, at)?;
        self.spare.push(f);
        Ok(())
    }

    /// Takes back where a column comes from, when an environment says anew.
    pub fn unhold(&mut self, i: Id, k: usize) {
        self.held.retain(|h| h.scope != i || !matches!(h.what, What::From { field, .. } if field == k));
    }

    fn module(&mut self, name: &str, body: &Body, at: &Span, dir: &str) -> Result<()> {
        if let Some(old) = self.modules.get(name) {
            return fail("E208", at, format!("the module `{name}` is already defined at {}", old.at));
        }
        let mut given: Vec<Given> = Vec::new();
        for s in body.iter() {
            if let Node::Given(f) = &s.node {
                let g = self.given(f, &s.at)?;
                if SETTINGS.contains(&g.name.as_str()) {
                    return fail("E225", &s.at, format!("`{}` already has a meaning on every element, so what's given needs another name", g.name));
                }
                if given.iter().any(|o| o.name == g.name) {
                    return fail("E208", &s.at, format!("the module `{name}` is already given `{}`", g.name));
                }
                if given.len() >= 1000 {
                    return fail("E225", &s.at, format!("the module `{name}` is given more than 1000 things"));
                }
                given.push(g);
            }
        }
        let mut bad = None;
        every(body, &mut |s| {
            if matches!(s.node, Node::Given(_)) && !body.iter().any(|b| b.at == s.at) {
                bad.get_or_insert(s.at.clone());
            }
        });
        if let Some(at) = bad {
            return fail("E213", &at, "`given` belongs at the top of a module, outside loops and tests");
        }
        let m = Module { name: name.into(), given, body: body.clone(), dir: dir.into(), circular: false, at: at.clone() };
        self.modules.insert(name.into(), m.into());
        Ok(())
    }

    fn given(&self, f: &Column, at: &Span) -> Result<Given> {
        let env = Env::default();
        let cx = self.cx(&env);
        let name = flat(&f.name, cx)?;
        let of = match f.word.as_str() {
            "list" => {
                let default = match &f.body[..] {
                    [] => None,
                    [Stmt { node: Node::Set { name, args, body: None }, .. }] if name == "default" && args.len() == 1 => Some(args[0].clone()),
                    _ => return fail("E225", at, format!("a list can only set `default`, such as `given {name}: list {{ default [\"a\", \"b\"] }}`")),
                };
                GivenType::List(default)
            }
            "element" | "elements" if !f.body.is_empty() => return fail("E225", at, format!("`{name}` is an element, so it has no settings here")),
            "element" => GivenType::Element,
            "elements" => GivenType::Elements,
            _ => GivenType::Value(Box::new(types::property(f, at, cx).map_err(|mut e| {
                if e.message.starts_with("a property can be") {
                    e.message = format!("a module can be given list, element, elements, text, number, yes_no, duration, size, date and one_of, not `{}`", f.word);
                }
                e
            })?)),
        };
        Ok(Given { name, of, at: at.clone() })
    }

    /// Adds the kinds found so far, and finds modules that use themselves.
    pub fn settle_kinds(&mut self) {
        let fresh = std::mem::take(&mut self.fresh);
        self.m.kinds.add(fresh, &mut self.bad);
        let mut uses: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (name, m) in &self.modules {
            let mut seen = BTreeSet::new();
            every(&m.body, &mut |s| {
                if let Node::Decl { kind, .. } = &s.node
                    && self.modules.contains_key(kind)
                {
                    seen.insert(kind.as_str());
                }
            });
            uses.insert(name, seen.into_iter().collect());
        }
        // Takes away modules whose own modules are all fine, until only the
        // circles, and what leads to them, are left.
        let mut users: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut left: BTreeMap<&str, usize> = BTreeMap::new();
        for (name, used) in &uses {
            left.insert(name, used.len());
            used.iter().for_each(|u| users.entry(u).or_default().push(name));
        }
        let mut fine: Vec<&str> = left.iter().filter(|l| *l.1 == 0).map(|l| *l.0).collect();
        while let Some(n) = fine.pop() {
            left.remove(n);
            for u in users.get(n).into_iter().flatten() {
                if let Some(c) = left.get_mut(u) {
                    *c -= 1;
                    if *c == 0 {
                        fine.push(u);
                    }
                }
            }
        }
        let bad: Vec<(String, String)> = left.keys().map(|n| (n.to_string(), uses[n].iter().find(|u| left.contains_key(**u)).map_or(n.to_string(), |u| u.to_string()))).collect();
        for (name, k) in &self.modules {
            if self.m.kinds.get(name).is_some() {
                self.bad.push(Diagnostic::error("E208", &k.at, format!("`{name}` is a kind, so a module needs another name")));
            }
        }
        for (name, through) in bad {
            let Some(m) = self.modules.get_mut(&name) else { continue };
            if m.circular {
                continue;
            }
            let why = if name == through { String::new() } else { format!(", through `{through}`") };
            self.bad.push(Diagnostic::error("E224", &m.at, format!("the module `{name}` uses itself{why}, so it would never finish")));
            let old = m.as_ref();
            *m = Arc::new(Module { name: old.name.clone(), given: vec![], body: Body::default(), dir: String::new(), circular: true, at: old.at.clone() });
        }
    }

    /// Uses a module like a kind. Its settings are what it's given, or belong
    /// to the group that holds what it makes.
    #[allow(clippy::too_many_arguments)]
    pub fn call(&mut self, module: Arc<Module>, id: Id, body: &[Stmt], scope: Id, env: &Env, dir: &str, at: &Span) -> Result<()> {
        if module.circular {
            return Ok(());
        }
        if self.deep >= DEEPEST {
            return fail("E110", at, format!("modules are nested more than {DEEPEST} deep"));
        }
        let mut given = BTreeMap::new();
        for s in body {
            let Node::Set { name, args, body: None } = &s.node else {
                let r = match &s.node {
                    Node::Set { .. } => self.stmt(s, id, env, dir),
                    _ => fail("E225", &s.at, format!("`{}` takes settings here. To add elements, put them in the module or use `extend`", module.name)),
                };
                self.note(r);
                continue;
            };
            if !module.given.iter().any(|g| g.name == *name) {
                let known = SETTINGS.contains(&name.as_str()) || self.m.kinds.prop("group", name).is_some();
                let r = if known {
                    self.stmt(s, id, env, dir)
                } else {
                    let near = closest(name, module.given.iter().map(|g| g.name.as_str()));
                    Err(Box::new(Diagnostic::error("E216", &s.at, format!("the module `{}` isn't given `{name}`", module.name)).suggest(near)))
                };
                self.note(r);
                continue;
            }
            if given.insert(name.clone(), (args.clone(), s.at.clone())).is_some() {
                self.bad.push(Diagnostic::error("E225", &s.at, format!("`{name}` is given twice")));
            }
        }
        self.walls.insert(id);
        self.calls.push_back(Call { module, id, given, scope, env: env.clone(), maker: self.maker.clone(), deep: self.deep + 1, at: at.clone() });
        Ok(())
    }

    fn run_call(&mut self, c: Call) -> Result<()> {
        let mut vars = self.shared_env(&c.module).unwrap_or_default();
        self.maker = c.maker.clone();
        let mut missing = false;
        for g in &c.module.given {
            let v = match self.value(g, &c) {
                Ok(Some(v)) => v,
                Ok(None) => {
                    missing = true;
                    self.bad.push(Diagnostic::error("E225", &c.at, format!("`{}` needs `{}`, set in its braces", c.module.name, g.name)));
                    continue;
                }
                Err(e) => {
                    missing = true;
                    self.note(Err(e));
                    continue;
                }
            };
            if Arc::make_mut(&mut vars).insert(g.name.clone(), v).is_some() {
                return fail("E206", &g.at, format!("`{}` already has a value outside the module", g.name));
            }
        }
        if missing {
            return Ok(());
        }
        self.maker = Origin::Generated { from: c.module.name.clone(), at: c.at.clone(), decision: c.maker.decision().map(String::from) };
        self.deep = c.deep;
        self.run(&c.module.body.clone(), c.id, &vars, &c.module.dir);
        self.deep = 0;
        Ok(())
    }

    /// The `let` lines above a module, kept when its line ran.
    fn shared_env(&self, m: &Module) -> Option<Env> {
        self.shared.get(&format!("module {}", m.name)).map(|s| s.env.clone())
    }

    /// What a call gives for one of the module's names.
    fn value(&mut self, g: &Given, c: &Call) -> Result<Option<Val>> {
        let got = c.given.get(&g.name);
        let one = |(args, at): &(Vec<Expr>, Span)| match &args[..] {
            [e] => Ok((e.clone(), at.clone())),
            _ => {
                fail("E214", at, format!("`{}` takes one value{}", g.name, if matches!(g.of, GivenType::List(_) | GivenType::Elements) { ", so put a list in `[ ]`" } else { "" }))
            }
        };
        Ok(Some(match &g.of {
            GivenType::Value(p) => match got {
                Some(v) => {
                    let (e, at) = one(v)?;
                    let v = flat(&e, self.cx(&c.env))?;
                    crate::expr::prop(&p.read(&v, &at, &self.steps)?)
                }
                None => match &p.default {
                    Some(v) => crate::expr::prop(v),
                    None => return Ok(None),
                },
            },
            GivenType::List(default) => {
                // A default can use what's above the module, not where it's called.
                let (e, at, env) = match (got, default) {
                    (Some(v), _) => {
                        let (e, at) = one(v)?;
                        (e, at, c.env.clone())
                    }
                    (None, Some(d)) => (d.clone(), g.at.clone(), self.shared_env(&c.module).unwrap_or_default()),
                    (None, None) => return Ok(None),
                };
                match eval(&e, self.cx(&env))? {
                    v @ Val::L(..) => v,
                    _ => return fail("E225", &at, format!("`{}` needs a list, such as `{} [\"a\", \"b\"]`", g.name, g.name)),
                }
            }
            GivenType::Element => match got {
                Some(v) => self.element(&one(v)?.0, c.scope, &c.env)?,
                None => return Ok(None),
            },
            GivenType::Elements => {
                let Some(v) = got else { return Ok(None) };
                let (e, at) = one(v)?;
                match &e.value {
                    Value::List(l) => Val::list(l.iter().map(|e| self.element(e, c.scope, &c.env)).collect::<Result<_>>()?),
                    _ => match eval(&e, self.cx(&c.env))? {
                        Val::L(l, _) => Val::list(l.iter().map(|v| self.held_element(v, &at, c)).collect::<Result<_>>()?),
                        _ => return fail("E225", &at, format!("`{}` needs a list of elements, such as `{} [web, api]`", g.name, g.name)),
                    },
                }
            }
        }))
    }

    /// An element from a list that a variable holds, which can be its name.
    fn held_element(&mut self, v: &Val, at: &Span, c: &Call) -> Result<Val> {
        let env = Env::from(BTreeMap::from([("it".to_string(), v.clone())]));
        match v {
            Val::E(_) => Ok(v.clone()),
            Val::S(_) => self.element(&Expr { at: at.clone(), value: Value::Path(vec!["it".into()]) }, c.scope, &env),
            _ => fail("E225", at, format!("this needs the names of elements, and it has {}", v.what())),
        }
    }

    fn element(&mut self, e: &Expr, scope: Id, env: &Env) -> Result<Val> {
        let Some(r) = as_ref(e) else { return fail("E225", &e.at, "this needs the name of an element") };
        Ok(Val::E(self.resolve(&r, scope, env, false)?))
    }

    /// Adds the changes of the environment that was asked for.
    pub fn environment(&mut self, file: &str) {
        // Asked for on the command line, so no line of the file is to blame.
        let start = Span { file: file.into(), ..Span::default() };
        let mut wanted = self.wanted.take();
        if let Some(name) = &self.options.view {
            let held = self.held.iter().find_map(|h| match &h.what {
                What::View { name: n, body, .. } if n == name => Some((body.clone(), h.env.clone())),
                _ => None,
            });
            if let Some((body, env)) = held
                && let Some(u) = self.used(&body, &env)
            {
                wanted = Some(u);
            }
        }
        if let Some(e) = &self.options.env {
            wanted = Some((e.clone(), start));
        }
        let Some((name, at)) = wanted else { return };
        let Some(s) = self.shared.remove(&format!("environment {name}")) else {
            let near = closest(&name, self.m.environments.iter().map(|e| e.name.as_str()));
            self.bad.push(Diagnostic::error("E217", &at, format!("there's no environment called `{name}`")).suggest(near));
            return;
        };
        self.m.env = Some(name);
        self.within = true;
        self.run(&s.body, ROOT, &s.env, &s.dir);
        self.within = false;
    }

    /// The environment a view's `use` names.
    fn used(&mut self, body: &[Stmt], env: &Env) -> Option<(String, Span)> {
        let (at, e) = body.iter().find_map(|s| match &s.node {
            Node::Set { name, args, body: None } if name == "use" && args.len() == 1 => Some((&s.at, &args[0])),
            _ => None,
        })?;
        Some((flat(e, self.cx(env)).ok()?, at.clone()))
    }

    /// Runs modules and `extend` blocks until there are none left. Elements
    /// that are written out are extended before any module can read them.
    pub fn grow(&mut self) {
        loop {
            loop {
                let (mut left, mut some) = (Vec::new(), false);
                for x in std::mem::take(&mut self.extends) {
                    if !self.spend(1, &x.target.at) {
                        return;
                    }
                    match self.follow(&x.target, ROOT, &x.env) {
                        Ok((names, Some((id, used)))) if used == names.len() => {
                            some = true;
                            self.adding = Some(x.over);
                            self.swapped.clear();
                            self.run(&x.body, id, &x.env, &x.dir);
                            self.adding = None;
                        }
                        Ok(_) => left.push(x),
                        Err(e) => self.note(Err(e)),
                    }
                }
                self.extends = left;
                if !some {
                    break;
                }
            }
            if self.calls.is_empty() {
                break;
            }
            while let Some(c) = self.calls.pop_front() {
                if self.steps.over() {
                    self.calls.clear();
                    return;
                }
                let r = self.run_call(c);
                self.maker = Origin::Declared;
                self.note(r);
            }
        }
        for x in std::mem::take(&mut self.extends) {
            let r = self.resolve(&x.target, ROOT, &x.env, false).map(drop);
            self.note(r);
        }
    }

    /// Whether an environment that isn't in use would declare this.
    pub fn elsewhere(&self, name: &str) -> bool {
        let mut found = false;
        let text = |e: &Expr| matches!(&e.value, Value::Str(p) if matches!(&p[..], [syntax::Part::Text(t)] if t == name));
        for (_, s) in self.shared.iter().filter(|s| s.0.starts_with("environment ")) {
            every(&s.body, &mut |s| found |= matches!(&s.node, Node::Decl { name, .. } if text(&name.name)));
        }
        found
    }

    pub fn is_gone(&self, i: Id) -> bool {
        self.gone.get(i.0 as usize).is_some_and(|g| *g)
    }
    pub fn left_out<T>(&mut self, i: Id, at: &Span) -> Result<T> {
        self.absent = true;
        fail("E217", at, format!("the environment `{}` leaves out `{}`", self.m.env.as_deref().unwrap_or_default(), self.m[i].path))
    }

    /// Takes out what the environment is `without`. Their names still
    /// resolve, so a view that lists one can quietly do without it.
    pub fn remove(&mut self) {
        let mut out = Vec::new();
        for (r, env) in std::mem::take(&mut self.without) {
            match self.resolve(&r, ROOT, &env, false) {
                Ok(i) => out.push(i),
                Err(e) => self.note(Err(e)),
            }
        }
        if out.is_empty() {
            return;
        }
        self.gone.resize(self.m.elements.len(), false);
        for i in out {
            if std::mem::replace(&mut self.gone[i.0 as usize], true) {
                continue;
            }
            for c in self.m.walk(i) {
                self.gone[c.0 as usize] = true;
            }
        }
        let gone = &self.gone;
        let stays = |i: &Id| !gone[i.0 as usize];
        self.m.elements.iter_mut().for_each(|e| e.children.retain(stays));
        self.m.edges.retain(|e| stays(&e.from) && stays(&e.to));
        self.m.rules.iter_mut().for_each(|r| r.members.retain(stays));
        // `ruled` counts by position, so an emptied rule keeps its place.
        self.m.rules.iter_mut().filter(|r| r.members.len() < 2).for_each(|r| r.members.clear());
    }

    /// Fills in defaults, and reports what a kind needs and nobody gave.
    pub fn properties(&mut self) {
        let mut done: BTreeMap<String, Vec<PropDef>> = BTreeMap::new();
        for i in std::mem::replace(&mut self.settled, self.m.elements.len())..self.m.elements.len() {
            let id = Id(i as u32);
            if self.is_gone(id) {
                continue;
            }
            let kinds = &self.m.kinds;
            let e = &self.m.elements[i];
            let defs = done.entry(e.kind.clone()).or_insert_with(|| kinds.props(&e.kind).into_iter().filter(|p| p.needed || p.default.is_some()).cloned().collect());
            if let Err(e) = self.steps.spend(2 * defs.len(), &e.at) {
                return self.note(Err(e));
            }
            let (icon, product) = (kinds.icon(&e.kind).to_string(), kinds.product(&e.kind).to_string());
            let mut bad = Vec::new();
            let e = &mut self.m.elements[i];
            let blank = |p: &Prop| matches!(&p.value, PropValue::Text(t) if t.trim().is_empty());
            for d in defs.iter().filter(|d| e.props.get(&d.name).is_none_or(|p| d.default.is_none() && blank(p))).collect::<Vec<_>>() {
                match &d.default {
                    Some(v) => drop(e.props.insert(d.name.clone(), Prop { value: v.clone(), default: true, at: d.at.clone() })),
                    None => bad.push(Diagnostic::error("E603", &e.at, format!("`{}` needs `{}`, because its kind `{}` does", e.path, d.name, e.kind))),
                }
            }
            if e.icon.is_empty() {
                e.icon = icon;
            }
            if e.product.is_empty() {
                e.product = product;
            }
            self.bad.extend(bad);
        }
    }

    /// Whether a setting is a property of the element's kind, or free on a box.
    pub fn property(&mut self, at: &Span, name: &str, args: &[Expr], block: bool, n: Id, env: &Env) -> Result<bool> {
        if self.m.is(n, "decision") && matches!(name, "addresses" | "choose" | "over" | "because") {
            return self.decision(at, name, args, block, n, env).map(|()| true);
        }
        let kind = &self.m[n].kind;
        let def = self.m.kinds.prop(kind, name).cloned();
        if def.is_none() && (kind != "box" || SETTINGS.contains(&name) || crate::eval::TOP.contains(&name) || matches!(name, "head" | "tail")) {
            return Ok(false);
        }
        if block || args.is_empty() || (def.is_some() && args.len() > 1) {
            return fail("E214", at, format!("`{name}` takes one value"));
        }
        if self.adding != Some(true) {
            self.unsaid(name, at, n)?;
        }
        let mut vals = Vec::new();
        for a in args {
            self.note_dotted(a, n, env);
            vals.push(match (&def, eval(a, self.cx(env))?) {
                (None, Val::L(l, _)) => PropValue::List(l.iter().map(|v| free(v, a, self)).collect::<Result<_>>()?),
                (None, v) => free(&v, a, self)?,
                (Some(d), v) => d.read(&crate::expr::show(&v, a, self.cx(env))?.replace('\n', " "), at, &self.steps)?,
            });
        }
        // Text is charged by size, because a loop can copy it many times.
        let size = |v: &PropValue| if let PropValue::Text(s) = v { s.len() } else { 0 };
        let total: usize = vals.iter().map(|v| if let PropValue::List(l) = v { l.iter().map(size).sum() } else { size(v) }).sum();
        self.spend(1 + total / 100, at);
        let value = if vals.len() == 1 { vals.remove(0) } else { PropValue::List(vals) };
        self.say(name, at, n);
        self.m[n].props.insert(name.into(), Prop { value, default: false, at: at.clone() });
        Ok(true)
    }

    fn decision(&mut self, at: &Span, name: &str, args: &[Expr], block: bool, n: Id, env: &Env) -> Result<()> {
        if block || args.is_empty() {
            return fail("E214", at, format!("`{name}` takes a value, not a block"));
        }
        // Settings of one decision arrive together, so it's nearly always last.
        let i = self.m.decisions.iter().rposition(|d| d.element == n).unwrap_or_else(|| {
            let (id, at) = (self.m[n].path.clone(), self.m[n].at.clone());
            self.m.decisions.push(Decision { element: n, id, addresses: vec![], choose: vec![], over: vec![], because: String::new(), lost: 0, at });
            self.m.decisions.len() - 1
        });
        if name == "addresses" {
            self.hold_in(at, n, env, What::Addresses { decision: i, of: args.to_vec() });
            return Ok(());
        }
        let v: Vec<String> = args.iter().map(|a| flat(a, self.cx(env))).collect::<Result<_>>()?;
        if name == "because" {
            if v.len() > 1 {
                return fail("E214", at, "`because` takes one value, put it in quotes");
            }
            if self.adding != Some(true) {
                self.unsaid(name, at, n)?;
            }
            self.say(name, at, n);
            self.m.decisions[i].because = v.concat();
            return Ok(());
        }
        // An environment decides again, so its choice takes the place of the
        // shared one. Anywhere else a list only grows.
        let fresh = self.adding == Some(true) && self.swapped.insert((n, name.into()));
        // Words in quotes needn't be a pattern, even when there's only one.
        let quoted = args.iter().zip(&v).filter(|(a, _)| matches!(a.value, Value::Str(_))).map(|(_, v)| v.clone());
        self.quoted.extend(quoted);
        let d = &mut self.m.decisions[i];
        let list = if name == "choose" { &mut d.choose } else { &mut d.over };
        if fresh {
            list.clear();
        }
        list.extend(v);
        Ok(())
    }

    pub fn hold(&mut self, at: &Span, env: &Env, what: What) {
        self.hold_in(at, ROOT, env, what);
    }
    pub fn hold_in(&mut self, at: &Span, scope: Id, env: &Env, what: What) {
        let h = Held { at: at.clone(), scope, env: env.clone(), what };
        // A view runs once everything is known, so there's nothing to wait for.
        if self.viewing {
            let r = self.meet(h);
            self.note(r);
        } else {
            self.held.push(h);
        }
    }

    /// Statements that only define something.
    pub fn definition(&mut self, s: &Stmt, scope: Id, env: &Env, dir: &str) -> Result<()> {
        let at = &s.at;
        if let Node::Given(_) = &s.node {
            return if self.walls.contains(&scope) && !self.maker.is_declared() { Ok(()) } else { fail("E213", at, "`given` belongs at the top of a module") };
        }
        let word = match &s.node {
            Node::Kind { .. } => "kind",
            Node::Type(_) => "type",
            Node::Block { head, .. } => head.word(),
            Node::Extend { .. } => "extend",
            Node::Without { .. } => "without",
            Node::Moved { .. } => "moved",
            Node::Waive { .. } => "waive",
            Node::Along { .. } => "trace",
            Node::Why { .. } => "why",
            Node::Needs(_) => return fail("E213", at, "`needs` belongs in a rule"),
            _ => return fail("E213", at, "`make` belongs in a pattern"),
        };
        if scope != ROOT || !self.maker.is_declared() {
            return fail("E213", at, format!("`{word}` belongs at the top level"));
        }
        if self.within && !matches!(s.node, Node::Extend { .. } | Node::Without { .. }) {
            return fail("E213", at, format!("`{word}` belongs outside the environment"));
        }
        match &s.node {
            Node::Kind { .. } | Node::Type(_) | Node::Block { head: Head::Module, .. } if !self.defined.contains(at) => {
                return fail("E213", at, format!("`{word}` belongs at the top level, outside loops and tests"));
            }
            Node::Kind { .. } => {}
            Node::Type(c) => return self.check_type(c, at, env),
            Node::Block { head, name, label, body } => return self.block(*head, name, label.as_ref(), body, at, env, dir),
            Node::Extend { target, body } => self.extends.push(Extending { target: target.clone(), body: body.clone(), env: env.clone(), dir: dir.into(), over: self.within }),
            Node::Without { refs } if self.within => self.without.extend(refs.iter().map(|r| (r.clone(), env.clone()))),
            Node::Without { .. } => return fail("E213", at, "`without` belongs in an environment"),
            Node::Moved { from, to } => self.hold(at, env, What::Moved { from: from.clone(), to: to.clone() }),
            Node::Waive { rule, on, body } => self.hold(at, env, What::Waive { rule: rule.clone(), on: on.clone(), body: body.clone() }),
            Node::Along { of, up } => self.hold(at, env, What::Along { of: of.clone(), up: *up }),
            Node::Why { of } => self.hold(at, env, What::Why(of.clone())),
            _ => {}
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn block(&mut self, head: Head, name: &str, label: Option<&Expr>, body: &Body, at: &Span, env: &Env, dir: &str) -> Result<()> {
        if head != Head::Module {
            self.define(head.word(), name, at)?;
        }
        let words = |ev: &Self| label.map(|e| flat(e, ev.cx(env))).transpose().map(|l| l.unwrap_or_else(|| name.into()));
        match head {
            Head::Module | Head::Environment => {
                if head == Head::Environment {
                    let label = words(self)?;
                    self.m.environments.push(Environment { name: name.into(), label, at: at.clone() });
                }
                self.shared.insert(format!("{} {name}", head.word()), Shared { body: body.clone(), env: env.clone(), dir: dir.into() });
            }
            Head::View => self.hold(at, env, What::View { name: name.into(), label: label.cloned(), body: body.clone(), dir: dir.into() }),
            Head::Trace => self.hold(at, env, What::Trace { name: name.into(), label: label.cloned(), body: body.clone() }),
            Head::Rule | Head::Pattern => {
                let label = words(self)?;
                self.query(head, name, label, body, at, env)?;
            }
        }
        Ok(())
    }

    /// Keeps a rule or pattern for the stage that runs it.
    fn query(&mut self, head: Head, name: &str, label: String, body: &[Stmt], at: &Span, env: &Env) -> Result<()> {
        let rule = head == Head::Rule;
        let holds = if rule { "a rule holds `for`, `needs`, `says` and `severity`" } else { "a pattern holds `for`, `cost`, `downside` and `make`" };
        let (mut each, mut needs, mut says, mut make): (Vec<Each>, _, _, _) = (Vec::new(), Vec::new(), None, None);
        once(body, |name, _| Some(name.into()))?;
        let (mut cost, mut downside, mut severity) = (String::new(), String::new(), Severity::Error);
        for s in body {
            match &s.node {
                Node::Each { var, list, cond } => {
                    if env.contains_key(var) || each.iter().any(|e| e.var == *var) {
                        return fail("E206", &s.at, format!("`{var}` already has a value"));
                    }
                    each.push(Each { var: var.clone(), list: list.clone(), cond: cond.clone(), at: s.at.clone() });
                }
                Node::Needs(e) if rule => needs.push(e.clone()),
                Node::Make(b) if !rule && make.is_none() => make = Some(b.clone()),
                Node::Set { name, args, body: None } if args.len() == 1 => match (name.as_str(), rule) {
                    ("says", true) => says = Some(args[0].clone()),
                    ("severity", true) => {
                        let v = flat(&args[0], self.cx(env))?;
                        let got = [("error", Severity::Error), ("warning", Severity::Warning)].into_iter().find(|s| s.0 == v).map(|s| s.1);
                        severity = crate::eval::one_of(name, &v, &s.at, got, &["error", "warning"])?;
                    }
                    ("cost", false) => cost = flat(&args[0], self.cx(env))?,
                    ("downside", false) => downside = flat(&args[0], self.cx(env))?,
                    _ => return fail("E214", &s.at, holds),
                },
                _ => return fail("E214", &s.at, holds),
            }
        }
        if each.is_empty() {
            return fail("E214", at, format!("the {} `{name}` needs a `for` line, such as `for d in every dataset`", head.word()));
        }
        let (name, vars, at) = (name.to_string(), Vars(env.clone()), at.clone());
        if rule {
            self.m.checks.push(RuleDef { name, label, severity, each, needs, says, vars, at });
        } else {
            let Some(make) = make else { return fail("E214", &at, format!("the pattern `{name}` needs a `make` block")) };
            self.m.patterns.push(PatternDef { name, label, each, cost, downside, make, vars, at });
        }
        Ok(())
    }

    /// `control name "Label" { framework, clause, evidence }`
    pub fn control(&mut self, at: &Span, v: Vec<String>, body: &[Stmt], env: &Env) -> Result<()> {
        if v.is_empty() || v.len() > 2 {
            return fail("E214", at, "write `control name \"Label\" { ... }`");
        }
        let (evidence, rest): (Vec<Stmt>, Vec<Stmt>) = body.iter().cloned().partition(|s| matches!(&s.node, Node::Set { name, .. } if name == "evidence"));
        let mut got = self.settings(&rest, env, "a control", &["framework", "clause", "owner", "evidence"], &[])?;
        let mut take = |k: &str| got.remove(k).map(|x| x.1.concat()).unwrap_or_default();
        self.define("control", &v[0], at)?;
        let label = v.last().cloned().unwrap_or_default();
        let c = Control { name: v[0].clone(), label, framework: take("framework"), clause: take("clause"), owner: take("owner"), evidence: vec![], at: at.clone() };
        self.m.controls.push(c);
        for s in evidence {
            let Node::Set { args, body: None, .. } = s.node else { return fail("E214", &s.at, "`evidence` takes the names of rules and elements") };
            self.hold(&s.at, env, What::Evidence { control: self.m.controls.len() - 1, of: args });
        }
        Ok(())
    }

    /// An element, or a column when the last name is one.
    fn target(&mut self, r: &Ref, scope: Id, env: &Env) -> Result<Target> {
        if let [one] = &r.segs[..]
            && one.index.is_empty()
            && let Some(Val::C(i, k)) = env.get(&crate::expr::text(&one.name, self.cx(env))?)
        {
            return Ok(Target { element: *i, column: self.m[*i].fields.get(*k).map(|f| f.name.clone()), path: crate::expr::column_path(&self.m, *i, *k) });
        }
        let (names, found) = self.follow(r, scope, env)?;
        if let Some((n, used)) = found
            && used + 1 == names.len()
            && r.segs.last().is_some_and(|s| s.index.is_empty())
        {
            if let Some(f) = self.m[n].field(&names[used]) {
                return Ok(Target { element: n, column: Some(f.name.clone()), path: format!("{}.{}", self.m[n].path, path_part(&f.name)) });
            }
            if !self.m[n].fields.is_empty() {
                let (e, name) = (&self.m[n], &names[used]);
                let all = e.fields.iter().map(|f| f.name.as_str());
                let near = near(&mut self.hunts, name, e.fields.len(), all);
                return Err(Box::new(Diagnostic::error("E701", &r.at, format!("`{}` has no column called `{name}`", e.path)).suggest(near)));
            }
        }
        let element = self.resolve(r, scope, env, false)?;
        Ok(Target { element, column: None, path: self.m[element].path.clone() })
    }

    /// A column further out that a name would mean, if the dataset that says it
    /// weren't in the way. A name that starts at the top can't be hidden.
    fn outside(&self, r: &Ref, scope: Id, env: &Env) -> Result<Option<String>> {
        let (names, _) = self.follow(r, scope, env)?;
        let mut path = self.m[scope].parent;
        while let Some(s) = path {
            let mut at = Some(s);
            for n in &names[..names.len() - 1] {
                at = at.and_then(|i| self.m[i].children.iter().copied().find(|&c| self.m[c].name == *n));
            }
            if let (Some(i), Some(last)) = (at.filter(|&i| i != scope && i != s), names.last())
                && let Some(f) = self.m[i].field(last)
            {
                return Ok(Some(format!("{}.{}", self.m[i].path, path_part(&f.name))));
            }
            path = self.m[s].parent;
        }
        Ok(None)
    }

    /// Column mappings and decisions, which patterns read.
    pub fn early(&mut self) {
        let (now, later) = std::mem::take(&mut self.held).into_iter().partition(|h| matches!(h.what, What::From { .. } | What::Addresses { .. }));
        self.held = later;
        for h in now {
            let r = self.meet(h);
            self.note(r);
        }
    }

    /// Everything else that names an element. Views come last, because they
    /// can name traces and start from the file's own settings.
    pub fn late(&mut self) {
        let rank = |h: &Held| match h.what {
            What::View { .. } => 2,
            What::Along { .. } | What::Why(_) | What::Follow(_) => 1,
            _ => 0,
        };
        let mut held = std::mem::take(&mut self.held);
        held.sort_by_key(rank);
        let views = held.split_off(held.partition_point(|h| rank(h) < 2));
        for h in held {
            let word = match h.what {
                What::Along { .. } => "trace",
                What::Why(_) => "why",
                _ => "",
            };
            if !word.is_empty() {
                self.asked.insert(word, h.at.clone());
            }
            let r = self.meet(h);
            self.file_asks(word, r);
        }
        self.focus_first();
        for h in views {
            let r = self.meet(h);
            self.note(r);
        }
    }

    fn meet(&mut self, h: Held) -> Result<()> {
        let Held { at, scope, env, what } = h;
        self.spend(1, &at);
        match what {
            What::From { field, of } => {
                for e in &of {
                    let Some(r) = as_ref(e) else { return fail("E214", &e.at, "`from` takes the names of columns, such as `from erp.invoices.id`") };
                    match self.target(&r, scope, &env) {
                        Ok(t) if !self.is_gone(t.element) => {
                            if t.element == scope
                                && let Some(other) = self.outside(&r, scope, &env)?
                            {
                                let name = crate::expr::column_path(&self.m, scope, field);
                                if name == t.path {
                                    let say = format!("`{name}` can't come from itself. The dataset it's in hides `{other}`, so give one of the two datasets another name");
                                    self.note(fail("E220", &r.at, say));
                                    continue;
                                }
                                let say = format!(
                                    "`{name}` comes from `{}` here, and not from `{other}`, because the nearest name wins. Rename one dataset, or write `{}`",
                                    t.path, t.path
                                );
                                self.bad.push(Diagnostic::warning("W709", &r.at, say));
                            }
                            let from = &mut self.m[scope].fields[field].from;
                            if from.contains(&t) {
                                self.note(fail("E221", &r.at, format!("`{}` is listed twice in `from`", t.path)));
                                continue;
                            }
                            from.push(t);
                        }
                        Ok(t) => {
                            if !self.is_gone(scope) {
                                let name = crate::expr::column_path(&self.m, scope, field);
                                self.bad.push(Diagnostic::warning("W708", &at, format!("`{name}` comes from `{}`, which this environment leaves out", t.path)));
                            }
                            self.m[scope].fields[field].lost.push(t.path);
                        }
                        Err(e) => {
                            let lost = crate::expr::written(&r, self.cx(&env))?;
                            let lost_name = lost.clone();
                            self.m[scope].fields[field].lost.push(lost);
                            let name = crate::expr::column_path(&self.m, scope, field);
                            let mut e = crate::checks::missing(*e, &name);
                            if e.code == "E217"
                                && let Some(f) = self.m[scope].field(&lost_name)
                            {
                                let own = format!("{}.{}", self.m[scope].path, path_part(&f.name));
                                e = Diagnostic::error("E217", &r.at, format!("`{}` is a column of the same dataset, so write `from {own}`", f.name));
                            }
                            self.note(Err(e.into()));
                        }
                    }
                }
            }
            What::Addresses { decision, of } => {
                for e in &of {
                    let Some(r) = as_ref(e) else { return fail("E214", &e.at, "`addresses` takes the names of elements, such as `addresses nfr4`") };
                    let got = self.target(&r, scope, &env);
                    let gone = got.as_ref().is_ok_and(|t| self.is_gone(t.element));
                    let d = &mut self.m.decisions[decision];
                    match got {
                        Ok(_) if gone => d.lost += 1,
                        Ok(t) if t.element == scope => return fail("E220", &e.at, format!("`{}` can't address itself", d.id)),
                        Ok(t) => d.addresses.push(t),
                        Err(mut e) => {
                            d.lost += 1;
                            if e.code == "E217" {
                                (e.code, e.message) = ("E802", format!("the decision `{}` addresses something that isn't here, because {}", d.id, e.message));
                            }
                            self.note(Err(e));
                        }
                    }
                }
            }
            What::Evidence { control, of } => {
                for e in &of {
                    let Some(r) = as_ref(e) else { return fail("E214", &e.at, "`evidence` takes the names of rules and elements") };
                    let name = crate::expr::written(&r, self.cx(&env))?;
                    let rule = self.m.checks.iter().any(|c| c.name == name);
                    if rule && matches!(self.follow(&r, scope, &env), Ok((n, Some((_, used)))) if used == n.len()) {
                        return fail("E214", &e.at, format!("`{name}` is a rule and an element as well, so this could mean either. Rename one"));
                    }
                    let it = if rule {
                        Evidence::Rule(name)
                    } else {
                        let t = self.target(&r, scope, &env)?;
                        if self.is_gone(t.element) {
                            continue;
                        }
                        Evidence::On(t)
                    };
                    self.m.controls[control].evidence.push(it);
                }
            }
            What::Moved { from, to } => {
                let from = crate::expr::written(&from, self.cx(&env))?;
                let i = self.resolve(&to, ROOT, &env, false)?;
                if self.m.find(&from).is_some() {
                    return fail("E208", &at, format!("`{from}` is still here, so it can't have moved"));
                }
                self.define("move of", &from, &at)?;
                self.m.moves.push(Moved { from, to: self.m[i].path.clone(), at });
            }
            What::Waive { rule, on, body } => self.waive(rule, &on, &body, at, &env)?,
            What::Along { of, up } => {
                let of = self.shown(&of, &env)?;
                self.m.ask.trace = Some(Along { of, up });
            }
            What::Why(of) => self.m.ask.why = Some(self.shown(&of, &env)?),
            What::Follow(name) if name == "none" && !self.defs.contains_key(&("trace", name.clone())) => self.m.ask.follow = None,
            What::Follow(name) => {
                if !self.defs.contains_key(&("trace", name.clone())) {
                    let near = closest(&name, self.defs.keys().filter(|k| k.0 == "trace").map(|k| k.1.as_str()));
                    return Err(Box::new(Diagnostic::error("E217", &at, format!("there's no trace called `{name}`")).suggest(near)));
                }
                self.m.ask.follow = Some(name);
            }
            What::Trace { name, label, body } => {
                let label = label.map(|e| flat(&e, self.cx(&env))).transpose()?.unwrap_or_else(|| name.clone());
                let mut steps = Vec::new();
                for s in body.iter() {
                    self.steps_of(s, &env, &mut steps)?;
                }
                // An environment can leave out everything on the path.
                if body.is_empty() {
                    return fail("E214", &at, format!("the trace `{name}` needs a path, such as `shop -> raw \"Pulled hourly\" -> gold`"));
                }
                self.m.traces.push(Trace { name, label, steps, at });
            }
            What::View { name, label, body, dir } => {
                let label = label.map(|e| flat(&e, self.cx(&env))).transpose()?.unwrap_or_else(|| name.clone());
                self.view(name, label, &body, at, &env, &dir);
            }
        }
        Ok(())
    }

    /// An element a drawing is about, which has to be there.
    fn shown(&mut self, r: &Ref, env: &Env) -> Result<Target> {
        let t = self.target(r, ROOT, env)?;
        if self.is_gone(t.element) { self.left_out(t.element, &r.at) } else { Ok(t) }
    }

    fn steps_of(&mut self, s: &Stmt, env: &Env, out: &mut Vec<Step>) -> Result<()> {
        let Node::Edge(l) = &s.node else { return fail("E214", &s.at, "a trace holds a path, such as `shop -> raw \"Pulled hourly\" -> gold`") };
        if !l.props.is_empty() || l.hops.iter().any(|h| h.arrow != Arrow::Right || !h.relation.is_empty() || h.verb.is_some() || h.ratio.is_some()) {
            return fail("E214", &s.at, "a trace is written with plain `->` arrows, because it follows connections the file already has");
        }
        let mut from = self.target(&l.from, ROOT, env)?;
        // It joins the first step, which is the line that leaves there.
        let mut start = l.start.as_ref().map(|e| self.label(e, env)).transpose()?.unwrap_or_default();
        for h in &l.hops {
            let to = self.target(&h.to, ROOT, env)?;
            let label = h.label.as_ref().map(|e| self.label(e, env)).transpose()?.unwrap_or_default();
            let start = std::mem::take(&mut start);
            if !self.is_gone(from.element) && !self.is_gone(to.element) {
                let between = if start.ends_with(['.', '!', '?']) { " " } else { ". " };
                let label = start.then(between, label);
                out.push(Step { from, to: to.clone(), label, at: h.to.at.clone() });
            }
            from = to;
        }
        Ok(())
    }

    fn waive(&mut self, rule: String, on: &Ref, body: &[Stmt], at: Span, env: &Env) -> Result<()> {
        if !self.m.checks.iter().any(|c| c.name == rule) {
            let near = closest(&rule, self.m.checks.iter().map(|c| c.name.as_str()));
            return Err(Box::new(Diagnostic::error("E217", &at, format!("there's no rule called `{rule}`")).suggest(near)));
        }
        let mut got = self.settings(body, env, "a waiver", &["because", "by", "until"], &[])?;
        let mut take = |k: &str| got.remove(k).map(|x| x.1.concat()).unwrap_or_default();
        let (because, by, until) = (take("because"), take("by"), take("until"));
        if !until.is_empty() && values::date(&until).is_none() {
            return fail("E602", &at, format!("`until` needs a date, such as \"2027-06-30\", not `{until}`"));
        }
        // A name that's gone, or has moved, isn't a fault here. A waiver with
        // nothing left to match gets a warning when the rules run.
        let (names, found) = self.follow(on, ROOT, env)?;
        let path = names.iter().map(|n| path_part(n)).collect::<Vec<_>>().join(".");
        let (all, last) = (names.len(), names.last().cloned().unwrap_or_default());
        let place = match found {
            Some((n, used)) if used == all => Some((n, None)),
            Some((n, used)) if used + 1 == all && self.m[n].field(&last).is_some() => Some((n, Some(last))),
            // Nothing drawn has this name, but an entity might.
            _ if all == 1 && self.is_entity(&last) => {
                self.m.waivers.push(Waiver { rule, on: Some(Target::entity(&last)), path, because, by, until, left_out: false, at });
                return Ok(());
            }
            _ => {
                let up: Vec<String> = names[..all - 1].iter().map(|n| path_part(n)).collect();
                let column = |i: Id| self.m[i].field(&last).map(|_| (i, Some(last.clone())));
                self.m.find_moved(&path).map(|i| (i, None)).or_else(|| self.m.find_moved(&up.join(".")).and_then(column))
            }
        };
        let left_out = place.as_ref().is_some_and(|p| self.is_gone(p.0));
        let on = place.filter(|_| !left_out).map(|(element, column)| {
            let path = column.as_ref().map_or(self.m[element].path.clone(), |c| format!("{}.{}", self.m[element].path, path_part(c)));
            Target { element, column, path }
        });
        self.m.waivers.push(Waiver { rule, on, path, because, by, until, left_out, at });
        Ok(())
    }

    /// Settles a `focus` that comes with something it takes the place of, and
    /// says what that does. An included file's choices can be replaced quietly.
    fn focus_first(&mut self) {
        let Some(at) = self.asked.get("focus").filter(|_| self.m.ask.focus.is_some()).cloned() else { return };
        let same = |x: &Span| x.file == at.file;
        match self.m.ask.view {
            // The usual type, so asking for it takes nothing away.
            Some(View::Flow) if same(&self.seats.view) => self.m.ask.view = None,
            Some(v) => {
                if same(&self.seats.view) {
                    let word = if self.viewing { "as" } else { "view" };
                    self.bad.push(Diagnostic::warning("W401", &at, format!("`focus` does nothing with `{word} {}`, so take one of them out", v.word())));
                }
                return;
            }
            None => {}
        }
        for word in ["only", "trace", "why"] {
            if let Some(x) = self.asked.get(word).filter(|x| same(x)) {
                self.bad.push(Diagnostic::warning("W401", x, format!("`{word}` does nothing with `focus`, which decides what's shown. Use `hops` and `lines` to show less")));
            }
        }
    }

    /// Reads a named view, which starts from the file's own settings.
    fn view(&mut self, name: String, label: String, body: &[Stmt], at: Span, env: &Env, dir: &str) {
        let file = self.m.ask.clone();
        if !self.spend(1 + 16 * (file.only.len() + file.columns.len() + file.bands.len()), &at) {
            return;
        }
        let arranged = (self.m[ROOT].arrange, self.m[ROOT].cols);
        let (wants, asked, seat) = (self.wants.take(), std::mem::take(&mut self.asked), self.seats.view.clone());
        self.viewing = true;
        let used = self.used(body, env).map(|u| u.0);
        let wanted = self.options.view.as_ref() == Some(&name);
        let own = used.is_some() && used == self.m.env;
        // Another environment may have the names this one lacks. A view is
        // judged with its own, when it's drawn or checked.
        let elsewhere = !wanted && !own && used.as_ref().is_some_and(|u| self.m.environments.iter().any(|e| e.name == *u));
        let forced = !wanted && !own && self.options.env.is_some();
        let mut lost = false;
        // Its own theme starts clean, without what the file changes in another.
        if body.iter().any(|s| matches!(&s.node, Node::Set { name, args, .. } if name == "theme" && !args.is_empty())) {
            Arc::make_mut(&mut self.m.ask.changes).retain(|c| matches!(c, Change::Interact(..)));
            self.m.ask.changed = None;
        }
        let r = once(body, |name, args| match name {
            "style" | "interact" => None,
            "theme" if args.is_empty() => None,
            _ => Some(name.into()),
        });
        self.note(r);
        let (mut only, mut kind, mut focus, mut along, mut why) = (false, false, false, false, false);
        for s in body {
            let again = |was: &mut bool, word: &str| if std::mem::replace(was, true) { fail("E206", &s.at, format!("`{word}` is already set in this view")) } else { Ok(()) };
            let r = match &s.node {
                Node::Set { name, args, body: None } if name == "use" => match (&used, &args[..]) {
                    (Some(e), [_]) if !self.m.environments.iter().any(|x| x.name == *e) => {
                        let near = closest(e, self.m.environments.iter().map(|e| e.name.as_str()));
                        Err(Box::new(Diagnostic::error("E217", &s.at, format!("there's no environment called `{e}`")).suggest(near)))
                    }
                    (_, [_]) => Ok(()),
                    _ => fail("E214", &s.at, "`use` takes the name of one environment"),
                },
                Node::Set { name, .. } => {
                    kind |= name == "as";
                    self.stmt(s, ROOT, env, dir)
                }
                Node::Pick { focus: true, refs } => again(&mut focus, "focus").and_then(|()| match refs.len() {
                    1 => self.pick_now(&s.at, true, refs, env),
                    _ => fail("E214", &s.at, "`focus` takes the name of one element"),
                }),
                Node::Pick { refs, .. } => {
                    if !std::mem::replace(&mut only, true) {
                        self.m.ask.only.clear();
                    }
                    self.pick_now(&s.at, false, refs, env)
                }
                Node::Along { of, up } => again(&mut along, "trace").and_then(|()| {
                    self.asked.insert("trace", s.at.clone());
                    self.meet(Held { at: s.at.clone(), scope: ROOT, env: env.clone(), what: What::Along { of: of.clone(), up: *up } })
                }),
                Node::Why { of } => again(&mut why, "why").and_then(|()| {
                    self.asked.insert("why", s.at.clone());
                    self.meet(Held { at: s.at.clone(), scope: ROOT, env: env.clone(), what: What::Why(of.clone()) })
                }),
                _ => fail("E214", &s.at, "a view holds settings, such as `as layers`, `only sales` and `trace sales up`"),
            };
            let gone = std::mem::take(&mut self.absent);
            match r {
                Err(e) if e.code == "E217" && (elsewhere || (gone && forced)) => lost = true,
                Err(e) if gone => self.unseen(&name, e),
                r => self.note(r),
            }
        }
        // The file's own choice of view, focus or trace gives way to this one's.
        if focus && !kind {
            self.m.ask.view = None;
        }
        if kind && !focus && self.m.ask.view.is_some() {
            self.m.ask.focus = None;
        }
        if along || why {
            let ask = &mut self.m.ask;
            (ask.trace, ask.why) = (ask.trace.take().filter(|_| along), ask.why.take().filter(|_| why));
            ask.focus = ask.focus.filter(|_| focus || self.wants.is_some());
        }
        // What's left of the file's own can be about something that's gone.
        let kept = self.lost.iter().find(|(word, _)| match *word {
            "focus" => !(focus || kind || along || why),
            "only" => !(only || focus),
            _ => !(along || why || focus),
        });
        let empty = if lost || elsewhere { None } else { kept.map(|l| l.1.clone()).or_else(|| self.hollow()) };
        if let Some(e) = empty {
            if forced {
                lost = true;
            } else if wanted || own {
                self.unseen(&name, e);
            } else if self.lost.is_empty() {
                self.note(Err(e));
            }
        }
        if let (Some(at), None, false) = (std::mem::replace(&mut self.wants, wants), self.m.ask.focus, lost) {
            self.bad.push(Diagnostic::error("E214", &at, "`as focus` needs `focus` and the name of an element"));
        }
        if kind && !elsewhere && self.m.ask.view == Some(View::Board) && self.m.ask.columns.is_empty() {
            let say = "`as board` needs `columns` at the top of the file, such as `columns \"Sources\", \"Storage\", \"Reports\"`";
            self.bad.push(Diagnostic::error("E214", &self.seats.view, say));
        }
        self.focus_first();
        self.viewing = false;
        (self.asked, self.seats.view) = (asked, seat);
        let ask = std::mem::replace(&mut self.m.ask, file);
        let arrange = (self.m[ROOT].arrange, self.m[ROOT].cols);
        (self.m[ROOT].arrange, self.m[ROOT].cols) = arranged;
        // The environment that was asked for has nothing for it to show.
        if !(lost && self.options.env.is_some()) {
            self.m.views.push(NamedView { name, label, ask, env: used, arrange, at });
        }
    }

    /// A view that's about something its environment leaves out.
    fn unseen(&mut self, view: &str, mut e: Box<Diagnostic>) {
        e.message = format!("the view `{view}` can't be drawn, because {}", e.message);
        self.note(Err(e));
    }

    /// Turns to the view that was asked for.
    pub fn show_view(&mut self, at: &Span) {
        let Some(name) = &self.options.view else { return };
        match self.m.views.iter().find(|v| v.name == *name).cloned() {
            Some(v) => self.m.turn(&v),
            None => {
                let near = closest(name, self.m.views.iter().map(|v| v.name.as_str()));
                self.bad.push(Diagnostic::error("E217", at, format!("there's no view called `{name}`")).suggest(near));
            }
        }
    }

    /// Nothing is left to guess: every box has a kind, and warnings fail.
    pub fn strict(&mut self) {
        for i in self.m.walk(ROOT) {
            let e = &self.m[i];
            if e.kind == "box" {
                self.bad.push(Diagnostic::error("E604", &e.at, format!("`{}` has no kind, so declare it, such as `{} = app`", e.path, e.name)));
            }
        }
        self.bad.iter_mut().for_each(|b| b.severity = Severity::Error);
    }
}
