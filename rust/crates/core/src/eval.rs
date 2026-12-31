//! Runs statements into a model. A fault is noted and the rest still runs.

use crate::board::{Seats, seat};
use crate::define::{Call, Extending, Held, Module, Shared};
use crate::diag::{Diagnostic, Result, Span, fail};
use crate::expr::{Cx, Env, Links, Steps, Val, bind, flat, lets, seg_name, text, truth, vet};
use crate::kinds::*;
use crate::model::*;
use crate::refs::Refs;
use crate::rich::{self, Rich};
use crate::syntax::{self, Arrow, Body, Expr, Link, Node, Ref, Stmt};
use crate::theme::{self, Change, Interact, folder, once};
use crate::types::KindDef;
use crate::{CompileOptions, Compiled, Loader};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// Loops always end, but nested ones multiply. These stop a small file from
/// asking for the impossible.
const MOST_ELEMENTS: usize = 20_000;
const MOST_EDGES: usize = 60_000;

/// Settings of the whole drawing.
pub(crate) const TOP: &[&str] = &[
    "title",
    "direction",
    "depth",
    "labels",
    "show",
    "term",
    "entity",
    "view",
    "hops",
    "columns",
    "bands",
    "lines",
    "min_text",
    "theme",
    "interact",
    "use",
    "follow",
    "logo",
    "caption",
    "footer",
    "border",
    "legend",
    "control",
];

struct Pending {
    at: Span,
    link: Arc<Link>,
    scope: Id,
    env: Env,
    maker: Origin,
}

struct Placing {
    at: Span,
    row: bool,
    refs: Arc<Vec<Ref>>,
    scope: Id,
    env: Env,
    maker: Origin,
}

/// An `only` or `focus`, looked up once every element is known.
struct Picking {
    at: Span,
    focus: bool,
    refs: Vec<Ref>,
    env: Env,
    from: Writer,
}

/// Where an `only` was written. A later one replaces those of an earlier one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Writer {
    Include,
    Main,
    Environment,
}

pub(crate) struct Eval<'a> {
    pub m: Model,
    pub bad: Vec<Diagnostic>,
    /// Children by name, by position of the parent.
    names: Vec<BTreeMap<String, Id>>,
    /// Columns and tags already on an element.
    once: BTreeSet<(Id, &'static str, String)>,
    /// Where each setting was given, so `extend` can't change one quietly.
    said: BTreeMap<(Id, String), Span>,
    edges: Vec<Pending>,
    hops: usize,
    rules: Vec<Placing>,
    /// The rule each element is in, and where that was set.
    ruled: BTreeMap<Id, (usize, Span)>,
    picks: Vec<Picking>,
    /// Files that have been read, with the container each went into.
    loaded: BTreeMap<String, Id>,
    /// What the main file sets for the drawing, which beats an included file.
    own: BTreeSet<String>,
    /// Options of decisions that were written in quotes.
    pub quoted: BTreeSet<String>,
    /// Dotted names that values read, to see whether they meant an element.
    dotted: Vec<(Vec<String>, Span, Id)>,
    pub loader: &'a dyn Loader,
    pub steps: Steps,
    pub hunts: usize,
    refs: Refs,
    pub seats: Seats,
    /// Where `view focus` was, which needs a `focus` as well.
    pub wants: Option<Span>,
    /// Where `focus`, `only`, `trace` and `why` were, in the file or in the
    /// named view being read.
    pub asked: BTreeMap<&'static str, Span>,
    /// Set when what was asked for is something the environment leaves out.
    pub absent: bool,
    /// Which of the file's own `focus`, `only`, `trace` and `why` came to that.
    pub lost: Vec<(&'static str, Box<Diagnostic>)>,

    /// Who gets the credit for what's made now.
    pub maker: Origin,
    pub modules: BTreeMap<String, Arc<Module>>,
    pub calls: VecDeque<Call>,
    /// How many modules deep the current one is.
    pub deep: usize,
    /// Groups that modules made. Names inside can't reach out of them.
    pub walls: BTreeSet<Id>,
    pub extends: Vec<Extending>,
    /// Set while an `extend` runs, and true when it may change a setting.
    pub adding: Option<bool>,
    /// Lists that this `extend` in an environment has already replaced.
    pub swapped: BTreeSet<(Id, String)>,
    pub shared: BTreeMap<String, Shared>,
    pub within: bool,
    pub wanted: Option<(String, Span)>,
    pub without: Vec<(Ref, Env)>,
    pub gone: Vec<bool>,
    pub held: Vec<Held>,
    pub hoisted: BTreeMap<String, Body>,
    /// How many includes the current statement is inside.
    pub including: usize,
    pub fresh: Vec<KindDef>,
    /// Column types, by name, with where they are.
    pub types: BTreeMap<String, (syntax::Column, Span)>,
    /// Columns that point at an entity by a name that's also a variable, with
    /// what the variable holds.
    pointed: Vec<(Id, usize, String)>,
    /// Types read as columns, to check the names in them.
    pub spare: Vec<Field>,
    pub defined: BTreeSet<Span>,
    pub defs: BTreeMap<(&'static str, String), Span>,
    pub viewing: bool,
    /// Set once everything is declared.
    pub links: Option<Links>,
    /// Elements before this one have their properties settled.
    pub settled: usize,
    pairs: BTreeMap<(String, String), Vec<&'static Relation>>,
    /// Relationships between entities, to catch one that's said twice.
    related: BTreeMap<(String, String, String), Span>,
    pub options: &'a CompileOptions,
}

/// The first stage: everything a person wrote, and what their modules make.
pub(crate) fn begin<'a>(name: &str, source: &str, loader: &'a dyn Loader, options: &'a CompileOptions) -> Eval<'a> {
    let (mut stmts, bad) = syntax::parse(name, source);
    if let Some(view) = &options.draws {
        stmts.retain(|s| !matches!(&s.node, Node::Set { name, .. } if name == "view"));
        stmts.extend(syntax::parse("", &format!("view {view}")).0);
    }
    let mut ev = Eval {
        m: Model::default(),
        bad,
        names: vec![BTreeMap::new()],
        once: BTreeSet::new(),
        said: BTreeMap::new(),
        edges: vec![],
        hops: 0,
        related: BTreeMap::new(),
        rules: vec![],
        ruled: BTreeMap::new(),
        picks: vec![],
        loaded: BTreeMap::new(),
        own: stmts.iter().filter_map(|s| if let Node::Set { name, .. } = &s.node { Some(name.clone()) } else { None }).collect(),
        dotted: vec![],
        quoted: BTreeSet::new(),
        loader,
        steps: Steps::default(),
        hunts: 0,
        refs: Refs::default(),
        seats: Seats::default(),
        wants: None,
        asked: BTreeMap::new(),
        absent: false,
        lost: vec![],
        maker: Origin::Declared,
        modules: BTreeMap::new(),
        calls: VecDeque::new(),
        deep: 0,
        walls: BTreeSet::new(),
        extends: vec![],
        adding: None,
        swapped: BTreeSet::new(),
        shared: BTreeMap::new(),
        within: false,
        wanted: None,
        without: vec![],
        gone: vec![],
        held: vec![],
        hoisted: BTreeMap::new(),
        including: 0,
        fresh: vec![],
        types: BTreeMap::new(),
        pointed: vec![],
        spare: vec![],
        defined: BTreeSet::new(),
        defs: BTreeMap::new(),
        viewing: false,
        links: None,
        settled: 1,
        pairs: BTreeMap::new(),
        options,
    };
    ev.note(given_once(&stmts));
    // A file that includes this one doesn't read it again. Text from somewhere
    // else can share a file's name, and then the file is still worth reading.
    if let Some(own) = join("", name).filter(|own| loader.load(own).is_some_and(|s| s == source)) {
        ev.loaded.insert(own.clone(), ROOT);
        ev.hoisted.insert(own, Body::default());
    }
    ev.hoist(&stmts, folder(name), 0);
    ev.settle_kinds();
    ev.run(&stmts, ROOT, &Env::default(), folder(name));
    ev.environment(name);
    ev.settle();
    ev
}

/// How a name is written in a path. A quoted name keeps its quotes, so a dot
/// in it can't be mistaken for a step inwards.
pub(crate) fn path_part(name: &str) -> String {
    let word = syntax::word_char;
    let plain = match name.split_once('[') {
        Some((n, rest)) if rest.ends_with(']') => n,
        _ => name,
    };
    let ok = !plain.is_empty() && !plain.starts_with('-') && !plain.ends_with('-') && !plain.contains("--") && plain.chars().all(|c| word(c) || c == '-');
    if ok { name.into() } else { format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")) }
}

/// Takes a path apart, as `path_part` wrote it.
fn path_parts(path: &str) -> Vec<String> {
    let (mut out, mut one, mut quoted, mut keys) = (Vec::new(), String::new(), false, 0);
    let mut cs = path.chars();
    while let Some(c) = cs.next() {
        match c {
            '\\' if quoted => one.extend(cs.next()),
            '"' if keys == 0 => quoted = !quoted,
            '.' if !quoted && keys == 0 => out.push(std::mem::take(&mut one)),
            c => {
                if !quoted {
                    keys = (keys + i32::from(c == '[') - i32::from(c == ']')).max(0);
                }
                one.push(c);
            }
        }
    }
    out.push(one);
    out
}

/// A dotted name that a value or test reads outside rules, in its parts.
fn dotted(e: &Expr, env: &Env, out: &mut Vec<(Vec<String>, Span)>) {
    use crate::syntax::Value;
    match &e.value {
        Value::Path(p) if p.len() > 1 && !env.contains_key(&p[0]) => out.push((p.clone(), e.at.clone())),
        Value::List(l) | Value::Call(_, l) | Value::All(l) | Value::Any(l) => l.iter().for_each(|x| dotted(x, env, out)),
        Value::Record(r) => r.values().for_each(|x| dotted(x, env, out)),
        Value::Not(x) => dotted(x, env, out),
        Value::Test(t) => [&t.0, &t.2].into_iter().for_each(|x| dotted(x, env, out)),
        _ => {}
    }
}

/// Settings whose words are fixed, so a variable never stands in for one.
fn fixed(name: &str, word: &str) -> bool {
    match name {
        "direction" => matches!(word, "LR" | "TB" | "TD") || Direction::read(word).is_some(),
        "view" | "as" => word == "focus" || View::read(word).is_some(),
        "labels" => Labels::read(word).is_some(),
        "legend" => LegendAt::read(word).is_some(),
        "border" => matches!(word, "on" | "off"),
        "lines" => word == "all" || line(word).is_some(),
        "show" => Show::read(word).is_some(),
        "look" => Look::read(word).is_some(),
        "shape" => Shape::read(word).is_some(),
        "layout" => Arrange::read(word).is_some(),
        "status" => Status::read(word).is_some(),
        "tone" => Tone::read(word).is_some(),
        "layer" => LAYERS.contains(&word),
        "head" | "tail" => End::read(word).is_some(),
        _ => false,
    }
}

/// Settings of a drawing that hold one value, so a second line is a mistake.
const ONCE: &[&str] = &[
    "title",
    "direction",
    "depth",
    "labels",
    "show",
    "view",
    "as",
    "hops",
    "columns",
    "bands",
    "lines",
    "min_text",
    "use",
    "follow",
    "logo",
    "alt",
    "layout",
    "caption",
    "footer",
    "border",
    "legend",
];

/// Checks the drawing's settings, which hold one value for a whole file.
fn given_once(stmts: &[Stmt]) -> Result<()> {
    once(stmts, |name, _| ONCE.contains(&name).then(|| name.into()))
}

/// Whether this could name a source, and isn't the source itself.
fn ref_name(k: &str) -> bool {
    !k.is_empty() && !k.contains([' ', '/'])
}

fn unique(name: &str, v: Vec<String>, at: &Span) -> Result<Vec<String>> {
    let mut seen = BTreeSet::new();
    match v.iter().find(|x| !seen.insert(x.as_str())) {
        Some(x) => fail("E221", at, format!("`{x}` is listed twice in `{name}`")),
        None => Ok(v),
    }
}

/// A column as an environment changes it. It says only what differs, so the
/// rest stays.
fn changed(old: Field, new: Field, said: &BTreeSet<&str>) -> Field {
    let mut f = Field { name: old.name.clone(), kind: new.kind.clone(), key: old.key || new.key, at: new.at.clone(), ..old };
    if !new.entity.is_empty() {
        f.entity = new.entity;
    }
    for word in said {
        match *word {
            "unit" => f.unit = new.unit.clone(),
            "means" => f.term = new.term.clone(),
            "note" => f.note = new.note.clone(),
            "null" => f.null = new.null.clone(),
            "values" => f.values = new.values.clone(),
            "balance" => f.balance = new.balance,
            "watermark" => f.watermark = new.watermark,
            "how" => f.how = new.how.clone(),
            "class" => f.classes = new.classes.clone(),
            "masks" => f.masks = new.masks.clone(),
            "from" => (f.from, f.lost, f.made) = (vec![], vec![], new.made),
            _ => {}
        }
    }
    // Hiding a class here takes it off, and saying it again puts it back.
    if !said.contains("class") {
        f.classes.retain(|c| !f.masks.contains(&c.class));
    } else if !said.contains("masks") {
        f.masks.retain(|m| f.classes.iter().all(|c| c.class != *m));
    }
    f
}

/// What to say when a setting gets several values. Words without quotes were
/// meant as one text.
fn one_value(name: &str, args: &[Expr], v: &[String]) -> String {
    const FREE: &[&str] = &["title", "caption", "label", "detail", "tip", "meta", "product", "owner", "domain", "means", "unit", "alt", "formula"];
    let plain = FREE.contains(&name) && args.iter().all(|a| syntax::as_word(a).is_some());
    let words = if plain { format!(". Text goes in double quotes, as in `{name} \"{}\"`", v.join(" ")) } else { String::new() };
    format!("`{name}` takes one value{words}")
}

fn whole(v: &str, at: &Span, name: &str) -> Result<usize> {
    match v.parse() {
        Ok(n) if n >= 1 => Ok(n),
        _ => fail("E204", at, format!("`{name}` needs a whole number, 1 or more")),
    }
}

pub(crate) fn one_of<T>(name: &str, v: &str, at: &Span, got: Option<T>, words: &[&str]) -> Result<T> {
    got.ok_or_else(|| Box::new(Diagnostic::error("E205", at, format!("`{name}` can be {}, not `{v}`", words.join(", "))).suggest(closest(v, words.iter().copied()))))
}

/// Resolves `..` inside the project. None when a path would leave it.
pub(crate) fn join(dir: &str, path: &str) -> Option<String> {
    if path.starts_with('/') || path.contains('\\') || path.contains(':') {
        return None;
    }
    let mut out: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for s in path.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            s => out.push(s),
        }
    }
    Some(out.join("/"))
}

impl Eval<'_> {
    pub fn note(&mut self, r: Result<()>) {
        if let Err(e) = r
            && self.steps.news(&e)
        {
            self.bad.push(*e);
        }
    }

    pub fn spend(&mut self, n: usize, at: &Span) -> bool {
        let r = self.steps.spend(n, at);
        let ok = r.is_ok();
        self.note(r);
        ok
    }

    /// What expressions can see right now.
    pub fn cx<'b>(&'b self, env: &'b Env) -> Cx<'b> {
        Cx { env, steps: &self.steps, m: Some(&self.m), links: self.links.as_ref(), walls: Some(&self.walls) }
    }

    /// Joins, places and settles whatever is new. It can run again after a
    /// later stage has made more.
    pub fn settle(&mut self) {
        self.links = None;
        self.grow();
        for p in std::mem::take(&mut self.edges) {
            if self.steps.over() {
                break;
            }
            self.maker = p.maker.clone();
            let r = self.connect(&p);
            self.note(r);
        }
        self.maker = Origin::Declared;
        self.reads();
        let bad = crate::concepts::hand_down(&mut self.m);
        self.bad.extend(bad);
        self.place();
        self.remove();
        for (i, k, name) in std::mem::take(&mut self.pointed) {
            // An entity with the variable's own name is what was meant.
            if !self.is_entity(&self.m[i].fields[k].entity) {
                self.m[i].fields[k].entity = name;
            }
        }
        crate::concepts::mark_vague(&mut self.m);
        self.early();
        self.inherit(ROOT);
        self.properties();
        self.links = Some(Links::new(&self.m));
        self.steps.renew();
    }

    /// Reports values such as `web.owner` that would be kept as those words.
    fn reads(&mut self) {
        for (p, at, scope) in std::mem::take(&mut self.dotted) {
            let Some(mut n) = self.first(&p[0], false, scope, &Env::default()) else { continue };
            let mut rest = &p[1..];
            while let [name, more @ ..] = rest
                && let Some(&c) = self.names[n.0 as usize].get(name)
            {
                (n, rest) = (c, more);
            }
            if let [name] = rest
                && (self.m[n].field(name).is_some() || crate::expr::is_fact(&self.m, n, name))
            {
                let say = format!("`{}` can be read only in patterns and rules. Put the value in a `let` that both can use, or put it in quotes if it's text", p.join("."));
                self.bad.push(Diagnostic::error("E228", &at, say));
            }
        }
    }

    pub fn note_dotted(&mut self, e: &Expr, scope: Id, env: &Env) {
        // Text inside a pattern has the whole model to read from.
        if self.links.is_none() {
            let mut all = Vec::new();
            dotted(e, env, &mut all);
            self.dotted.extend(all.into_iter().map(|(p, at)| (p, at, scope)));
        }
    }

    /// Looks up names that can be anywhere in the finished model.
    pub fn resolve_names(&mut self) {
        let old = self.bad.len();
        let mut picks = std::mem::take(&mut self.picks);
        picks.sort_by_key(|p| p.from);
        let mut from = None;
        for p in picks {
            // Several lines in one place add up.
            if !p.focus && from.replace(p.from).is_some_and(|f| f != p.from) {
                self.m.ask.only.clear();
                self.asked.remove("only");
            }
            let r = self.pick(&p);
            self.file_asks(if p.focus { "focus" } else { "only" }, r);
        }
        if self.bad.len() == old
            && let Some(e) = self.hollow()
        {
            self.lost.push(("only", e));
        }
        self.late();
    }

    pub fn finish(mut self, name: &str) -> Compiled {
        if self.options.view.is_none() {
            self.bad.extend(self.lost.iter().map(|l| (*l.1).clone()));
        }
        if let (Some(at), None, true) = (&self.wants, self.m.ask.focus, self.lost.is_empty()) {
            self.bad.push(Diagnostic::error("E214", at, "`view focus` needs `focus` and the name of an element"));
        }
        let more = std::mem::take(&mut self.refs).settle(&mut self.m, &mut self.hunts);
        self.bad.extend(more);
        let more = seat(&mut self.m, &self.seats, &mut self.hunts);
        self.bad.extend(more);
        self.names();
        self.volumes();
        self.pictures();
        let at = Span { file: name.into(), line: 1, col: 1, len: 0 };
        if self.m[ROOT].is_leaf() && self.m.terms.is_empty() && self.defs.is_empty() && self.defined.is_empty() && self.bad.is_empty() {
            self.bad.push(Diagnostic::error("E201", &at, "nothing to draw"));
        }
        // Ideas come before systems, so a file can hold only those.
        if self.m[ROOT].is_leaf() && !self.m.entities.is_empty() {
            let asks = self.m.views.iter_mut().map(|v| &mut v.ask).chain([&mut self.m.ask]);
            asks.for_each(|a| a.view = a.view.or(Some(View::Concepts)));
        }
        let more = theme::idle(&self.m, name);
        self.bad.extend(more);
        self.empty_layouts();
        self.show_view(&at);
        if self.options.strict {
            self.strict();
        }
        Compiled { model: self.m, problems: self.bad }
    }

    pub fn run(&mut self, stmts: &[Stmt], scope: Id, env: &Env, dir: &str) {
        let mut bad = Vec::new();
        let vars = lets(stmts, self.cx(env), &mut bad);
        self.bad.extend(bad);
        for s in stmts {
            if let Node::Let { value, .. } = &s.node {
                self.note_dotted(value, scope, &vars);
            }
        }
        for s in stmts {
            if !self.spend(1, &s.at) {
                return;
            }
            let r = self.stmt(s, scope, &vars, dir);
            self.note(r);
        }
    }

    pub fn stmt(&mut self, s: &Stmt, scope: Id, env: &Env, dir: &str) -> Result<()> {
        match &s.node {
            Node::Let { .. } => {}
            Node::Decl { name, kind, label, detail, body } => {
                let name = seg_name(name, self.cx(env))?;
                if let Some(&old) = self.names[scope.0 as usize].get(&name) {
                    let made = |o: &Origin| if let Origin::Generated { from, .. } = o { Some(from.clone()) } else { None };
                    if self.m[old].at == s.at
                        && let (Some(a), Some(b)) = (made(&self.maker), made(&self.m[old].origin))
                        && a == b
                    {
                        return fail(
                            "E806",
                            &s.at,
                            format!("`{a}` makes `{name}` more than once, so give it a key for each match, such as `{}[x]`", name.split('[').next().unwrap_or(&name)),
                        );
                    }
                    if self.m[old].at == s.at {
                        return fail("E208", &s.at, format!("this line makes `{name}` more than once, so give it a key for each turn of the loop, such as `{name}[x]`"));
                    }
                    return fail("E208", &s.at, format!("`{name}` is already declared at {}", self.m[old].at));
                }
                if let Some(Val::E(i)) = env.get(&name) {
                    return fail("E206", &s.at, format!("`{name}` already stands for `{}` here, so this needs another name", self.m[*i].path));
                }
                let module = self.modules.get(kind).cloned();
                let known = kind != "any" && self.m.kinds.get(kind).is_some();
                let id = self.add(
                    scope,
                    &name,
                    if module.is_some() {
                        "group"
                    } else if known {
                        kind
                    } else {
                        "box"
                    },
                    &s.at,
                )?;
                if module.is_none() && !known {
                    let near = closest(kind, self.m.kinds.names().filter(|k| *k != "any").chain(self.modules.keys().map(String::as_str)));
                    let block = matches!(kind.as_str(), "rule" | "view" | "module" | "pattern" | "environment" | "trace");
                    self.bad.push(if block || matches!(kind.as_str(), "entity" | "term" | "class") {
                        let end = if block { " { ... }" } else { "" };
                        Diagnostic::error("E209", &s.at, format!("{kind} isn't a kind of element. Write it without `=`, as in `{kind} {name} \"Label\"{end}`"))
                    } else if near.is_none() && syntax::is_setting(&name) {
                        Diagnostic::error("E209", &s.at, format!("there's no kind called `{kind}`. A setting has no `=`, so write `{name} {kind}`"))
                    } else {
                        Diagnostic::error("E209", &s.at, format!("there's no kind called `{kind}`")).suggest(near)
                    });
                }
                for (e, word) in [(label, "label"), (detail, "detail")] {
                    if let Some(e) = e {
                        self.said.insert((id, word.into()), e.at.clone());
                    }
                }
                if let Some(e) = label {
                    // A fault in the words is no reason to skip the rest.
                    match self.label(e, env) {
                        Ok(l) => self.m[id].label = l,
                        Err(e) => self.note(Err(e)),
                    }
                }
                if let Some(e) = detail {
                    // Marks on the title come before the detail's.
                    for b in body.iter() {
                        if let Node::Set { name, args, body: None } = &b.node
                            && name == "ref"
                        {
                            let keys: Vec<String> = args.iter().filter_map(|a| flat(a, self.cx(env)).ok()).filter(|k| ref_name(k)).collect();
                            keys.iter().for_each(|k| self.refs.cite(k, &b.at));
                        }
                    }
                    match self.label(e, env) {
                        Ok(l) => self.m[id].detail = l,
                        Err(e) => self.note(Err(e)),
                    }
                }
                match module {
                    Some(m) => self.call(m, id, body, scope, env, dir, &s.at)?,
                    None => self.run(body, id, env, dir),
                }
            }
            Node::Edge(link) => {
                self.hops += link.hops.len();
                if self.hops > MOST_EDGES {
                    self.steps.stop();
                    return fail("E207", &s.at, format!("this model has more than {MOST_EDGES} connections"));
                }
                self.edges.push(Pending { at: s.at.clone(), link: link.clone(), scope, env: env.clone(), maker: self.maker.clone() });
            }
            Node::Rule { row, refs } => {
                self.spend(refs.len(), &s.at);
                self.rules.push(Placing { at: s.at.clone(), row: *row, refs: refs.clone(), scope, env: env.clone(), maker: self.maker.clone() });
            }
            Node::Pick { focus, refs } => {
                let word = if *focus { "focus" } else { "only" };
                if scope != ROOT {
                    return fail("E213", &s.at, format!("`{word}` belongs at the top level"));
                }
                if *focus && refs.len() != 1 {
                    return fail("E214", &s.at, "`focus` takes the name of one element");
                }
                self.spend(refs.len(), &s.at);
                let from = if self.within {
                    Writer::Environment
                } else if self.including > 0 {
                    Writer::Include
                } else {
                    Writer::Main
                };
                self.picks.push(Picking { at: s.at.clone(), focus: *focus, refs: refs.clone(), env: env.clone(), from });
            }
            Node::Field(f) => self.field(s, f, scope, env)?,
            Node::For { var, list, cond, body } => {
                let turns = bind(var, list, self.cx(env), &s.at)?;
                for inner in turns {
                    if !self.spend(1 + env.len() / 32, &s.at) {
                        break;
                    }
                    if let Some(c) = cond
                        && !truth(c, self.cx(&inner))?
                    {
                        continue;
                    }
                    self.run(body, scope, &inner, dir);
                }
            }
            Node::If { arms, other } => {
                let mut body = other;
                for (test, then) in arms {
                    self.note_dotted(test, scope, env);
                    let mut bad = Vec::new();
                    vet(test, &BTreeMap::new(), self.cx(env), &mut bad);
                    if let Some(d) = bad.into_iter().find(|d| d.code == "E202") {
                        return Err(Box::new(d));
                    }
                    if truth(test, self.cx(env))? {
                        body = then;
                        break;
                    }
                }
                self.run(body, scope, env, dir);
            }
            Node::Include { path } => {
                let Some(full) = join(dir, path) else {
                    return fail("E211", &s.at, format!("`{path}` is outside the project folder"));
                };
                if let Some(old) = self.loaded.get(&full) {
                    let makes = |b: &Body| b.iter().any(|s| matches!(s.node, Node::Decl { .. } | Node::Edge(_) | Node::For { .. }));
                    if *old != scope && self.hoisted.get(&full).is_some_and(makes) {
                        let into = if *old == ROOT { "the top level".into() } else { format!("`{}`", self.m[*old].path) };
                        return fail("E213", &s.at, format!("`{path}` is already read into {into}, and a file is read once. To use its contents twice, make them a `module`"));
                    }
                    return Ok(());
                }
                self.loaded.insert(full.clone(), scope);
                if !self.maker.is_declared() || self.within {
                    return fail("E213", &s.at, "`include` belongs outside modules, patterns and environments");
                }
                if !self.hoisted.contains_key(&full) {
                    self.fetch(&full, scope == ROOT, self.including);
                    self.settle_kinds();
                }
                let Some(stmts) = self.hoisted.get(&full).cloned() else {
                    return fail("E212", &s.at, format!("can't find `{path}`"));
                };
                self.note(given_once(&stmts));
                self.including += 1;
                self.run(&stmts, scope, &Env::default(), folder(&full));
                self.including -= 1;
            }
            Node::Set { name, args, body } => self.set(s, name, args, body.as_deref(), scope, env, dir)?,
            _ => self.definition(s, scope, env, dir)?,
        }
        Ok(())
    }

    /// Reads a label, with its Markdown and maths.
    pub fn label(&mut self, e: &Expr, env: &Env) -> Result<Rich> {
        let s = text(e, self.cx(env))?;
        if !self.spend(s.len() / 100, &e.at) {
            return Ok(Rich::default());
        }
        let raw = self.maker.is_generated().then(|| s.clone());
        let r = rich::read(s, true).or_else(|w| fail("E223", &e.at, w))?;
        if let (Some(raw), false) = (raw, r.runs.is_empty()) {
            self.m.wrote.insert(r.clone(), raw);
        }
        self.spend(r.runs.len(), &e.at);
        r.runs.iter().filter_map(|r| r.cite.as_ref()).for_each(|k| self.refs.cite(k, &e.at));
        Ok(r)
    }

    /// Whether something at the top level has this name.
    pub fn taken(&self, name: &str) -> bool {
        self.names[0].contains_key(name)
    }

    pub fn add(&mut self, scope: Id, name: &str, kind: &str, at: &Span) -> Result<Id> {
        if self.m.elements.len() > MOST_ELEMENTS {
            self.steps.stop();
            return fail("E207", at, format!("this model has more than {MOST_ELEMENTS} elements"));
        }
        let id = Id(self.m.elements.len() as u32);
        let part = path_part(name);
        let path = if scope == ROOT { part } else { format!("{}.{part}", self.m[scope].path) };
        self.spend(path.len() / 100, at);
        self.m.elements.push(Element {
            path,
            name: name.into(),
            kind: kind.into(),
            base: self.m.kinds.base(kind),
            label: name.into(),
            parent: Some(scope),
            at: at.clone(),
            origin: self.maker.clone(),
            ..Element::default()
        });
        self.m[scope].children.push(id);
        self.names[scope.0 as usize].insert(name.into(), id);
        self.names.push(BTreeMap::new());
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    fn set(&mut self, s: &Stmt, name: &str, args: &[Expr], body: Option<&[Stmt]>, n: Id, env: &Env, dir: &str) -> Result<()> {
        let (at, top) = (&s.at, n == ROOT);
        if !top && self.property(at, name, args, body.is_some(), n, env)? {
            return Ok(());
        }
        // The main file has the last word, wherever its `include` is.
        if top && self.including > 0 && !self.viewing && ONCE.contains(&name) && self.own.contains(name) {
            return Ok(());
        }
        if !matches!(name, "style" | "theme" | "icon" | "picture" | "logo" | "ref" | "tag" | "evidence") {
            args.iter().for_each(|a| self.note_dotted(a, n, env));
        }
        let word = |a: &Expr| match &a.value {
            syntax::Value::Path(p) if p.len() == 1 && fixed(name, &p[0]) => Some(p[0].clone()),
            _ => None,
        };
        let v: Vec<String> = args.iter().map(|a| word(a).map_or_else(|| flat(a, self.cx(env)), Ok)).collect::<Result<_>>()?;
        self.spend(v.iter().map(String::len).sum::<usize>() / 100, at);
        const INSIDE: &[&str] = &[
            "label", "detail", "tip", "meta", "product", "icon", "tone", "status", "domain", "owner", "layer", "tag", "grain", "formula", "means", "unit", "at", "look", "shape",
            "picture",
        ];
        const SHARED: &[&str] = &["columns", "bands", "term", "entity", "class", "control", "ref", "view"];
        if self.viewing && SHARED.contains(&name) {
            let say = if name == "view" { "write `as layers` inside a named view".into() } else { format!("`{name}` is shared by every view, so it belongs outside them") };
            return fail("E213", at, say);
        }
        if self.adding != Some(true) && !matches!(name, "tag" | "ref" | "class" | "style") {
            self.unsaid(name, at, n)?;
        }
        if TOP.contains(&name) && !top {
            return fail("E213", at, format!("`{name}` belongs at the top level"));
        }
        if INSIDE.contains(&name) && top {
            return fail("E213", at, format!("`{name}` belongs inside an element"));
        }
        if name == "head" || name == "tail" {
            return fail("E213", at, format!("`{name}` goes in braces after a connection"));
        }
        if name == "use" && self.within {
            return fail("E213", at, "`use` belongs outside the environment, because one environment can't bring in another");
        }
        if name == "class" && !top {
            return self.mark(at, v, body.is_some(), n);
        }
        if name == "control" {
            return self.control(at, v, body.unwrap_or(&[]), env);
        }
        if matches!(name, "term" | "entity" | "class") {
            return self.word(at, name, &v, body.unwrap_or(&[]), env);
        }
        match name {
            "ref" if top => return self.refs.define(&v, body.is_some(), at),
            "ref" => return self.cite(at, v, body.is_some(), n),
            "style" if !top && body.is_some() => return fail("E213", at, "`style` with a block belongs at the top level"),
            "style" if !top => {
                self.m[n].styled.extend(v.iter().map(|_| at.clone()));
                self.m[n].style.names.extend(v);
                return Ok(());
            }
            "style" if body.is_none() => return fail("E214", at, "`style` needs a block here, such as `style dataset { look bar }`"),
            "theme" => return self.theme(at, v, body, env, dir),
            "style" | "interact" => return self.looks(s, env, dir),
            "as" if self.viewing && v.len() == 1 && body.is_none() => return self.set(s, "view as", args, body, n, env, dir),
            _ => {}
        }
        if !top {
            self.said.insert((n, name.into()), at.clone());
        }
        if (TOP.contains(&name) || INSIDE.contains(&name) || matches!(name, "layout" | "alt")) && (body.is_some() || v.is_empty()) {
            return fail("E214", at, format!("`{name}` takes a value, not a block"));
        }
        let many = matches!(name, "tag" | "grain" | "show" | "columns" | "bands" | "lines" | "at" | "footer");
        if (TOP.contains(&name) || INSIDE.contains(&name) || name == "alt") && !many && v.len() > 1 {
            return fail("E214", at, one_value(name, args, &v));
        }
        let one = v.first().cloned().unwrap_or_default();
        let name = if name == "view as" { "view" } else { name };
        match name {
            "use" => self.wanted = Some((one, at.clone())),
            "follow" => self.hold(at, env, crate::define::What::Follow(one)),
            "title" => self.m.ask.title = one,
            "caption" => self.m.ask.caption = one,
            "footer" if v.len() > 6 => return fail("E214", at, "`footer` takes 6 texts at most"),
            "footer" => self.m.ask.footer = v.into_iter().filter(|t| !t.trim().is_empty()).collect(),
            "legend" => self.m.ask.legend = Some(one_of(name, &one, at, LegendAt::read(&one), LegendAt::WORDS)?),
            "border" if one.starts_with('#') => {
                return fail("E205", at, format!("`border` can be on or off. Its colour is part of the theme, as in `theme clean {{ frame {{ border \"{one}\" }} }}`"));
            }
            "border" => {
                one_of(name, &one, at, matches!(one.as_str(), "on" | "off").then_some(()), &["on", "off"])?;
                self.m.ask.border = Some(one == "on");
            }
            "direction" => {
                // Mermaid's own names work too.
                let w = match one.as_str() {
                    "LR" => "right",
                    "TB" | "TD" => "down",
                    w => w,
                };
                self.m.ask.direction = Some(one_of(name, &one, at, Direction::read(w), Direction::WORDS)?);
            }
            "depth" if one == "all" => self.m.ask.depth = 0,
            "depth" => {
                self.m.ask.depth = whole(&one, at, name).map_err(|mut e| {
                    e.message += ", or `all`";
                    e
                })?
            }
            "labels" => self.m.ask.labels = Some(one_of(name, &one, at, Labels::read(&one), Labels::WORDS)?),
            "show" if one == "none" && v.len() == 1 => self.m.ask.show.clear(),
            "show" if v.iter().any(|x| x == "none") => return fail("E214", at, "`show none` lists nothing on the cards, so it goes on its own"),
            "show" => {
                let mut list = Vec::new();
                for x in &v {
                    let s = one_of(name, x, at, Show::read(x), &[Show::WORDS, &["none"]].concat())?;
                    if !list.contains(&s) {
                        list.push(s);
                    }
                }
                if list.contains(&Show::Columns) && list.contains(&Show::Keys) {
                    return fail("E215", at, "`show columns` already includes the keys, so use one or the other");
                }
                self.m.ask.show = list;
            }
            "view" if one == "focus" => (self.m.ask.view, self.wants) = (None, Some(at.clone())),
            "view" => {
                let near = [View::WORDS, &["focus"]].concat();
                self.m.ask.view = Some(one_of(name, &one, at, View::read(&one), &near)?);
                (self.wants, self.seats.view) = (None, at.clone());
            }
            "hops" => self.m.ask.hops = whole(&one, at, name)?,
            "columns" => {
                // Kept either way, so a board doesn't say it has none.
                self.m.ask.columns = v.clone();
                self.m.ask.columns = unique(name, v, at)?;
            }
            "bands" => (self.m.ask.bands, self.seats.bands) = (unique(name, v, at)?, at.clone()),
            "at" => drop(self.seats.at.insert(n, (unique(name, v, at)?, at.clone()))),
            // A view can show every line when its file doesn't.
            "lines" if v.len() == 1 && one == "all" => self.m.ask.lines.clear(),
            "lines" if v.iter().any(|l| l == "all") => return fail("E214", at, "`lines all` already shows every line, so leave out the others"),
            "lines" => {
                self.m.ask.lines = v.iter().map(|l| one_of(name, l, at, line(l), LINE_WORDS)).collect::<Result<_>>()?;
                self.m.ask.lines.sort_unstable();
                self.m.ask.lines.dedup();
            }
            "min_text" => match one.parse::<f64>() {
                Ok(p) if p > 0.0 && p.is_finite() => self.m.ask.min_text = Some(p),
                _ => return fail("E204", at, "`min_text` needs a size in points, such as `min_text 5`"),
            },
            "look" => self.m[n].style.look = Some(one_of(name, &one, at, Look::read(&one), Look::WORDS)?),
            "shape" => self.m[n].style.shape = Some(one_of(name, &one, at, Shape::read(&one), Shape::WORDS)?),
            "label" => self.m[n].label = self.label(&args[0], env)?,
            "detail" => self.m[n].detail = self.label(&args[0], env)?,
            "tip" => self.m[n].tip = self.label(&args[0], env)?,
            "meta" => self.m[n].meta = one,
            "product" => self.m[n].product = one,
            "icon" => {
                let file = one.starts_with("./") || one.starts_with("../");
                let icon = if file { self.beside(dir, one, at).unwrap_or_default() } else { one };
                // Said on the element, so it beats a style. Its kind's doesn't.
                (self.m[n].icon, self.m[n].style.icon) = (icon.clone(), icon);
            }
            "picture" => self.m[n].picture = self.beside(dir, one, at).map(|p| (p, at.clone())),
            "logo" => self.m.ask.logo = self.beside(dir, one, at).map(|p| (p, at.clone())),
            "alt" if top => self.m.ask.alt = Some((one, at.clone())),
            "alt" => self.m[n].alt = Some((one, at.clone())),
            "domain" => self.m[n].domain = one,
            "owner" => self.m[n].owner = one,
            "layer" => {
                one_of(name, &one, at, LAYERS.contains(&one.as_str()).then_some(()), LAYERS)?;
                self.m[n].layer = one;
            }
            "tone" => self.m[n].tone = Some(one_of(name, &one, at, Tone::read(&one), Tone::WORDS)?),
            "status" => self.m[n].status = Some(one_of(name, &one, at, Status::read(&one), Status::WORDS)?),
            "layout" => {
                (self.m[n].arrange, self.m[n].cols) = (Some(one_of(name, &one, at, Arrange::read(&one), Arrange::WORDS)?), 0);
                match v.len() {
                    1 => {}
                    2 if one == "grid" => self.m[n].cols = whole(&v[1], at, "layout grid")?,
                    _ => return fail("E214", at, "write the number of columns after grid, such as `layout grid 3`"),
                }
            }
            "tag" => {
                for t in v {
                    if self.once.insert((n, "tag", t.clone())) {
                        self.m[n].tags.push(t);
                    }
                }
            }
            "grain" => (self.m[n].grain, self.m[n].grain_at) = (unique(name, v, at)?, at.clone()),
            "formula" if one.trim().is_empty() => return fail("E214", at, "`formula` needs some words or SQL, such as `formula \"sum(amount)\"`"),
            "formula" => self.m[n].formula = one.split_whitespace().collect::<Vec<_>>().join(" "),
            "means" => (self.m[n].term, self.m[n].term_at) = (one, at.clone()),
            "unit" => self.m[n].unit = one,
            _ => {
                const REST: &[&str] = &["layout", "style", "ref", "class", "alt"];
                if !top {
                    let kind = self.m[n].kind.clone();
                    let own = self.m.kinds.props(&kind).into_iter().map(|p| p.name.as_str());
                    let near = closest(name, INSIDE.iter().chain(REST).copied().chain(own));
                    self.other_ways(name, &v, at)?;
                    if let [t] = &v[..]
                        && near.is_none()
                        && syntax::data_type(t)
                    {
                        return fail("E216", at, format!("`{name}` isn't a property of `{kind}`. A column has a colon, as in `{name}: {t}`"));
                    }
                    return Err(Box::new(Diagnostic::error("E216", at, format!("`{name}` isn't a property of `{kind}`")).suggest(near)));
                }
                self.other_ways(name, &v, at)?;
                const LINES: &[&str] = &["include", "only", "focus", "kind", "module", "environment", "trace", "rule", "pattern", "extend", "without", "moved", "waive"];
                let near = closest(name, TOP.iter().chain(REST).chain(LINES).copied());
                if near.is_none() {
                    return fail("E108", at, format!("`{name}` needs `= kind` to declare it, or an arrow to connect it"));
                }
                return Err(Box::new(Diagnostic::error("E216", at, format!("`{name}` isn't something a drawing can set")).suggest(near)));
            }
        }
        Ok(())
    }

    /// Says how to write a line that means something in another language, or
    /// that has its kind and its name the wrong way round.
    fn other_ways(&self, name: &str, v: &[String], at: &Span) -> Result<()> {
        if let Some(say) = syntax::habit(name) {
            return fail("E108", at, say);
        }
        match v.first() {
            Some(first) if self.m.kinds.get(name).is_some() || self.modules.contains_key(name) => {
                let own = !first.contains(|c| !syntax::word_char(c));
                let (own, label) = (if own { first.as_str() } else { "web" }, if own { v.get(1) } else { Some(first) });
                let label = label.map_or(String::new(), |l| format!(" \"{l}\""));
                fail("E108", at, format!("an element's name comes first, as in `{own} = {name}{label}`"))
            }
            Some(kind) if self.m.kinds.get(kind).is_some() || self.modules.contains_key(kind) => {
                let label = v.get(1).map_or(String::new(), |l| format!(" \"{l}\""));
                fail("E108", at, format!("an element is declared with `=`, as in `{name} = {kind}{label}`"))
            }
            _ => Ok(()),
        }
    }

    /// The name of a picture. A name with an ending is a file beside the
    /// source, `./` and its path in the project. Any other is in a pack.
    fn beside(&mut self, dir: &str, name: String, at: &Span) -> Option<String> {
        if !name.rsplit('/').next().is_some_and(|f| f.contains('.')) {
            return Some(name);
        }
        let full = join(dir, &name).map(|p| format!("./{p}"));
        if full.is_none() {
            self.bad.push(Diagnostic::warning("W203", at, format!("`{name}` is outside the project folder, so it isn't used")));
        }
        full
    }

    /// Pictures say nothing to someone who can't see them.
    fn pictures(&mut self) {
        let ask = &self.m.ask;
        let logo = ("the logo".to_string(), &ask.logo, &ask.alt);
        let all = self.m.elements[1..].iter().map(|e| (format!("the picture on `{}`", e.path), &e.picture, &e.alt));
        let bad: Vec<_> = std::iter::once(logo)
            .chain(all)
            .filter_map(|(what, picture, alt)| match (picture, alt) {
                (Some((_, at)), alt) if alt.as_ref().is_none_or(|a| a.0.trim().is_empty()) => {
                    Some(Diagnostic::warning("W204", at, format!("{what} needs words for people who can't see it, such as `alt \"What it shows\"`")))
                }
                (None, Some((_, at))) => Some(Diagnostic::warning("W204", at, "`alt` describes a `picture` or a `logo`, and there isn't one here")),
                _ => None,
            })
            .collect();
        self.bad.extend(bad);
    }

    /// `ref` in an element cites sources that are defined once for the file.
    fn cite(&mut self, at: &Span, v: Vec<String>, block: bool, n: Id) -> Result<()> {
        if block {
            return fail("E214", at, "`ref` in an element takes names, such as `ref runbook, policy`");
        }
        if v.iter().any(|k| !ref_name(k)) {
            return fail("E214", at, "define the source once at the top level with `ref name \"...\"`, then use its name here");
        }
        for k in v {
            self.refs.cite(&k, at);
            if self.once.insert((n, "ref", k.clone())) {
                self.m[n].refs.push(k);
            }
        }
        Ok(())
    }

    /// `theme dark`, `theme "brand.mermarch"`, and a block that changes parts of it.
    fn theme(&mut self, at: &Span, v: Vec<String>, body: Option<&[Stmt]>, env: &Env, dir: &str) -> Result<()> {
        if v.len() > 1 {
            return fail("E214", at, "`theme` takes one name");
        }
        if let Some(name) = v.into_iter().next() {
            self.m.ask.theme = Some((name, at.clone()));
        }
        if body.is_some_and(|b| !b.is_empty()) {
            self.m.ask.changed = Some(at.clone());
        }
        theme::once(body.unwrap_or(&[]), |name, args| match name {
            "style" | "interact" | "line" => None,
            "layer" | "font" => Some(format!("{name} {:?}", args.first().map(|a| &a.value))),
            _ => Some(name.into()),
        })?;
        for s in body.unwrap_or(&[]) {
            if !matches!(s.node, Node::Set { .. }) {
                return fail("E214", &s.at, "put `let`, `for` and `if` outside the theme block, or in a theme file");
            }
            let r = self.looks(s, env, dir);
            self.note(r);
        }
        Ok(())
    }

    /// `extend` adds to what's there. Only an environment changes it.
    pub fn unsaid(&self, name: &str, at: &Span, n: Id) -> Result<()> {
        match self.said.get(&(n, name.to_string())) {
            Some(old) => fail("E206", at, format!("`{name}` is already set on `{}` at {old}, and only an environment can change it", self.m[n].path)),
            None => Ok(()),
        }
    }
    pub fn say(&mut self, name: &str, at: &Span, n: Id) {
        self.said.insert((n, name.into()), at.clone());
    }

    /// `class pii` on an element or column.
    fn mark(&mut self, at: &Span, v: Vec<String>, block: bool, n: Id) -> Result<()> {
        if block || v.is_empty() {
            return fail("E214", at, "`class` in an element takes names, such as `class pii`. Define the class once at the top level");
        }
        for class in unique("class", v, at)? {
            if self.once.insert((n, "class", class.clone())) {
                let origin = self.maker.clone();
                self.m[n].classes.push(Mark { class, origin, at: at.clone() });
            }
        }
        Ok(())
    }

    /// One theme setting or style rule in the drawing itself.
    fn looks(&mut self, s: &Stmt, env: &Env, dir: &str) -> Result<()> {
        // A view that sets its own gets a copy of everything the file set.
        let shared = Arc::strong_count(&self.m.ask.styles) + Arc::strong_count(&self.m.ask.changes) > 2;
        if shared && !self.spend(4 * (self.m.ask.styles.len() + self.m.ask.changes.len()), &s.at) {
            return Ok(());
        }
        let ask = &mut self.m.ask;
        let mut read = theme::Read { changes: vec![], styles: std::mem::take(Arc::make_mut(&mut ask.styles)) };
        let r = theme::setting(s, Cx { env, steps: &self.steps, m: None, links: None, walls: None }, dir, &mut read);
        ask.styles = read.styles.into();
        for c in &read.changes {
            if let Change::Interact(k, v) = c {
                ask.interact.get_or_insert_with(Interact::default).set(k, v);
            }
        }
        Arc::make_mut(&mut ask.changes).extend(read.changes);
        r
    }

    /// Reads the settings inside a block such as a term's.
    pub fn settings(&mut self, body: &[Stmt], env: &Env, what: &str, allowed: &[&str], many: &[&str]) -> Result<BTreeMap<String, (Span, Vec<String>)>> {
        use std::collections::btree_map::Entry;
        let mut out: BTreeMap<String, (Span, Vec<String>)> = BTreeMap::new();
        for s in body {
            let say = |all: &[&str]| all.iter().filter(|a| **a != syntax::PARENT).copied().collect::<Vec<_>>().join(", ");
            let Node::Set { name, args, body: None } = &s.node else {
                return fail("E216", &s.at, format!("{what} can set {}", say(allowed)));
            };
            if !allowed.contains(&name.as_str()) {
                let near = closest(name, allowed.iter().copied());
                return Err(Box::new(Diagnostic::error("E216", &s.at, format!("{what} can set {}, not `{name}`", say(allowed))).suggest(near)));
            }
            let v: Vec<String> = args.iter().map(|a| flat(a, self.cx(env))).collect::<Result<_>>()?;
            if v.len() != 1 && !many.contains(&name.as_str()) {
                return fail("E214", &s.at, format!("`{name}` takes one value, put it in quotes"));
            }
            match out.entry(name.clone()) {
                Entry::Vacant(e) => drop(e.insert((s.at.clone(), v))),
                // A list grows. For anything else, the last one winning would
                // hide a disagreement.
                Entry::Occupied(mut e) if many.contains(&name.as_str()) => e.get_mut().1.extend(v),
                Entry::Occupied(e) => return fail("E206", &s.at, format!("`{name}` is already set at {}", e.get().0)),
            }
        }
        Ok(out)
    }

    fn word(&mut self, at: &Span, kind: &str, v: &[String], body: &[Stmt], env: &Env) -> Result<()> {
        if v.is_empty() || v.len() > 2 {
            return fail("E214", at, format!("write `{kind} name \"Label\" {{ ... }}`"));
        }
        let allowed: &[&str] = match kind {
            "term" => &["means", "owner", "also"],
            "entity" => &["means", "owner", "key", "domain", syntax::PARENT],
            _ => &["means", "owner"],
        };
        let mut got = self.settings(body, env, &format!("`{kind}`"), allowed, &["also", "key"])?;
        let mut take = |k: &str| got.remove(k).map(|x| x.1).unwrap_or_default();
        let (name, label, at) = (v[0].clone(), v.last().cloned().unwrap_or_default(), at.clone());
        let origin = self.maker.clone();
        let (means, owner, also, key) = (take("means").join(" "), take("owner").join(" "), take("also"), take("key"));
        let word = ["term", "entity", "class"].into_iter().find(|w| *w == kind).unwrap_or_default();
        self.define(word, &name, &at)?;
        match kind {
            "term" => self.m.terms.push(Term { name, label, means, owner, also, origin, at }),
            "entity" => {
                let (domain, parent) = (take("domain").join(" "), take(syntax::PARENT).concat());
                self.m.entities.push(Entity { name, label, means, owner, own_key: !key.is_empty(), vague: false, key, parent, domain, origin, at });
            }
            _ => self.m.classes.push(Class { name, label, means, owner, origin, at }),
        }
        Ok(())
    }

    /// Takes a name for something that isn't drawn.
    pub fn define(&mut self, word: &'static str, name: &str, at: &Span) -> Result<()> {
        if let Some(old) = self.defs.get(&(word, name.to_string())) {
            return fail("E208", at, format!("the {word} `{name}` is already defined at {old}"));
        }
        self.defs.insert((word, name.into()), at.clone());
        Ok(())
    }

    /// Catches `owner: finance` and `api: service`, which would make a column.
    /// Quotes around the name say that a column is what's meant.
    fn stray_colon(&self, f: &syntax::Column, at: &Span, n: Id) -> Result<()> {
        let Some(name) = syntax::as_word(&f.name) else { return Ok(()) };
        if !f.inside.is_empty() || f.key || f.entity.is_some() || !f.body.is_empty() || syntax::data_type(&f.word) || self.types.contains_key(&f.word) {
            return Ok(());
        }
        let own = |n: Id| self.m.kinds.prop(&self.m[n].kind, name).is_some();
        if syntax::is_setting(name) || own(n) {
            let column = if n == ROOT { String::new() } else { format!(". For a column, put its name in quotes, as in `\"{name}\": {}`", f.word) };
            return fail("E214", at, format!("a setting has no colon, so write `{name} {}`{column}", f.word));
        }
        if self.m.kinds.get(&f.word).is_some() || self.modules.contains_key(&f.word) {
            return fail("E108", at, format!("a colon makes a column. To declare an element, write `{name} = {}`", f.word));
        }
        Ok(())
    }

    fn field(&mut self, s: &Stmt, f: &syntax::Column, n: Id, env: &Env) -> Result<()> {
        self.stray_colon(f, &s.at, n)?;
        let f = &self.typed(f, &s.at, env)?;
        let name = flat(&f.name, self.cx(env))?;
        if n == ROOT {
            return fail("E213", &s.at, format!("the column `{name}` needs to be inside a dataset"));
        }
        if name.trim().is_empty() {
            return fail("E107", &s.at, "a column needs a name");
        }
        let key = name.to_lowercase();
        // An environment can change a column, once.
        let old = (!self.once.insert((n, "column", key.clone()))).then(|| self.m[n].fields.iter().position(|f| f.name.to_lowercase() == key)).flatten();
        if let Some(k) = old
            && !(self.adding == Some(true) && self.m[n].fields[k].at != s.at && self.swapped.insert((n, format!("column {key}"))))
        {
            return fail("E208", &s.at, format!("`{}` already has a column called `{}`, at {}", self.m[n].path, self.m[n].fields[k].name, self.m[n].fields[k].at));
        }
        // These name other columns, which may come later.
        let (from, body): (Vec<&Stmt>, Vec<&Stmt>) = f.body.iter().partition(|s| matches!(&s.node, Node::Set { name, .. } if name == "from"));
        // `from none` says the pipeline makes it, so nothing upstream reaches it.
        let none = |e: &Expr| matches!(&e.value, syntax::Value::Path(p) if p.len() == 1 && p[0] == "none");
        let (made, from): (Vec<&Stmt>, Vec<&Stmt>) = from.into_iter().partition(|s| matches!(&s.node, Node::Set { args, .. } if args.iter().any(none)));
        if let (Some(s), false) = (made.first(), from.is_empty() && made.iter().all(|s| matches!(&s.node, Node::Set { args, .. } if args.iter().all(none)))) {
            return fail("E214", &s.at, format!("`{name}` can't come from nothing and from something"));
        }
        let made = !made.is_empty();
        let body: Vec<Stmt> = body.into_iter().cloned().collect();
        let mut field = self.column(f, name, &body, env, &s.at)?;
        field.made = made;
        let k = old.unwrap_or(self.m[n].fields.len());
        if let Some(e) = &f.entity
            && let syntax::Value::Str(p) = &e.value
            && let [syntax::Part::Text(t)] = &p[..]
            && let Some(Val::S(v)) = env.get(t.as_str())
        {
            self.pointed.push((n, k, v.to_string()));
        }
        if old.is_some() {
            let now = std::mem::take(&mut self.m[n].fields[k]);
            let said: BTreeSet<&str> = f.body.iter().filter_map(|s| if let Node::Set { name, .. } = &s.node { Some(name.as_str()) } else { None }).collect();
            if said.contains("from") {
                self.unhold(n, k);
            }
            self.m[n].fields[k] = changed(now, field, &said);
        } else {
            self.m[n].fields.push(field);
        }
        for f in from {
            let Node::Set { args, body: None, .. } = &f.node else { return fail("E214", &f.at, "`from` takes the names of columns, such as `from erp.invoices.id`") };
            self.hold_in(&f.at, n, env, crate::define::What::From { field: k, of: args.clone() });
        }
        Ok(())
    }

    /// Reads what a column's braces say, apart from where it comes from.
    pub fn column(&mut self, f: &syntax::Column, name: String, body: &[Stmt], env: &Env, at: &Span) -> Result<Field> {
        let entity = f.entity.as_ref().map(|e| flat(e, self.cx(env))).transpose()?.unwrap_or_default();
        if let Some(s) = body.iter().find(|s| matches!(&s.node, Node::Set { name, .. } if name == "key")) {
            return fail("E216", &s.at, format!("`key` goes after the type and not in braces, as in `{}: {} key`", crate::eval::path_part(&name), f.kind));
        }
        // Any word can be a type, so only one close to a declared one is odd.
        if !self.types.contains_key(&f.word) && !crate::checks::usual(&f.word) && f.word.chars().count() > 3 {
            let near = closest(&f.word, self.types.keys().map(String::as_str).filter(|t| t.chars().next() == f.word.chars().next()));
            if near.is_some() {
                self.bad.push(Diagnostic::warning("W201", at, format!("no type is called `{}`, so it's read as it stands", f.word)).suggest(near));
            }
        }
        const WORDS: &[&str] = &["unit", "means", "note", "null", "values", "balance", "class", "from", "how", "masks", "watermark"];
        let mut got = self.settings(body, env, "a column", WORDS, &["values", "class", "masks"])?;
        let class_at = got.get("class").map(|x| x.0.clone());
        for (word, (at, v)) in &mut got {
            *v = unique(word, std::mem::take(v), at)?;
        }
        if let (Some((at, classes)), Some((_, masks))) = (got.get("class"), got.get("masks"))
            && let Some(x) = classes.iter().find(|c| masks.contains(c))
        {
            return fail("E214", at, format!("`{name}` has the class `{x}` and masks it. Keep `masks {x}` if the data is hidden here, or `class {x}` if it isn't"));
        }
        let mut take = |k: &str| got.remove(k).map(|x| x.1).unwrap_or_default();
        let mut yes = [false; 2];
        for (y, word) in yes.iter_mut().zip(["balance", "watermark"]) {
            let v = take(word).join("");
            if !matches!(v.as_str(), "" | "yes" | "no") {
                return fail("E205", at, format!("`{word}` can be yes or no"));
            }
            *y = v == "yes";
        }
        let class_at = class_at.unwrap_or_default();
        let origin = &self.maker;
        let classes = take("class").into_iter().map(|class| Mark { class, origin: origin.clone(), at: class_at.clone() }).collect();
        // `null no` says it's never empty, which is how a column starts out.
        let null = take("null").join("");
        let null = if null.eq_ignore_ascii_case("no") { String::new() } else { null };
        Ok(Field {
            name,
            kind: f.kind.clone(),
            key: f.key,
            entity,
            unit: take("unit").join(""),
            term: take("means").join(""),
            note: take("note").join(""),
            maybe: false,
            null,
            values: take("values"),
            balance: yes[0],
            watermark: yes[1],
            classes,
            how: take("how").join(""),
            masks: take("masks"),
            from: vec![],
            made: false,
            lost: vec![],
            at: at.clone(),
        })
    }

    /// Where a name starts: a variable that holds an element, or the first
    /// match in this scope and then outwards.
    fn first(&self, name: &str, plain: bool, scope: Id, env: &Env) -> Option<Id> {
        if plain && let Some(Val::E(i)) = env.get(name) {
            return Some(*i);
        }
        let mut at = Some(scope);
        while let Some(s) = at {
            if let Some(&n) = self.names[s.0 as usize].get(name) {
                return Some(n);
            }
            // A module sees only what it makes and what it's given.
            at = self.m[s].parent.filter(|_| self.maker.is_declared() || !self.walls.contains(&s));
        }
        None
    }

    /// Follows a name as far as it goes, and gives what's left of it.
    #[allow(clippy::type_complexity)]
    pub fn follow(&self, r: &Ref, scope: Id, env: &Env) -> Result<(Vec<String>, Option<(Id, usize)>)> {
        let mut names: Vec<String> = r.segs.iter().map(|s| seg_name(s, self.cx(env))).collect::<Result<_>>()?;
        let plain = r.segs[0].index.is_empty();
        let (mut start, mut done) = (self.first(&names[0], plain, scope, env), 1);
        // A variable with an element's name in it works as that name would.
        if let (None, true, Some(v)) = (start, plain, env.get(&names[0])) {
            let mut v = v;
            while let Val::R(fields, _) = v
                && let Some(x) = names.get(done).and_then(|n| fields.get(n))
            {
                (v, done) = (x, done + 1);
            }
            match v {
                Val::E(i) => start = Some(*i),
                Val::S(s) => {
                    let mut all = path_parts(s);
                    if all.iter().all(|p| !p.trim().is_empty()) {
                        all.extend(names.drain(done..));
                        (names, done) = (all, 1);
                        start = self.first(&names[0], false, scope, env);
                    }
                }
                _ => {}
            }
        }
        let Some(mut n) = start else { return Ok((names, None)) };
        for (i, name) in names.iter().enumerate().skip(done) {
            match self.names[n.0 as usize].get(name) {
                Some(&c) => n = c,
                None => return Ok((names, Some((n, i)))),
            }
        }
        let all = names.len();
        Ok((names, Some((n, all))))
    }

    /// Something from outside the module that's running, by the same name.
    fn beyond(&self, name: &str, scope: Id) -> bool {
        let up = |s: &Id| self.m[*s].parent;
        !self.maker.is_declared() && std::iter::successors(Some(scope), up).any(|s| self.names[s.0 as usize].contains_key(name))
    }

    /// One of the elements that a loop made with this name and a key.
    fn keyed(&self, name: &str, scope: Id) -> Option<&str> {
        let start = format!("{name}[");
        let one = |s: Id| self.names[s.0 as usize].range(start.clone()..).next().map(|x| x.0.as_str()).filter(|n| n.starts_with(&start));
        std::iter::successors(Some(scope), |s| self.m[*s].parent).find_map(one)
    }

    /// Whether an arrow that hasn't been drawn yet will make a box for this.
    pub fn arrowed(&self, name: &str) -> bool {
        use crate::syntax::{Part, Value};
        let is = |r: &Ref| matches!(&r.segs[..], [s] if s.index.is_empty() && matches!(&s.name.value, Value::Str(p) if matches!(&p[..], [Part::Text(t)] if t == name)));
        self.edges.iter().any(|p| is(&p.link.from) || p.link.hops.iter().any(|h| is(&h.to)))
    }

    pub fn resolve(&mut self, r: &Ref, scope: Id, env: &Env, create: bool) -> Result<Id> {
        let (names, found) = self.follow(r, scope, env)?;
        if let Some((n, used)) = found {
            if used == names.len() {
                return Ok(n);
            }
            if let Some(one) = self.keyed(&names[used], n) {
                return fail("E217", &r.at, format!("`{}` was made by a loop, so say which one, such as `{}.{one}`", names[used], self.m[n].path));
            }
            let (e, name) = (&self.m[n], &names[used]);
            let near = near(&mut self.hunts, name, e.children.len(), e.children.iter().map(|&c| self.m[c].name.as_str()));
            return Err(Box::new(Diagnostic::error("E217", &r.at, format!("`{}` has nothing inside it called `{name}`", e.path)).suggest(near)));
        }
        if names.len() == 1 && self.is_entity(&names[0]) {
            return fail("E217", &r.at, format!("`{}` is an entity, and this needs the name of an element", names[0]));
        }
        if let Some(one) = self.keyed(&names[0], scope) {
            return fail("E217", &r.at, format!("`{}` was made by a loop, so say which one, such as `{one}`", names[0]));
        }
        // What the variable holds, when it isn't a name.
        let var = seg_name(&r.segs[0], self.cx(env))?;
        if let Some(v) = env.get(&var).filter(|v| r.segs[0].index.is_empty() && names[0] == var && !matches!(v, Val::S(s) if **s == *var)) {
            return fail("E217", &r.at, format!("`{var}` is {}, and this needs the name of an element", v.what()));
        }
        let out = self.beyond(&names[0], scope);
        let near = near(&mut self.hunts, &names[0], self.m.elements.len(), self.m.elements[1..].iter().map(|e| e.name.as_str()));
        let same = near.as_ref().is_some_and(|n| n.to_lowercase() == names[0].to_lowercase());
        // The same name again is no help, so say how to reach it instead.
        let near = near.filter(|_| !out);
        // The name exists, but inside something that has to be named too.
        let near = near.map(|n| self.m.elements[1..].iter().find(|e| n == names[0] && e.name == n).map_or(n, |e| e.path.clone()));
        const REACH: &str = "A module sees only what it makes and what it's given";
        if create && names.len() == 1 && !names[0].contains('[') {
            if out {
                let say = format!("`{0}` is new here, because the other `{0}` is outside this module. {REACH}, so add `given {0}: element` and pass it in", names[0]);
                self.bad.push(Diagnostic::warning("W201", &r.at, say));
            } else if near.is_some() && (same || names[0].chars().count() > 3) {
                self.bad.push(Diagnostic::warning("W201", &r.at, format!("`{}` is new here", names[0])).suggest(near));
            }
            return self.add(scope, &names[0], "box", &r.at);
        }
        let inside = !self.maker.is_declared() && scope != ROOT;
        let why = if out {
            format!(". {REACH}, so add `given {}: element` and pass it in", names[0])
        } else if inside {
            format!(". {REACH}")
        } else if names.len() == 1 && self.arrowed(&names[0]) {
            format!(". An arrow names it, and its box comes later, so declare it first, as in `{} = app`", names[0])
        } else {
            String::new()
        };
        Err(Box::new(Diagnostic::error("E217", &r.at, format!("nothing here is called `{}`{why}", names.join("."))).suggest(near)))
    }

    pub fn is_entity(&self, name: &str) -> bool {
        !self.m.entities.is_empty() && self.defs.contains_key(&("entity", name.to_string()))
    }

    /// Reads a connection between entities, which says what they have to do
    /// with each other. It's one when every name is an entity's, and either
    /// they aren't all drawn as well or the arrow says something that only
    /// entities can. False means it's between elements.
    fn relate(&mut self, p: &Pending) -> Result<bool> {
        let link = &*p.link;
        let (mut names, mut all, mut drawn, mut stray) = (Vec::new(), true, true, None);
        if !self.m.entities.is_empty() {
            for r in std::iter::once(&link.from).chain(link.hops.iter().map(|h| &h.to)) {
                let (found, at) = self.follow(r, p.scope, &p.env)?;
                let is = at.is_some_and(|x| x.1 == found.len());
                let entity = found.len() == 1 && self.is_entity(&found[0]);
                if entity && !is {
                    stray.get_or_insert(found[0].clone());
                }
                (all, drawn) = (all && entity, drawn && is);
                names.push((found.join("."), is, entity, &r.at));
            }
        }
        let special = link.hops.iter().any(|h| h.verb.is_some() || h.ratio.is_some());
        if !(all && !names.is_empty() && (!drawn || special || link.hops.iter().any(|h| relation(&h.relation).is_none()))) {
            if let Some(entity) = stray {
                // Leaving it to make a box would hide what was meant.
                let other = names.iter().find(|n| !n.2);
                if let Some((name, false, _, at)) = other {
                    let near = near(&mut self.hunts, name, self.m.entities.len(), self.m.entities.iter().map(|e| e.name.as_str()));
                    return Err(Box::new(Diagnostic::error("E222", at, format!("there's no entity called `{name}`, and `{entity}` is one")).suggest(near)));
                }
                let name = other.map_or("", |n| &n.0);
                let say = format!(
                    "`{entity}` is an entity and `{name}` is an element, so an arrow can't join them. Point a column of `{name}` at it, as in `{entity}_id: string -> {entity}`"
                );
                return fail("E229", &p.at, say);
            }
            if special {
                return fail("E219", &p.at, "words in quotes inside an arrow are for entities. Between elements, name a relation such as `-[writes]->` and put a label at the end");
            }
            return Ok(false);
        }
        let mut means = String::new();
        for s in &link.props {
            match &s.node {
                Node::Set { name, args, body: None } if name == "means" && args.len() == 1 => means = flat(&args[0], self.cx(&p.env))?,
                _ => return fail("E216", &s.at, "a connection between entities can only set `means`"),
            }
        }
        for (i, h) in link.hops.iter().enumerate() {
            let (mut from, mut to) = (&names[i].0, &names[i + 1].0);
            match h.arrow {
                Arrow::Right => {}
                Arrow::Left => std::mem::swap(&mut from, &mut to),
                _ => return fail("E229", &p.at, format!("say what `{from}` does to `{to}` in one direction, such as `{from} -[places \"one to many\"]-> {to}`")),
            }
            let inside = match &h.verb {
                Some(v) => flat(v, self.cx(&p.env))?,
                None => h.relation.replace('_', " "),
            };
            // How many can stand alone, and the review then asks for a verb.
            let alone = Ratio::read(&inside).filter(|_| h.verb.is_some() && h.ratio.is_none());
            let inside = if alone.is_some() { String::new() } else { inside };
            let label = h.label.as_ref().map(|l| flat(l, self.cx(&p.env))).transpose()?.unwrap_or_default();
            if !inside.is_empty() && !label.is_empty() {
                return fail("E214", &p.at, format!("this says both `{inside}` and `{label}`. Keep the verb in the arrow, and put the rest in `means`"));
            }
            let verb = if inside.is_empty() { label } else { inside };
            let ratio = match &h.ratio {
                Some(r) => {
                    let v = flat(r, self.cx(&p.env))?;
                    Some(one_of("how many", &v, &r.at, Ratio::read(&v), Ratio::WORDS)?)
                }
                None => alone,
            };
            let old = (from.clone(), to.clone(), verb.clone());
            let (from, to) = (from.clone(), to.clone());
            if let Some(was) = self.related.insert(old, p.at.clone()) {
                return fail("E208", &p.at, format!("`{from}` and `{to}` are already joined this way at {was}"));
            }
            self.m.relationships.push(Relationship { from, to, verb, ratio, means: means.clone(), origin: p.maker.clone(), at: p.at.clone() });
        }
        Ok(true)
    }

    fn connect(&mut self, p: &Pending) -> Result<()> {
        if self.relate(p)? {
            return Ok(());
        }
        let link = &*p.link;
        let mut labels = Vec::new();
        for h in &link.hops {
            labels.push(match &h.label {
                Some(e) => self.label(e, &p.env)?,
                None => Rich::default(),
            });
        }
        let (mut head, mut tail, mut status) = (None, None, None);
        let (mut tip, mut weight, mut volume) = (Rich::default(), 0, (0.0, String::new()));
        once(&link.props, |name, _| Some(name.into()))?;
        const ONLY: &str = "a connection can only set `head`, `tail`, `tip`, `status`, `weight` and `volume`";
        for s in &link.props {
            let Node::Set { name, args, body: None } = &s.node else {
                return fail("E216", &s.at, ONLY);
            };
            if args.len() != 1 {
                return fail("E214", &s.at, format!("`{name}` takes one value"));
            }
            if name == "tip" {
                tip = self.label(&args[0], &p.env)?;
                continue;
            }
            let v = flat(&args[0], self.cx(&p.env))?;
            match name.as_str() {
                "head" => head = Some(one_of(name, &v, &s.at, End::read(&v), End::WORDS)?),
                "tail" => tail = Some(one_of(name, &v, &s.at, End::read(&v), End::WORDS)?),
                "status" => status = Some(one_of(name, &v, &s.at, Status::read(&v), Status::WORDS)?),
                "weight" => match v.parse() {
                    Ok(w @ 1..=5) => weight = w,
                    _ => return fail("E204", &s.at, "`weight` needs a whole number from 1 to 5"),
                },
                "volume" => {
                    volume =
                        amount(&v).ok_or_else(|| Box::new(Diagnostic::error("E218", &s.at, format!("`volume` needs an amount above zero, such as \"40 GB/day\", not `{v}`"))))?
                }
                _ => return fail("E216", &s.at, ONLY),
            }
        }
        self.not_columns(p)?;
        let mut from = self.resolve(&link.from, p.scope, &p.env, true)?;
        for (i, h) in link.hops.iter().enumerate() {
            let to = self.resolve(&h.to, p.scope, &p.env, true)?;
            let Some(mut line) = relation(&h.relation) else {
                if let Some((r, true)) = relation_word(&h.relation) {
                    let (a, b) = (&self.m[from].path, &self.m[to].path);
                    return fail("E219", &p.at, format!("`{}` is `{}` read from the other end, so turn it round: `{b} -[{}]-> {a}`", h.relation, r.name, r.name));
                }
                let near = closest(&h.relation, RELATIONS.iter().map(|r| r.name).filter(|r| !r.is_empty()));
                return Err(Box::new(Diagnostic::error("E219", &p.at, format!("there's no relation called `{}`", h.relation)).suggest(near)));
            };
            if h.relation == "addresses" {
                return fail("E219", &p.at, "a decision says what it's for itself, such as `adr1 = decision { addresses nfr4 }`, so there's no need for a connection");
            }
            if self.is_gone(from) || self.is_gone(to) {
                from = to;
                continue;
            }
            if self.m.within(from, to) || self.m.within(to, from) {
                let (a, b) = (&self.m[from].path, &self.m[to].path);
                if from == to {
                    return fail("E220", &p.at, format!("`{a}` can't connect to itself"));
                }
                return fail("E220", &p.at, format!("`{a}` can't connect to `{b}`, because one is inside the other"));
            }
            let mut relation = h.relation.clone();
            let (start, end) = if h.arrow == Arrow::Left { (to, from) } else { (from, to) };
            if !relation.is_empty() {
                self.check_ends(&relation, start, end, h.arrow == Arrow::Both, &p.at);
            } else if matches!(h.arrow, Arrow::Left | Arrow::Right)
                && let Some(r) = self.meant(start, end, &p.at)
            {
                (relation, line) = (r.name.into(), r.line);
            }
            let usual = line.head();
            let (a, b, mut hd, mut tl, both) = match h.arrow {
                Arrow::Right => (from, to, usual, End::None, false),
                Arrow::Left => (to, from, usual, End::None, false),
                Arrow::Both => (from, to, usual, usual, true),
                Arrow::Plain => (from, to, End::None, End::None, true),
            };
            hd = head.unwrap_or(hd);
            tl = tail.unwrap_or(tl);
            self.m.edges.push(Edge {
                from: a,
                to: b,
                relation,
                line,
                label: std::mem::take(&mut labels[i]),
                head: hd,
                tail: tl,
                both,
                tip: tip.clone(),
                weight,
                volume: volume.0,
                unit: volume.1.clone(),
                count: 1,
                rows: (None, None),
                status,
                origin: self.maker.clone(),
                at: p.at.clone(),
            });
            from = to;
        }
        Ok(())
    }

    /// The relation a plain arrow stands for, when its two kinds allow just one
    /// and it isn't a request.
    fn meant(&mut self, from: Id, to: Id, at: &Span) -> Option<&'static Relation> {
        let (a, b) = (&self.m[from], &self.m[to]);
        if [a, b].iter().any(|e| matches!(e.base, "box" | "group")) {
            return None;
        }
        // Someone using a system is asking it for something.
        let person = |e: &Element| ["person", "team"].iter().any(|k| self.m.kinds.is(&e.kind, k));
        if person(a) && !self.m.kinds.is(&b.kind, "role") {
            return None;
        }
        let key = (a.kind.clone(), b.kind.clone());
        let all = self.pairs.entry(key).or_insert_with_key(|k| self.m.kinds.between(&k.0, &k.1));
        if self.options.strict && all.len() > 1 {
            let names: Vec<String> = all.iter().map(|r| format!("`-[{}]->`", r.name)).collect();
            let say = format!("this arrow could mean {}, so name one", names.join(" or "));
            self.bad.push(Diagnostic::warning("W602", at, say));
        }
        match all[..] {
            [r] if r.line != Line::Request => Some(r),
            _ => None,
        }
    }

    /// Two columns can't be joined by an arrow, because `from` says that.
    fn not_columns(&self, p: &Pending) -> Result<()> {
        let mut found = Vec::new();
        for r in std::iter::once(&p.link.from).chain(p.link.hops.iter().map(|h| &h.to)) {
            let (names, at) = self.follow(r, p.scope, &p.env)?;
            let column = at.filter(|(_, used)| used + 1 == names.len()).and_then(|(i, used)| self.m[i].field(&names[used]).map(|f| (i, f)));
            found.push((column, &r.at));
        }
        let Some(((i, f), at)) = found.iter().find_map(|(c, at)| c.map(|c| (c, *at))) else { return Ok(()) };
        let path = |i: Id, f: &Field| format!("{}.{}", self.m[i].path, path_part(&f.name));
        let how = match &found[..] {
            [(Some((a, x)), _), (Some((b, y)), _)] => {
                let ((a, x), (b, y)) = if p.link.hops[0].arrow == Arrow::Left { ((b, y), (a, x)) } else { ((a, x), (b, y)) };
                format!(". In `{}`, write `{}: {} {{ from {} }}`", self.m[*b].path, path_part(&y.name), y.kind, path(*a, x))
            }
            _ => format!(". Connect `{}`, and say which columns with `from`", self.m[i].path),
        };
        fail("E217", at, format!("`{}` is a column, and an arrow joins elements{how}", path(i, f)))
    }

    fn check_ends(&mut self, name: &str, from: Id, to: Id, both: bool, at: &Span) {
        let Some(r) = relation_named(name).filter(|r| r.tight) else { return };
        let fits = |i: Id, ends| self.m.kinds.fits(&self.m[i].kind, ends);
        if both && fits(from, r.from) && fits(to, r.to) && !(fits(to, r.from) && fits(from, r.to)) {
            let (a, b) = (&self.m[from].path, &self.m[to].path);
            let say = format!("`{name}` goes one way, and `{b}` can't start it. Write `{a} -[{name}]-> {b}`");
            self.bad.push(Diagnostic::warning("W601", at, say));
            return;
        }
        for (i, ends, word) in [(from, r.from, "start"), (to, r.to, "end")] {
            let e = &self.m[i];
            if !self.m.kinds.fits(&e.kind, ends) {
                let say = format!("`{name}` should {word} at {}, and `{}` is `{}`", ends.join(" or "), e.path, e.kind);
                self.bad.push(Diagnostic::warning("W601", at, say));
            }
        }
    }

    /// Settles every `row` and `column`. Members move next to each other,
    /// because every view reads order from the order of declaration.
    fn place(&mut self) {
        let new = std::mem::take(&mut self.rules);
        if new.is_empty() {
            return;
        }
        let mut ruled = std::mem::take(&mut self.ruled);
        for p in new {
            self.maker = p.maker.clone();
            let r = self.rule(&p, &mut ruled);
            self.note(r);
        }
        self.maker = Origin::Declared;
        let ups: BTreeSet<Id> = self.m.rules.iter().filter_map(|r| self.m[r.members[0]].parent).collect();
        for up in ups {
            let (mut kids, mut done) = (Vec::new(), BTreeSet::new());
            for &c in &self.m[up].children {
                match ruled.get(&c) {
                    None => kids.push(c),
                    Some(&(rule, _)) if done.insert(rule) => kids.extend(&self.m.rules[rule].members),
                    _ => {}
                }
            }
            self.m[up].children = kids;
        }
        self.ruled = ruled;
    }

    fn rule(&mut self, p: &Placing, ruled: &mut BTreeMap<Id, (usize, Span)>) -> Result<()> {
        let word = if p.row { "row" } else { "column" };
        let mut members: Vec<Id> = Vec::new();
        let mut seen = BTreeSet::new();
        for r in p.refs.iter() {
            let n = self.resolve(r, p.scope, &p.env, false)?;
            let path = &self.m[n].path;
            if !seen.insert(n) {
                return fail("E221", &r.at, format!("`{path}` is in this {word} twice"));
            }
            if let Some((_, old)) = ruled.get(&n) {
                return fail("E221", &r.at, format!("`{path}` already has a place, set at {old}"));
            }
            if let Some(&first) = members.first()
                && self.m[first].parent != self.m[n].parent
            {
                return fail("E221", &r.at, format!("`{}` and `{path}` are in different containers, so they can't share a {word}", self.m[first].path));
            }
            members.push(n);
        }
        ruled.extend(members.iter().map(|&n| (n, (self.m.rules.len(), p.at.clone()))));
        self.m.rules.push(Rule { row: p.row, members, at: p.at.clone() });
        Ok(())
    }

    pub fn pick_now(&mut self, at: &Span, focus: bool, refs: &[Ref], env: &Env) -> Result<()> {
        self.pick(&Picking { at: at.clone(), focus, refs: refs.to_vec(), env: env.clone(), from: Writer::Main })
    }

    /// Notes a fault in what the file itself asks to see. Named views can ask
    /// for something else, so what an environment leaves out has to wait.
    pub fn file_asks(&mut self, word: &'static str, r: Result<()>) {
        match r {
            Err(e) if std::mem::take(&mut self.absent) => self.lost.push((word, e)),
            r => self.note(r),
        }
    }

    /// An `only` with nothing left in it, which would draw everything.
    pub fn hollow(&self) -> Option<Box<Diagnostic>> {
        let at = self.asked.get("only").filter(|_| self.m.ask.only.is_empty())?;
        let env = self.m.env.as_ref()?;
        Some(Box::new(Diagnostic::error("E217", at, format!("the environment `{env}` leaves out everything `only` names, so there's nothing to draw"))))
    }

    /// `layout` places what's inside, so it does nothing for a single card.
    fn empty_layouts(&mut self) {
        let all = self.m.walk(ROOT).into_iter();
        // A loop can leave a group empty, and that's no mistake.
        let idle = all.filter(|&i| self.m[i].arrange.is_some() && self.names[i.0 as usize].is_empty() && self.m[i].base != "group");
        let bad: Vec<_> = idle
            .map(|i| {
                let at = self.said.get(&(i, "layout".to_string())).unwrap_or(&self.m[i].at);
                Diagnostic::warning("W401", at, format!("`layout` arranges what's inside a container, and `{}` holds nothing", self.m[i].path))
            })
            .collect();
        self.bad.extend(bad);
    }

    fn pick(&mut self, p: &Picking) -> Result<()> {
        if let ([one], false) = (&p.refs[..], p.focus)
            && matches!(&one.segs[..], [s] if s.index.is_empty() && text(&s.name, self.cx(&p.env))? == "all")
            && !self.taken("all")
        {
            self.m.ask.only.clear();
            self.asked.remove("only");
            return Ok(());
        }
        self.asked.insert(if p.focus { "focus" } else { "only" }, p.at.clone());
        for r in &p.refs {
            let id = self.resolve(r, ROOT, &p.env, false)?;
            if self.is_gone(id) {
                if p.focus {
                    return self.left_out(id, &r.at);
                }
                continue;
            }
            if p.focus {
                self.m.ask.focus = Some(id);
            } else {
                self.m.ask.only.push(id);
            }
        }
        Ok(())
    }

    fn inherit(&mut self, p: Id) {
        let layers = self.m.kinds.clone();
        let mut todo = vec![p];
        while let Some(p) = todo.pop() {
            let (domain, owner) = (self.m[p].domain.clone(), self.m[p].owner.clone());
            for c in self.m[p].children.clone() {
                // An element that says `owner ""` has none, whatever it's in.
                let [no_domain, no_owner] = ["domain", "owner"].map(|w| self.said.contains_key(&(c, w.to_string())));
                let n = &mut self.m[c];
                if n.domain.is_empty() && !no_domain {
                    n.domain = domain.clone();
                }
                if n.domain.is_empty() && !no_domain && p == ROOT && !n.is_leaf() {
                    n.domain = n.label.plain.replace('\n', " ");
                }
                if n.owner.is_empty() && !no_owner {
                    n.owner = owner.clone();
                }
                if n.layer.is_empty() {
                    n.layer = layers.layer(&n.kind).into();
                }
                todo.push(c);
            }
        }
    }

    /// Checks that columns, grains and metrics point at things that exist.
    fn names(&mut self) {
        let m = &self.m;
        let terms: BTreeSet<&str> = m.terms.iter().map(|t| t.name.as_str()).collect();
        let entities: BTreeSet<&str> = m.entities.iter().map(|t| t.name.as_str()).collect();
        let wrong = |hunts: &mut usize, all: &BTreeSet<&str>, what: &str, name: &str, at: &Span| {
            (!name.is_empty() && !all.contains(name))
                .then(|| Diagnostic::error("E222", at, format!("there's no {what} called `{name}`")).suggest(near(hunts, name, all.len(), all.iter().copied())))
        };
        let mut bad = Vec::new();
        for n in &m.entities {
            bad.extend(wrong(&mut self.hunts, &entities, "entity", &n.parent, &n.at));
        }
        let classes: BTreeSet<&str> = m.classes.iter().map(|t| t.name.as_str()).collect();
        for i in m.walk(ROOT) {
            let (n, none) = (&m[i], self.first("none", false, i, &Env::default()));
            for c in n.classes.iter().chain(n.fields.iter().flat_map(|f| &f.classes)) {
                bad.extend(wrong(&mut self.hunts, &classes, "class", &c.class, &c.at));
            }
            for (c, f) in n.fields.iter().flat_map(|f| f.masks.iter().map(move |c| (c, f))) {
                bad.extend(wrong(&mut self.hunts, &classes, "class", c, &f.at));
            }
            bad.extend(wrong(&mut self.hunts, &terms, "term", &n.term, &n.term_at));
            for f in &n.fields {
                if !f.from.is_empty() && f.from.iter().all(|t| m[t.element].path == n.path && t.column.as_ref() == Some(&f.name)) {
                    let name = path_part(&f.name);
                    bad.push(Diagnostic::error("E220", &f.at, format!("`{}.{name}` can't come from itself. Name its source, or write `from none` if it's made here", n.path)));
                }
                if f.made && none.is_some() {
                    let say = "`from none` says a column has no source, but something here is called `none`. Give that another name";
                    bad.push(Diagnostic::error("E214", &f.at, say));
                }
                bad.extend(wrong(&mut self.hunts, &terms, "term", &f.term, &f.at));
                bad.extend(wrong(&mut self.hunts, &entities, "entity", &f.entity, &f.at));
            }
            if n.fields.is_empty() {
                continue;
            }
            let held: BTreeMap<&str, Id> = n.children.iter().map(|&c| (m[c].name.as_str(), c)).collect();
            for (f, c) in n.fields.iter().filter_map(|f| Some((f, *held.get(f.name.as_str())?))) {
                bad.push(Diagnostic::error(
                    "E208",
                    &f.at,
                    format!("`{}` has a column and an element that are both called `{}`, at {}. Give one another name", n.path, f.name, m[c].at),
                ));
            }
            let known: BTreeSet<String> = n.fields.iter().map(|f| f.name.to_lowercase()).collect();
            for g in &n.grain {
                if !known.contains(&g.to_lowercase()) && crate::concepts::stands_for(m, n, g).is_empty() {
                    let near = near(&mut self.hunts, g, n.fields.len(), n.fields.iter().map(|f| f.name.as_str()));
                    bad.push(Diagnostic::error("E222", &n.grain_at, format!("`{}` has no column or entity called `{g}`", n.path)).suggest(near));
                }
            }
        }
        // A type nothing uses has nobody else to say it.
        for f in &self.spare {
            let marks = f.classes.iter().map(|c| (&classes, "class", c.class.as_str())).chain(f.masks.iter().map(|c| (&classes, "class", c.as_str())));
            for (all, what, name) in marks.chain([(&terms, "term", f.term.as_str()), (&entities, "entity", f.entity.as_str())]) {
                let e = wrong(&mut self.hunts, all, what, name, &f.at);
                bad.extend(e.filter(|e| bad.iter().all(|b: &Diagnostic| b.message != e.message)));
            }
        }
        self.bad.extend(bad);
    }

    /// One drawing can only compare like with like.
    fn volumes(&mut self) {
        let mut all = self.m.edges.iter().filter(|e| e.volume > 0.0);
        if let Some(first) = all.next()
            && let Some(e) = all.find(|e| e.unit != first.unit)
        {
            let say = format!("a volume in `{}` can't be compared with one in `{}`, set at {}", e.unit, first.unit, first.at);
            self.bad.push(Diagnostic::error("E218", &e.at, say));
        }
    }
}

/// Reads "40 GB/day" as 40e9 and "B/day".
pub(crate) fn amount(s: &str) -> Option<(f64, String)> {
    let s = s.trim();
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(s.len());
    let v: f64 = s[..end].replace(',', "").parse().ok()?;
    if v <= 0.0 || !v.is_finite() {
        return None;
    }
    let unit = s[end..].trim();
    let (word, rest) = unit.split_at(unit.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(unit.len()));
    let rest: String = rest.split_whitespace().collect();
    let bytes = ["B", "kB", "MB", "GB", "TB", "PB"].iter().position(|w| *w == word || (*w == "kB" && word == "KB"));
    if let Some(p) = bytes
        && (rest.is_empty() || rest.starts_with('/'))
    {
        return Some((v * 1000f64.powi(p as i32), format!("B{rest}")));
    }
    let big = match word {
        "k" | "K" => 1e3,
        "M" => 1e6,
        _ => return Some((v, unit.to_string())),
    };
    Some((v * big, unit[1..].trim().to_string()))
}

/// Writes a volume the way people say it, to three figures.
pub fn say_amount(mut v: f64, unit: &str) -> String {
    let bytes = unit == "B" || unit.starts_with("B/");
    let steps: &[&str] = if bytes { &["", "k", "M", "G", "T", "P"] } else { &["", "k", "M", "B"] };
    let mut i = 0;
    while v >= 999.5 && i < steps.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    let places = if v >= 100.0 {
        0
    } else if v >= 10.0 {
        1
    } else {
        2
    };
    let mut s = format!("{v:.places$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if bytes { format!("{s} {}{unit}", steps[i]) } else { format!("{s}{} {unit}", steps[i]).trim().to_string() }
}
