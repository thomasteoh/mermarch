//! Who can read what. People and teams join a role with `member_of`,
//! and a role gets data with `grants`. Roles can join other roles.

use crate::diag::{Diagnostic, Span};
use crate::kinds::Tone;
use crate::model::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Someone who can use an element.
#[derive(Clone, Debug, PartialEq)]
pub struct Reader {
    /// A person or team, or a role that has nobody in it.
    pub who: Id,
    /// The roles between them and the grant, nearest first. The last has the
    /// grant. Empty means it was made straight to them.
    pub through: Vec<Id>,
    /// What the grant is on: the element, something around it, or, when only a
    /// part can be read, something inside it.
    pub on: Id,
    /// What the line says, such as "read only".
    pub label: String,
    /// Where the grant is written.
    pub at: Span,
}

/// Every grant and membership, ready to follow.
pub struct Access<'a> {
    m: &'a Model,
    /// Grants by what they're on.
    grants: BTreeMap<Id, Vec<(Id, &'a Edge)>>,
    /// Who joins each role.
    joins: BTreeMap<Id, Vec<Id>>,
}

/// More roles inside roles than anyone can follow.
const MOST_ROLES: usize = 20;
/// Every grant to a role multiplies by everyone in it.
const MOST_READERS: usize = 100_000;

/// Each way a line of one relation runs.
fn ways<'a>(m: &'a Model, relation: &'static str) -> impl Iterator<Item = (Id, Id, &'a Edge)> {
    let both = |e: &'a Edge| [Some((e.from, e.to, e)), e.both.then_some((e.to, e.from, e))].into_iter().flatten();
    m.edges.iter().filter(move |e| e.relation == relation).flat_map(both)
}

impl<'a> Access<'a> {
    pub fn new(m: &'a Model) -> Self {
        let (mut grants, mut joins) = (BTreeMap::<_, Vec<_>>::new(), BTreeMap::<_, Vec<_>>::new());
        ways(m, "grants").for_each(|(who, on, e)| grants.entry(on).or_default().push((who, e)));
        ways(m, "member_of").for_each(|(who, role, _)| joins.entry(role).or_default().push(who));
        Self { m, grants, joins }
    }

    fn is_role(&self, i: Id) -> bool {
        self.m.is(i, "role")
    }

    /// Everyone who has what `to` has, with the roles in between. Someone comes
    /// once for each way they join, because each has to be closed to keep them
    /// out. From there it's the shortest way, so roles inside roles can't
    /// multiply the list. Roles that join each other in a circle are visited once.
    pub fn members(&self, to: Id) -> Vec<(Id, Vec<Id>)> {
        // Each step remembers where it came from, so no path is copied.
        let mut from: BTreeMap<Id, Option<Id>> = BTreeMap::from([(to, None)]);
        // Every way in from each, where `from` has only the first.
        let mut ways: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        let (mut todo, mut ends) = (VecDeque::from([to]), Vec::new());
        while let Some(i) = todo.pop_front() {
            // A line to a container is about everything in it.
            let around = std::iter::successors(Some(i), |i| self.m[*i].parent).filter(|i| *i != ROOT);
            let joined = around.filter_map(|i| self.joins.get(&i)).flatten().copied();
            let inside = self.m[i].children.iter().copied().filter(|c| !self.m[*c].is_leaf() || ["person", "team", "role"].iter().any(|k| self.m.is(*c, k)));
            let mut alone = true;
            for n in joined.chain(inside).collect::<Vec<_>>() {
                alone = false;
                ways.entry(n).or_default().push(i);
                if let std::collections::btree_map::Entry::Vacant(e) = from.entry(n) {
                    e.insert(Some(i));
                    todo.push_back(n);
                }
            }
            let group = !self.m[i].is_leaf() && !["person", "team", "role"].iter().any(|k| self.m.is(i, k));
            if group || (self.is_role(i) && !alone) {
                continue;
            }
            ends.push(i);
        }
        // Roles in a circle with nobody in them still hold the right.
        if ends.is_empty() && self.is_role(to) {
            return vec![(to, vec![])];
        }
        let up = |i: &Id| from.get(i).copied().flatten();
        let mut out = Vec::new();
        for i in ends {
            let first = out.len();
            for next in ways.get(&i).into_iter().flatten().map(|w| Some(*w)).chain((i == to).then_some(None)) {
                let mut through: Vec<Id> = std::iter::successors(next, up).take(MOST_ROLES).collect();
                if through.contains(&i) {
                    continue;
                }
                // The role with the grant always shows, however long the way is.
                if through.last().is_some_and(|l| *l != to) {
                    through.push(to);
                }
                through.retain(|i| self.is_role(*i));
                if !out[first..].iter().any(|(_, t)| *t == through) {
                    out.push((i, through));
                }
            }
        }
        out
    }

    /// The grants that let someone use an element: on it, on what's around it,
    /// and on parts of it.
    fn on(&self, i: Id) -> Vec<(Id, Id, &'a Edge)> {
        let around = std::iter::successors(Some(i), |i| self.m[*i].parent).filter(|i| *i != ROOT);
        let all = around.chain(self.m.walk(i));
        all.flat_map(|on| self.grants.get(&on).into_iter().flatten().map(move |(who, e)| (on, *who, *e))).collect()
    }

    /// Who can use an element, and through which role. Someone with two ways
    /// in comes twice, because taking one away wouldn't stop them.
    /// An error means there are too many to list, so none are.
    pub fn readers(&self, i: Id) -> Result<Vec<Reader>, String> {
        let mut out = Vec::new();
        for (on, to, e) in self.on(i) {
            let all = self.members(to);
            if out.len() + all.len() > MOST_READERS {
                return Err(format!("there are more than {MOST_READERS} ways for people to read `{}`, which is too many to list", self.m[i].path));
            }
            for (who, through) in all {
                out.push(Reader { who, through, on, label: e.label.plain.replace('\n', " "), at: e.at.clone() });
            }
        }
        Ok(out)
    }

    /// Every grant, by what it's on, in the order of the drawing.
    pub fn all(&self) -> Vec<(Id, Id, &'a Edge)> {
        self.m.walk(ROOT).into_iter().flat_map(|on| self.grants.get(&on).into_iter().flatten().map(move |(who, e)| (on, *who, *e))).collect()
    }
}

/// Who can read an element, and through which role?
pub fn readers(m: &Model, i: Id) -> Result<Vec<Reader>, String> {
    Access::new(m).readers(i)
}

/// Warns about grants that are hard to look after.
pub(crate) fn review(m: &Model) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut grants = ways(m, "grants").peekable();
    if grants.peek().is_none() {
        return out;
    }
    // Bronze datasets by position, so a grant on a container needn't look
    // through everything in it.
    let spans = m.spans();
    let bronze: Vec<usize> = spans.order.iter().enumerate().filter(|(_, i)| m[**i].tone == Some(Tone::Bronze) && m.is(**i, "dataset")).map(|x| x.0).collect();
    let mut said = BTreeSet::new();
    for (who, on, e) in grants {
        let (a, b) = (&m[who].path, &m[on].path);
        if m.is(who, "person") && said.insert((who, on)) {
            out.push(Diagnostic::warning("W830", &e.at, format!("`{b}` is granted straight to `{a}`. Grant it to a role, and let them join with `{a} -[member_of]-> role`")));
        }
        let (from, to) = spans.of(on);
        let Some(&first) = bronze.get(bronze.partition_point(|p| *p < from)).filter(|p| **p < to) else { continue };
        let what = &m[spans.order[first]].path;
        let holds = if what == b { "a bronze dataset".into() } else { format!("which holds the bronze dataset `{what}`") };
        out.push(Diagnostic::warning("W831", &e.at, format!("`{a}` is granted `{b}`, {holds}. Bronze data is raw, so grant silver or gold instead")));
    }
    out
}
