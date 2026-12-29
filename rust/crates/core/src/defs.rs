//! What a file defines but doesn't draw: classes, rules, waivers, controls,
//! patterns, decisions, traces and environments. Names are resolved and spans
//! kept. What each one means is left to the checks that use it.

use crate::diag::{Severity, Span};
use crate::expr::{Env, Val};
use crate::model::{Id, Origin, ROOT};
use crate::rich::Rich;
use crate::syntax::{Body, Expr};
use serde::{Serialize, Serializer};

/// An element, or one of its columns.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Target {
    /// The root for an entity, as it isn't an element.
    pub element: Id,
    /// A column, or the name of an entity.
    pub column: Option<String>,
    /// How it's written, such as `gold.contacts.email`.
    pub path: String,
}

impl Target {
    pub(crate) fn entity(name: &str) -> Self {
        Self { element: ROOT, column: Some(name.into()), path: crate::concepts::entity_id(name) }
    }
}

impl Serialize for Target {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.path)
    }
}

/// A class on an element or column. A declared one was written there, and an
/// inferred one arrived along lineage.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mark {
    pub class: String,
    #[serde(skip_serializing_if = "Origin::is_declared")]
    pub origin: Origin,
    pub at: Span,
}

/// `class pii "Personal data" { owner "Privacy officer" }`
#[derive(Clone, Debug, Serialize)]
pub struct Class {
    pub name: String,
    pub label: String,
    pub means: String,
    pub owner: String,
    #[serde(skip)]
    pub origin: Origin,
    pub at: Span,
}

/// The variables a statement can see. Cheap to copy.
#[derive(Clone, Debug, Default)]
pub struct Vars(pub(crate) Env);

impl Vars {
    pub fn element(&self, name: &str) -> Option<Id> {
        match self.0.get(name)? {
            Val::E(i) => Some(*i),
            _ => None,
        }
    }
    /// The element that holds a column, and its position in `fields`.
    pub fn column(&self, name: &str) -> Option<(Id, usize)> {
        match self.0.get(name)? {
            Val::C(i, k) => Some((*i, *k)),
            _ => None,
        }
    }
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.0.get(name)? {
            Val::S(s) => Some(s),
            _ => None,
        }
    }
    /// These variables and one more.
    pub fn with_element(&self, name: &str, i: Id) -> Self {
        self.with(name, Val::E(i))
    }
    pub fn with_column(&self, name: &str, i: Id, field: usize) -> Self {
        self.with(name, Val::C(i, field))
    }
    pub fn with_text(&self, name: &str, text: &str) -> Self {
        self.with(name, text.into())
    }
    /// The elements, columns and entities that `for` lines found, in order. An
    /// entity has the root in place of an element, which has no columns.
    pub(crate) fn things(&self, each: &[Each]) -> Vec<(Id, Option<usize>)> {
        let thing = |e: &Each| match self.0.get(&e.var)? {
            Val::E(i) => Some((*i, None)),
            Val::C(i, k) => Some((*i, Some(*k))),
            Val::N(n) => Some((ROOT, Some(*n))),
            _ => None,
        };
        each.iter().filter_map(thing).collect()
    }
    fn with(&self, name: &str, v: Val) -> Self {
        let mut out = self.clone();
        std::sync::Arc::make_mut(&mut out.0).insert(name.into(), v);
        out
    }
}

/// `for x in every dataset where ...`
#[derive(Clone, Debug)]
pub struct Each {
    pub var: String,
    pub list: Expr,
    pub cond: Option<Expr>,
    pub at: Span,
}

/// A `rule`. For every match of `each`, everything in `needs` has to hold.
/// With no `needs`, a match is itself the problem.
#[derive(Clone, Debug)]
pub struct RuleDef {
    pub name: String,
    pub label: String,
    pub severity: Severity,
    pub each: Vec<Each>,
    pub needs: Vec<Expr>,
    /// What to say, with holes for the variables.
    pub says: Option<Expr>,
    /// What was defined around the rule.
    pub vars: Vars,
    pub at: Span,
}

/// A `pattern`, with what it would make for every match of `each`.
#[derive(Clone, Debug)]
pub struct PatternDef {
    pub name: String,
    pub label: String,
    pub each: Vec<Each>,
    pub cost: String,
    pub downside: String,
    pub make: Body,
    pub vars: Vars,
    pub at: Span,
}

/// `waive rule on target { because, by, until }`
#[derive(Clone, Debug, Serialize)]
pub struct Waiver {
    pub rule: String,
    /// None when nothing has that name, so the waiver no longer matches.
    pub on: Option<Target>,
    /// The target as written, with its loop keys worked out.
    pub path: String,
    pub because: String,
    pub by: String,
    /// As written, such as `2027-06-30`. It's a date or empty.
    pub until: String,
    /// The environment leaves the target out, so the waiver has nothing to do.
    #[serde(skip)]
    pub left_out: bool,
    pub at: Span,
}

/// One place where a rule doesn't hold.
#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    pub rule: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Target>,
    pub says: String,
    /// The waiver that allows it, by position in `Model::waivers`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiver: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Evidence {
    Rule(String),
    On(Target),
}

#[derive(Clone, Debug, Serialize)]
pub struct Control {
    pub name: String,
    pub label: String,
    pub framework: String,
    pub clause: String,
    pub owner: String,
    pub evidence: Vec<Evidence>,
    pub at: Span,
}

/// What an element of the kind `decision` says. `choose` and `over` name
/// patterns, or say an option in words.
#[derive(Clone, Debug, Serialize)]
pub struct Decision {
    #[serde(skip)]
    pub element: Id,
    /// The element's path.
    pub id: String,
    pub addresses: Vec<Target>,
    pub choose: Vec<String>,
    pub over: Vec<String>,
    pub because: String,
    /// How many addresses aren't in this design, by mistake or on purpose.
    #[serde(skip)]
    pub lost: usize,
    pub at: Span,
}

/// `trace daily "Daily orders" { shop -> raw "Pulled hourly" -> gold }`
#[derive(Clone, Debug, Serialize)]
pub struct Trace {
    pub name: String,
    pub label: String,
    pub steps: Vec<Step>,
    pub at: Span,
}

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub from: Target,
    pub to: Target,
    pub label: Rich,
    pub at: Span,
}

/// `moved old.path to new.path`
#[derive(Clone, Debug, Serialize)]
pub struct Moved {
    pub from: String,
    pub to: String,
    pub at: Span,
}

#[derive(Clone, Debug, Serialize)]
pub struct Environment {
    pub name: String,
    pub label: String,
    pub at: Span,
}

/// `trace x up` keeps what feeds something, and `down` what it feeds.
#[derive(Clone, Debug)]
pub struct Along {
    pub of: Target,
    pub up: bool,
}
