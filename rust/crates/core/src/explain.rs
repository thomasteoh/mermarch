//! Why something is in the model: the chain from an element back through the
//! module, pattern, decision and requirement that led to it.

use crate::diag::Span;
use crate::model::*;
use serde::Serialize;

/// One link in the chain, and where it's written.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cause {
    /// element, module, pattern, decision, requirement or compiler.
    pub what: &'static str,
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// The reason given there, such as what a decision says after `because`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub why: String,
    pub at: String,
}

/// Who put a fact in the model.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Source {
    pub by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub why: String,
    pub at: String,
    /// Where the module or pattern that made it was used.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub used_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fact {
    pub from: String,
    pub to: String,
    pub relation: String,
    /// The arrow as it's written, for a reader.
    #[serde(skip)]
    pub arrow: String,
    pub label: String,
    pub origin: Source,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Holder {
    pub id: String,
    pub origin: Source,
}

/// A class, and the column it's on when it isn't on the element itself.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Marked {
    pub class: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub column: String,
    pub origin: Source,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Explained {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub origin: Source,
    /// From the element back to what a person wrote.
    pub chain: Vec<Cause>,
    /// What it's inside, nearest first.
    pub inside: Vec<Holder>,
    pub connections: Vec<Fact>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<Marked>,
}

struct Teller<'a> {
    m: &'a Model,
    show: &'a dyn Fn(&str) -> String,
}

impl Teller<'_> {
    fn at(&self, s: &Span) -> String {
        format!("{}:{}", (self.show)(&s.file), s.line)
    }

    fn source(&self, o: &Origin, at: &Span) -> Source {
        let (by, why, used_at) = match o {
            Origin::Declared => ("a person".into(), String::new(), String::new()),
            Origin::Generated { from, at, .. } => (from.clone(), String::new(), self.at(at)),
            Origin::Inferred { why } => ("the compiler".into(), why.clone(), String::new()),
        };
        Source { by, why, at: self.at(at), used_at }
    }

    fn element(&self, what: &'static str, i: Id, why: String) -> Cause {
        let e = &self.m[i];
        Cause { what, id: e.path.clone(), label: e.label.to_string(), why, at: self.at(&e.at) }
    }

    fn chain(&self, i: Id) -> Vec<Cause> {
        let m = self.m;
        let (mut i, mut out) = (i, vec![self.element("element", i, String::new())]);
        loop {
            let (from, used, decision) = match &m[i].origin {
                Origin::Declared => return out,
                Origin::Inferred { why } => {
                    out.push(Cause { what: "compiler", id: m[i].path.clone(), label: String::new(), why: why.clone(), at: self.at(&m[i].at) });
                    return out;
                }
                Origin::Generated { from, at, decision } => (from, at, decision),
            };
            // A module's group is on the line that used it, so what made the
            // group comes next.
            let group = std::iter::successors(m[i].parent, |p| m[*p].parent).find(|p| *p != ROOT && m[*p].at == *used);
            if let Some(group) = group {
                out.push(Cause { what: "module", id: from.clone(), label: m[group].label.to_string(), why: String::new(), at: self.at(used) });
                i = group;
                continue;
            }
            if let Some(p) = m.patterns.iter().find(|p| p.name == *from) {
                let terms = [("cost ", &p.cost), ("downside: ", &p.downside)];
                let why = terms.iter().filter(|t| !t.1.is_empty()).map(|(w, t)| format!("{w}{t}")).collect::<Vec<_>>().join(", ");
                out.push(Cause { what: "pattern", id: p.name.clone(), label: p.label.clone(), why, at: self.at(&p.at) });
            } else {
                out.push(Cause { what: "module", id: from.clone(), label: String::new(), why: String::new(), at: self.at(used) });
            }
            if let Some(d) = decision.as_ref().and_then(|d| m.decisions.iter().find(|x| x.id == *d)) {
                out.push(self.element("decision", d.element, d.because.clone()));
                for t in &d.addresses {
                    let e = &m[t.element];
                    let what = if crate::generate::WANTED.iter().any(|k| m.is(t.element, k)) { "requirement" } else { "element" };
                    out.push(self.element(what, t.element, crate::register::targets(e)));
                }
            }
            return out;
        }
    }
}

/// Where an element came from. `show` names a file as the reader would.
pub fn explain(m: &Model, i: Id, show: &dyn Fn(&str) -> String) -> Explained {
    let (t, e) = (Teller { m, show }, &m[i]);
    let fact = |x: &Edge| Fact {
        from: m[x.from].path.clone(),
        to: m[x.to].path.clone(),
        relation: x.relation.clone(),
        arrow: x.arrow(),
        label: x.label.to_string(),
        origin: t.source(&x.origin, &x.at),
    };
    let mark = |column: &str, c: &Mark| Marked { class: c.class.clone(), column: column.into(), origin: t.source(&c.origin, &c.at) };
    let own = e.classes.iter().map(|c| mark("", c));
    Explained {
        id: e.path.clone(),
        label: e.label.to_string(),
        kind: e.kind.clone(),
        origin: t.source(&e.origin, &e.at),
        chain: if i == ROOT { vec![] } else { t.chain(i) },
        inside: std::iter::successors(e.parent, |p| m[*p].parent)
            .filter(|p| *p != ROOT)
            .map(|p| Holder { id: m[p].path.clone(), origin: t.source(&m[p].origin, &m[p].at) })
            .collect(),
        connections: m.edges.iter().filter(|x| x.from == i || x.to == i).map(fact).collect(),
        classes: own.chain(e.fields.iter().flat_map(|f| f.classes.iter().map(|c| mark(&f.name, c)))).collect(),
    }
}
