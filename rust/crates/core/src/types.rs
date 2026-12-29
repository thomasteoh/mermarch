//! The kinds a file can use, with what each is built on and the properties it
//! has. The core kinds are written in the language itself, in
//! `kinds/core.mermarch`.

use crate::diag::{Diagnostic, Result, Span, fail};
use crate::expr::{Cx, Env, Steps, flat};
use crate::kinds::{KINDS, LAYERS, Relation, closest, layer_of, relation_word};
use crate::matcher::Matcher;
use crate::model::PropValue;
use crate::syntax::{self, Column, Node, RESERVED, Stmt};
use crate::values::{self, Worth, worth};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

const DEEPEST: usize = 32;

/// Settings every element has, so no property can take their name.
pub(crate) const SETTINGS: &[&str] = &[
    "label", "detail", "tip", "meta", "product", "icon", "tone", "status", "domain", "owner", "layer", "tag", "grain", "formula", "means", "unit", "at", "look", "shape", "layout",
    "style", "ref", "class", "picture", "alt",
];

/// What a rule reads about every element besides its settings.
const FACTS: &[&str] = &["name", "path", "kind", "tags", "columns", "inside", "parent"];

#[derive(Clone, Debug, PartialEq)]
pub enum PropType {
    Text,
    Number,
    YesNo,
    Duration,
    Size,
    Date,
    OneOf(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct PropDef {
    pub name: String,
    pub of: PropType,
    pub default: Option<PropValue>,
    pub needed: bool,
    pub matching: Option<Matcher>,
    /// What to write, for the message when a value doesn't fit.
    pub says: String,
    pub at: Span,
}

#[derive(Clone, Debug)]
pub struct KindDef {
    pub name: String,
    pub parent: Option<String>,
    pub icon: String,
    pub product: String,
    pub layer: String,
    /// Its own properties. `Kinds::prop` looks further up as well.
    pub props: BTreeMap<String, PropDef>,
    /// Whether it comes with the tool.
    pub core: bool,
    pub at: Span,
}

/// Every kind by name.
#[derive(Clone, Debug)]
pub struct Kinds {
    all: Arc<BTreeMap<String, KindDef>>,
}

impl Default for Kinds {
    fn default() -> Self {
        core().clone()
    }
}

/// Read once, because every compile needs it and it never changes.
fn core() -> &'static Kinds {
    static CORE: OnceLock<Kinds> = OnceLock::new();
    CORE.get_or_init(|| {
        let (stmts, _) = syntax::parse("core kinds", include_str!("../kinds/core.mermarch"));
        let mut k = Kinds { all: Arc::default() };
        let (env, steps) = (Env::default(), Steps::default());
        let cx = Cx { env: &env, steps: &steps, m: None, links: None, walls: None };
        let mut bad = Vec::new();
        let all = Arc::make_mut(&mut k.all);
        for s in &stmts {
            if let Node::Kind { name, parent, body } = &s.node {
                let mut def = define(name, parent.as_deref(), body, &s.at, cx, &mut bad);
                def.core = true;
                all.insert(name.clone(), def);
            }
        }
        let open = KindDef {
            name: "box".into(),
            parent: Some("any".into()),
            icon: String::new(),
            product: String::new(),
            layer: String::new(),
            props: BTreeMap::new(),
            core: true,
            at: Span::default(),
        };
        all.insert("box".into(), open);
        debug_assert!(bad.is_empty(), "{bad:?}");
        k
    })
}

impl Kinds {
    pub fn get(&self, name: &str) -> Option<&KindDef> {
        self.all.get(name)
    }
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.all.keys().map(String::as_str)
    }
    /// The ones declared in the file, by name.
    pub fn declared(&self) -> impl Iterator<Item = &KindDef> {
        self.all.values().filter(|k| !k.core)
    }
    /// A kind, then what it's built on, up to `any`.
    pub fn chain<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a KindDef> {
        std::iter::successors(self.get(name), |k| self.get(k.parent.as_deref()?)).take(DEEPEST + 1)
    }
    /// Whether a kind is another, or is built on it.
    pub fn is(&self, name: &str, of: &str) -> bool {
        name == of || self.chain(name).any(|k| k.name == of)
    }
    /// The nearest kind that comes with the tool. Icons and styles go by it.
    pub fn base(&self, name: &str) -> &'static str {
        self.chain(name).find_map(|k| KINDS.binary_search_by(|c| c.name.cmp(&k.name)).ok()).map_or("", |i| KINDS[i].name)
    }
    pub fn layer<'a>(&'a self, name: &str) -> &'a str {
        let said = self.chain(name).find(|k| !k.layer.is_empty()).map(|k| k.layer.as_str());
        said.unwrap_or_else(|| match self.base(name) {
            "" => "application",
            base => layer_of(base),
        })
    }
    pub fn product(&self, name: &str) -> &str {
        self.chain(name).find(|k| !k.product.is_empty()).map_or("", |k| &k.product)
    }
    pub fn icon(&self, name: &str) -> &str {
        self.chain(name).find(|k| !k.icon.is_empty()).map_or("", |k| &k.icon)
    }
    pub fn prop(&self, kind: &str, name: &str) -> Option<&PropDef> {
        self.chain(kind).find_map(|k| k.props.get(name))
    }
    /// Every property of a kind, by name. The nearest definition wins.
    pub fn props(&self, kind: &str) -> Vec<&PropDef> {
        let mut all = BTreeMap::new();
        for k in self.chain(kind) {
            for (n, p) in &k.props {
                all.entry(n).or_insert(p);
            }
        }
        all.into_values().collect()
    }
    /// Whether any kind has this property.
    pub fn any_prop(&self, name: &str) -> bool {
        self.all.values().any(|k| k.props.contains_key(name))
    }

    /// Whether a kind can be at one end of a relation. The ends are layers or
    /// kinds, and a box, a group or a kind of group could be anything.
    pub fn fits(&self, kind: &str, ends: &[&str]) -> bool {
        ends.is_empty() || matches!(self.base(kind), "box" | "group") || ends.iter().any(|e| self.is(kind, e) || (LAYERS.contains(e) && self.layer(kind) == *e))
    }
    /// The relations that can join two kinds.
    pub fn between(&self, from: &str, to: &str) -> Vec<&'static Relation> {
        crate::kinds::RELATIONS.iter().filter(|r| !(r.from.is_empty() && r.to.is_empty()) && self.fits(from, r.from) && self.fits(to, r.to)).collect()
    }

    /// Adds the kinds a file declares. Parents can come later in the file.
    pub(crate) fn add(&mut self, new: Vec<KindDef>, bad: &mut Vec<Diagnostic>) {
        if new.is_empty() {
            return;
        }
        let all = Arc::make_mut(&mut self.all);
        let mut names = Vec::new();
        for k in new {
            if let Some(old) = all.get(&k.name) {
                let place = if old.core { "comes with the tool".to_string() } else { format!("is already declared at {}", old.at) };
                bad.push(Diagnostic::error("E208", &k.at, format!("the kind `{}` {place}", k.name)));
                continue;
            }
            names.push(k.name.clone());
            all.insert(k.name.clone(), k);
        }
        for n in &names {
            let k = &all[n];
            let Some(up) = &k.parent else { continue };
            if !all.contains_key(up) || up == "box" {
                let near = closest(up, all.keys().map(String::as_str).filter(|k| *k != "box"));
                bad.push(Diagnostic::error("E209", &k.at, format!("there's no kind called `{up}` to build on")).suggest(near));
                all.get_mut(n).unwrap_or_else(|| unreachable!()).parent = Some("any".into());
            }
        }
        for n in &names {
            let (mut up, mut deep) = (n.clone(), 0);
            while let Some(p) = all.get(&up).and_then(|k| k.parent.clone()) {
                deep += 1;
                if p == *n || deep > DEEPEST {
                    let k = all.get_mut(n).unwrap_or_else(|| unreachable!());
                    let why = if p == *n { "is built on itself".into() } else { format!("is built on more than {DEEPEST} others") };
                    bad.push(Diagnostic::error("E601", &k.at, format!("the kind `{n}` {why}")));
                    k.parent = Some("any".into());
                    break;
                }
                up = p;
            }
        }
    }
}

/// Reads `kind name : parent { ... }`.
pub(crate) fn define(name: &str, parent: Option<&str>, body: &[Stmt], at: &Span, cx: Cx, bad: &mut Vec<Diagnostic>) -> KindDef {
    // Everything is built on `any`, so what it can say goes for all of them.
    let parent = parent.or((name != "any").then_some("any")).map(String::from);
    let mut k = KindDef { name: name.into(), parent, icon: String::new(), product: String::new(), layer: String::new(), props: BTreeMap::new(), core: false, at: at.clone() };
    for s in body {
        if let Err(e) = line(&mut k, s, cx) {
            bad.push(*e);
        }
    }
    k
}

fn line(k: &mut KindDef, s: &Stmt, cx: Cx) -> Result<()> {
    let at = &s.at;
    match &s.node {
        Node::Field(f) => {
            let p = property(f, at, cx)?;
            if SETTINGS.contains(&p.name.as_str()) || RESERVED.contains(&p.name.as_str()) || FACTS.contains(&p.name.as_str()) {
                return fail("E601", at, format!("`{}` already has a meaning on every element, so a property needs another name", p.name));
            }
            if let Some(old) = k.props.get(&p.name) {
                return fail("E208", at, format!("`{}` already has a property called `{}` at {}", k.name, p.name, old.at));
            }
            let plain = p.name.starts_with(|c: char| c == '_' || c.is_alphabetic()) && !p.name.contains(|c: char| !(c == '_' || c == '-' || c.is_alphanumeric()));
            if !plain {
                return fail("E601", at, format!("a property needs a plain name, such as `{}`, or nothing can set it", plainer(&p.name)));
            }
            let name = p.name.clone();
            k.props.insert(name.clone(), p);
            if name == "entities" || relation_word(&name).is_some() {
                let say = format!("in rules, `{name}` already gives the elements joined that way, and this property hides them. Another name is safer, such as `{name}_note`");
                return Err(Box::new(Diagnostic::warning("W603", at, say)));
            }
        }
        Node::Set { name, args, body: None } if matches!(name.as_str(), "icon" | "product" | "layer") => {
            let [v] = &args[..] else { return fail("E214", at, format!("`{name}` takes one value")) };
            let v = flat(v, cx)?;
            let old = [&k.icon, &k.product, &k.layer][["icon", "product", "layer"].iter().position(|w| w == name).unwrap_or(0)];
            if !old.is_empty() {
                return fail("E206", at, format!("the kind `{}` already sets `{name}` to `{old}`", k.name));
            }
            if name == "icon" {
                k.icon = v;
            } else if name == "product" {
                k.product = v;
            } else {
                crate::eval::one_of(name, &v, at, LAYERS.contains(&v.as_str()).then_some(()), LAYERS)?;
                k.layer = v;
            }
        }
        _ => return fail("E601", at, "a kind holds `icon`, `product`, `layer` and properties such as `replication: one_of(LRS, GRS)`"),
    }
    Ok(())
}

const TYPES: &[&str] = &["text", "number", "yes_no", "duration", "size", "date", "one_of"];

pub(crate) fn prop_type(f: &Column, at: &Span) -> Result<PropType> {
    if f.word != "one_of" && !f.inside.is_empty() {
        return fail("E601", at, format!("`{}` takes nothing in brackets", f.word));
    }
    Ok(match f.word.as_str() {
        "text" => PropType::Text,
        "number" => PropType::Number,
        "yes_no" => PropType::YesNo,
        "duration" => PropType::Duration,
        "size" => PropType::Size,
        "date" => PropType::Date,
        "one_of" if f.inside.is_empty() => return fail("E601", at, "`one_of` needs its choices, such as `one_of(LRS, GRS)`"),
        "one_of" => PropType::OneOf(f.inside.clone()),
        w => {
            let say = format!("a property can be {}, not `{w}`", TYPES.join(", "));
            return Err(Box::new(Diagnostic::error("E601", at, say).suggest(closest(w, TYPES.iter().copied()))));
        }
    })
}

/// A name with everything that can't be in a word made into `_`.
fn plainer(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    if s.starts_with(|c: char| c.is_alphabetic()) { s } else { format!("p_{s}") }
}

/// Reads a property, or something a module is given.
pub(crate) fn property(f: &Column, at: &Span, cx: Cx) -> Result<PropDef> {
    let name = flat(&f.name, cx)?;
    if f.key || f.entity.is_some() {
        return fail("E601", at, format!("`{name}` can't be a key or point to an entity, because it isn't a column"));
    }
    let mut p = PropDef { of: prop_type(f, at)?, name, default: None, needed: false, matching: None, says: String::new(), at: at.clone() };
    let mut default = None;
    for s in &f.body {
        let Node::Set { name, args, body: None } = &s.node else { return fail("E601", &s.at, ONLY) };
        let [v] = &args[..] else { return fail("E214", &s.at, format!("`{name}` takes one value")) };
        let v = flat(v, cx)?;
        match name.as_str() {
            "default" => default = Some((v, &s.at)),
            "needed" => p.needed = yes(&v).ok_or_else(|| Box::new(Diagnostic::error("E205", &s.at, "`needed` can be yes or no")))?,
            "says" => p.says = v,
            "matching" if p.of != PropType::Text => return fail("E601", &s.at, "`matching` works on text only"),
            "matching" => p.matching = Some(Matcher::new(&v).or_else(|w| fail("E601", &s.at, format!("can't use this pattern, because {w}")))?),
            _ => return fail("E601", &s.at, ONLY),
        }
    }
    if let Some((v, at)) = default {
        p.default = Some(p.read(&v, at, cx.steps)?);
    }
    Ok(p)
}
const ONLY: &str = "a property can set `default`, `needed`, `matching` and `says`";

fn yes(v: &str) -> Option<bool> {
    match v {
        "yes" | "true" => Some(true),
        "no" | "false" => Some(false),
        _ => None,
    }
}

impl PropDef {
    /// Reads a value, or says what it should be.
    pub(crate) fn read(&self, v: &str, at: &Span, steps: &Steps) -> Result<PropValue> {
        let text = || PropValue::Text(v.into());
        let got = match &self.of {
            PropType::Text => Some(text()),
            PropType::Number => values::number(v.strip_prefix('-').unwrap_or(v)).map(|n| PropValue::Number(if v.starts_with('-') { -n } else { n })),
            PropType::YesNo => yes(v).map(PropValue::Yes),
            PropType::Duration => values::duration(v).map(|_| text()),
            PropType::Size => matches!(worth(v), Worth::Size(..)).then(text),
            PropType::Date => values::date(v).map(|_| text()),
            PropType::OneOf(all) => {
                if !all.iter().any(|a| a == v) {
                    let say = format!("`{}` can be {}, not `{v}`", self.name, all.join(", "));
                    return Err(Box::new(Diagnostic::error("E205", at, say).suggest(closest(v, all.iter().map(String::as_str)))));
                }
                Some(text())
            }
        };
        let hint = match &self.of {
            _ if !self.says.is_empty() => self.says.as_str(),
            PropType::Number => "a number",
            PropType::YesNo => "yes or no",
            PropType::Duration => "a length of time, such as `4h` or `30d`",
            PropType::Size => "a size, such as \"40 GB\"",
            PropType::Date => "a date, such as `2027-06-30`",
            _ => "text",
        };
        let Some(got) = got else { return fail("E602", at, format!("`{}` needs {hint}, not `{v}`", self.name)) };
        if let Some(p) = &self.matching {
            steps.part(p.cost().saturating_mul(v.len()) / 4, at)?;
            if v.len() > 10_000 || !p.matches(v) {
                let hint = if self.says.is_empty() { format!("text that matches `{}`", p.source) } else { hint.into() };
                return fail("E602", at, format!("`{}` needs {hint}, not `{v}`", self.name));
            }
        }
        Ok(got)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_core_kind_is_described() {
        let k = core();
        assert!(KINDS.windows(2).all(|w| w[0].name < w[1].name));
        KINDS.iter().for_each(|c| assert!(k.get(c.name).is_some(), "{} isn't in core.mermarch", c.name));
        for d in k.all.values() {
            assert!(d.name == "any" || KINDS.iter().any(|c| c.name == d.name), "{} has no icon", d.name);
            assert!(d.name == "any" || k.is(&d.name, "any"), "{}", d.name);
            assert!(d.props.values().all(|p| p.default.is_none()));
        }
        assert!(k.is("azure.sql_database", "database") && !k.is("database", "azure.sql_database"));
        assert_eq!((k.layer("azure.sql_database"), k.layer("dataset"), k.layer("box")), ("platform", "data", "application"));
    }
}
