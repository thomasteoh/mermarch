//! Finds data designs that can't work. A check that lacks a fact it
//! needs says nothing, because a guess that's wrong once is never read again.

use crate::diag::{Diagnostic, Span};
use crate::expr::column_path;
use crate::kinds::Follow;
use crate::lineage::carries;
use crate::model::*;
use crate::values;
use std::collections::{BTreeMap, BTreeSet};

pub fn review(m: &Model) -> Vec<Diagnostic> {
    let feeds = Feeds::new(m);
    let mut out = watermarks(m, &feeds);
    out.extend(schedules(m, &feeds));
    out.extend(contracts(m, &feeds));
    out.extend(networks(m, &feeds));
    out
}

/// Says which column needed the one that isn't there.
pub(crate) fn missing(mut e: Diagnostic, column: &str) -> Diagnostic {
    if e.code == "E701" {
        e.message = format!("`{column}` comes from a column that isn't there, because {}", e.message);
    }
    e
}

/// Data lines by the element they end at, and by the one they start from. A
/// line to a container isn't spread over what's inside.
struct Feeds {
    into: BTreeMap<Id, Vec<(Id, usize)>>,
    out: BTreeMap<Id, Vec<Id>>,
    tree: Spans,
}

impl Feeds {
    fn new(m: &Model) -> Self {
        let mut f = Self { into: BTreeMap::new(), out: BTreeMap::new(), tree: m.spans() };
        let mut seen = BTreeSet::new();
        for (k, e) in m.edges.iter().enumerate().filter(|(_, e)| carries(e)) {
            let (a, b) = e.flow();
            for (a, b) in [Some((a, b)), e.both.then_some((b, a))].into_iter().flatten() {
                if f.tree.has(a) && f.tree.has(b) && seen.insert((a, b)) {
                    f.into.entry(b).or_default().push((a, k));
                    f.out.entry(a).or_default().push(b);
                }
            }
        }
        f
    }
    fn into(&self, i: Id) -> &[(Id, usize)] {
        self.into.get(&i).map_or(&[], |v| v)
    }
    fn out(&self, i: Id) -> &[Id] {
        self.out.get(&i).map_or(&[], |v| v)
    }
}

fn said<'a>(e: &'a Element, prop: &str) -> Option<&'a str> {
    match &e.props.get(prop)?.value {
        PropValue::Text(s) if !s.trim().is_empty() => Some(s.trim()),
        _ => None,
    }
}

/// Where a property was written. A kind's default is written with the kind.
fn at<'a>(e: &'a Element, prop: &str) -> &'a Span {
    e.props.get(prop).filter(|p| !p.default).map_or(&e.at, |p| &p.at)
}

/// Up to three names out of `all`, and how many more there are.
fn names(m: &Model, some: impl IntoIterator<Item = Id>, all: usize) -> String {
    let mut list: Vec<String> = some.into_iter().take(3).map(|i| format!("`{}`", m[i].path)).collect();
    match all - list.len().min(all) {
        0 => {}
        1 => list.push("1 other".into()),
        n => list.push(format!("{n} others")),
    }
    let last = list.pop().unwrap_or_default();
    if list.is_empty() { last } else { format!("{} and {last}", list.join(", ")) }
}

fn watermarks(m: &Model, feeds: &Feeds) -> Vec<Diagnostic> {
    // Datasets before each position: all of them, those that list their
    // columns, and those with a watermark. A container is answered from these.
    let mut before = vec![[0usize; 3]];
    for &i in &feeds.tree.order {
        let e = &m[i];
        let mut n = before[before.len() - 1];
        n[0] += usize::from(e.is_leaf() || !e.fields.is_empty());
        n[1] += usize::from(!e.fields.is_empty());
        n[2] += usize::from(e.fields.iter().any(|f| f.watermark));
        before.push(n);
    }
    let mut out = Vec::new();
    for &p in &feeds.tree.order {
        if said(&m[p], "mode") != Some("incremental") || !m.is(p, "pipeline") {
            continue;
        }
        for &(s, _) in feeds.into(p) {
            let (a, b) = feeds.tree.of(s);
            let [all, listed, marked] = [0, 1, 2].map(|k| before[b][k] - before[a][k]);
            // A queue or a change feed has its own way to say what's new.
            let captured = || std::iter::successors(Some(s), |i| m[*i].parent).any(|i| said(&m[i], "capture").is_some());
            if listed == 0 || listed < all || marked > 0 || m.is(s, "queue") || captured() {
                continue;
            }
            let say = format!("`{}` is incremental, but `{}` has no column with `watermark yes`, so it can't tell which rows are new", m[p].path, m[s].path);
            out.push(Diagnostic::warning("W703", at(&m[p], "mode"), say));
        }
    }
    out
}

const DAY: u32 = 24 * 60;

/// What's known about when something runs.
struct Run {
    starts: Option<u32>,
    /// In minutes.
    takes: f64,
    /// Whether it runs more than once a day, or at times nobody can work out.
    unclear: bool,
}

fn run(e: &Element) -> Run {
    // These run at most once a day, so a start time is the whole story.
    const DAILY: &[&str] = &["daily", "nightly", "weekdays", "weekly", "monthly", "every day", "every night", "every weekday", "once a day"];
    let schedule = said(e, "schedule").map(str::to_lowercase);
    let takes = said(e, "takes").filter(|_| !matches!(e.layer.as_str(), "intent" | "business")).and_then(values::duration);
    Run {
        starts: said(e, "starts").and_then(values::clock),
        takes: takes.map_or(0.0, |s| s / 60.0),
        unclear: said(e, "mode") == Some("streaming") || schedule.is_some_and(|s| !DAILY.contains(&s.as_str())),
    }
}

/// An element, and the minute of the day by which its data is wanted.
type Ask = (Id, u32);

/// When data arrives, and why then.
#[derive(Clone, Copy)]
struct Late {
    /// Minutes after it was wanted, below zero when it's early.
    by: f64,
    /// What it waited for.
    up: Option<Ask>,
    /// The run with a start time that settled it.
    first: Id,
    /// How many others took time after that one.
    after: usize,
}

/// Works out the earliest that data can be ready. Everything unknown counts as
/// taking no time, so a real run is never earlier than this.
struct Clock<'a> {
    ups: &'a dyn Fn(Id) -> Vec<Id>,
    runs: BTreeMap<Id, Run>,
    /// None while it's being worked out, which only a loop can see.
    known: BTreeMap<Ask, Option<Late>>,
    left: usize,
}

struct Frame {
    ask: Ask,
    ups: Vec<Id>,
    best: Option<Late>,
}

impl Clock<'_> {
    /// Something with a start time asks its sources for their data by then.
    fn wants(&self, (i, by): Ask) -> u32 {
        self.runs[&i].starts.unwrap_or(by)
    }

    fn late(&mut self, ask: Ask) -> Option<Late> {
        let mut stack = Vec::new();
        self.open(ask, &mut stack);
        while let Some(f) = stack.last_mut() {
            let Some(up) = f.ups.pop() else {
                let (ask, best) = (f.ask, f.best);
                stack.pop();
                self.known.insert(ask, self.finish(ask, best));
                continue;
            };
            let up = (up, self.wants(f.ask));
            match self.known.get(&up) {
                Some(Some(l)) if f.best.is_none_or(|b| l.by >= b.by) => f.best = Some(Late { up: Some(up), ..*l }),
                Some(_) => {}
                None => {
                    // Looked at again once it's known.
                    f.ups.push(up.0);
                    self.open(up, &mut stack);
                }
            }
        }
        self.known.get(&ask).copied().flatten()
    }

    fn open(&mut self, ask: Ask, stack: &mut Vec<Frame>) {
        self.known.insert(ask, None);
        let ups = if self.runs[&ask.0].unclear || self.left == 0 { vec![] } else { (self.ups)(ask.0) };
        self.left = self.left.saturating_sub(1 + ups.len());
        stack.push(Frame { ask, ups, best: None });
    }

    fn finish(&self, (i, by): Ask, best: Option<Late>) -> Option<Late> {
        let r = &self.runs[&i];
        if r.unclear || self.left == 0 {
            return None;
        }
        // The last run that began before the data was wanted.
        let ago = r.starts.map_or(0, |s| (by + DAY - s - 1) % DAY + 1);
        let best = best.filter(|b| r.starts.is_none() || b.by > 0.0);
        let Some(b) = best else { return r.starts.map(|_| Late { by: r.takes - f64::from(ago), up: None, first: i, after: 0 }) };
        Some(Late { by: b.by + r.takes - f64::from(ago), after: b.after + usize::from(r.takes > 0.0), ..b })
    }
}

/// Finds promises such as `ready_by "07:00"` that the runs before them break.
fn schedules(m: &Model, feeds: &Feeds) -> Vec<Diagnostic> {
    let order = &feeds.tree.order;
    let due: Vec<(Id, u32)> = order.iter().filter_map(|&i| Some((i, said(&m[i], "ready_by").and_then(values::clock)?))).collect();
    if due.is_empty() {
        return vec![];
    }
    // Only lines between two single things say what waits for what.
    let ups = |i: Id| {
        let mapped = m[i].fields.iter().flat_map(|f| &f.from).map(|t| t.element);
        let all: BTreeSet<Id> = feeds.into(i).iter().map(|f| f.0).chain(mapped).filter(|&u| u != i && m[u].is_leaf() && m[i].is_leaf()).collect();
        all.into_iter().rev().collect()
    };
    let runs = order.iter().map(|&i| (i, run(&m[i]))).collect();
    let mut clock = Clock { ups: &ups, runs, known: BTreeMap::new(), left: 2_000_000 };
    let mut out = Vec::new();
    for (i, by) in due {
        let Some(late) = clock.late((i, by)).filter(|l| l.by > 0.001) else { continue };
        let start = &m[late.first];
        let mut say = format!("`{}` is due by {}, but ", m[i].path, time(f64::from(by)));
        say += &if late.first == i { "it".into() } else { format!("`{}`", start.path) };
        say += &format!(" starts at {}", said(start, "starts").unwrap_or(""));
        if let Some(t) = said(start, "takes") {
            say += &format!(" and takes {t}");
        }
        // Back along what it waited for, as far as anyone would read.
        let known = &clock.known;
        let path = std::iter::successors(late.up, |a| known.get(a).copied().flatten()?.up).take(100).map(|a| a.0);
        let after = late.after - usize::from(late.first != i && clock.runs[&i].takes > 0.0);
        if after > 0 {
            let some = path.filter(|a| *a != late.first && clock.runs[a].takes > 0.0);
            say += &format!(", and {} can only finish after it", names(m, some, after));
        }
        say += &format!(", so the earliest is {}", time(f64::from(by) + late.by));
        out.push(Diagnostic::error("E704", at(&m[i], "ready_by"), say));
    }
    if clock.left == 0 {
        out.push(Diagnostic::warning("W704", &Span::default(), "there are too many schedules to check them all, so some promised times weren't looked at"));
    }
    out
}

fn time(minutes: f64) -> String {
    let n = minutes.ceil() as u64;
    let day = u64::from(DAY);
    let clock = format!("{:02}:{:02}", n % day / 60, n % 60);
    match n / day {
        0 => clock,
        1 => format!("{clock} the next day"),
        d => format!("{clock}, {d} days later"),
    }
}

/// Types that are the same thing under two names.
pub(crate) fn plain_type(t: &str) -> String {
    let t: String = t.to_lowercase().split_whitespace().collect();
    // What a list or a record holds has two names as well.
    if let Some((name, rest)) = t.split_once('(')
        && let Some(inside) = rest.strip_suffix(')')
        && matches!(name, "array" | "list" | "map" | "struct" | "set")
    {
        return format!("{name}({})", inside.split(',').map(plain_type).collect::<Vec<_>>().join(","));
    }
    let name = t.split('(').next().unwrap_or("");
    match name {
        "string" | "text" | "varchar" | "nvarchar" | "char" | "nchar" | "str" => "string".into(),
        "int" | "integer" | "int32" => "int".into(),
        "bigint" | "long" | "int64" => "bigint".into(),
        "bool" | "boolean" => "bool".into(),
        "double" | "float64" => "double".into(),
        "timestamp" | "datetime" | "datetime2" => "timestamp".into(),
        "numeric" => t.replacen("numeric", "decimal", 1),
        _ => t,
    }
}

/// Whether a word is a type that everyone knows.
pub(crate) fn usual(t: &str) -> bool {
    const REST: &[&str] = &["date", "time", "decimal", "float", "float32", "real", "array", "list", "map", "struct", "json", "variant", "binary", "bytes", "blob", "uuid", "short"];
    REST.contains(&t.to_lowercase().as_str())
        || plain_type(t) != t.to_lowercase()
        || matches!(plain_type(t).as_str(), "string" | "int" | "bigint" | "bool" | "double" | "timestamp")
}

/// Finds columns a contract promises that what's behind it no longer has, or
/// has as another type. It says so only when someone reads them.
fn contracts(m: &Model, feeds: &Feeds) -> Vec<Diagnostic> {
    let all: BTreeSet<Id> = feeds.tree.order.iter().copied().filter(|&i| !m[i].fields.is_empty() && m.is(i, "contract")).collect();
    if all.is_empty() {
        return vec![];
    }
    let mut readers: BTreeMap<(Id, String), BTreeSet<Id>> = BTreeMap::new();
    for &i in &feeds.tree.order {
        for t in m[i].fields.iter().flat_map(|f| &f.from).filter(|t| t.element != i && all.contains(&t.element)) {
            readers.entry((t.element, t.column.as_deref().unwrap_or("").to_ascii_lowercase())).or_default().insert(i);
        }
    }
    let mut out = Vec::new();
    for &c in &all {
        // Anyone who doesn't say which columns they read could read them all.
        let mut any: BTreeSet<Id> = feeds.out(c).iter().copied().filter(|&i| m[i].fields.is_empty() || m[i].fields.iter().any(Field::open)).collect();
        any.extend(readers.get(&(c, String::new())).into_iter().flatten());
        let behind = feeds.into(c);
        let listed = !behind.is_empty() && behind.iter().all(|(s, _)| !m[*s].fields.is_empty() && m[*s].is_leaf());
        let mut held: BTreeMap<String, Vec<(Id, usize)>> = BTreeMap::new();
        for (s, k) in behind.iter().filter(|_| listed).flat_map(|(s, _)| (0..m[*s].fields.len()).map(|k| (*s, k))) {
            held.entry(m[s].fields[k].name.to_ascii_lowercase()).or_default().push((s, k));
        }
        for f in &m[c].fields {
            let low = f.name.to_ascii_lowercase();
            let given: Vec<(Id, usize)> = match &f.from[..] {
                [] if listed => held.get(&low).cloned().unwrap_or_default(),
                // Work done on the way can change the type on purpose.
                [t] if f.how.is_empty() => {
                    let name = t.column.as_deref().unwrap_or("");
                    let Some(k) = m[t.element].fields.iter().position(|f| f.name.eq_ignore_ascii_case(name)) else { continue };
                    vec![(t.element, k)]
                }
                _ => continue,
            };
            let kind = |(s, k): &(Id, usize)| plain_type(&m[*s].fields[*k].kind);
            let fits = given.iter().map(kind).any(|t| t.is_empty() || f.kind.is_empty() || t == plain_type(&f.kind));
            if fits {
                continue;
            }
            let these: Vec<Id> = readers.get(&(c, low)).into_iter().flatten().copied().filter(|i| !any.contains(i)).collect();
            if these.is_empty() && any.is_empty() {
                continue;
            }
            let broken = names(m, these.iter().chain(&any).copied(), these.len() + any.len());
            let why = match given.first() {
                Some(&(s, k)) => format!("`{}` as `{}`, but `{}` is `{}`", f.name, f.kind, column_path(m, s, k), m[s].fields[k].kind),
                None => format!("`{}`, which {} doesn't have", f.name, names(m, behind.iter().map(|b| b.0), behind.len()).replace(" and ", " or ")),
            };
            out.push(Diagnostic::error("E705", &f.at, format!("`{}` promises {why}, so this breaks {broken}", m[c].path)));
        }
    }
    out
}

/// Which platforms can reach each other, as sets that join up.
struct Joined(Vec<u32>);

impl Joined {
    fn top(&mut self, i: Id) -> u32 {
        let mut i = i.0;
        while self.0[i as usize] != i {
            let up = self.0[self.0[i as usize] as usize];
            self.0[i as usize] = up;
            i = up;
        }
        i
    }
    fn join(&mut self, a: Id, b: Id) {
        let (a, b) = (self.top(a), self.top(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

/// Finds pipelines that read across platforms with nothing joining the two. It
/// needs to know both platforms, and something about the network of either.
fn networks(m: &Model, feeds: &Feeds) -> Vec<Diagnostic> {
    let tree = &feeds.tree;
    let mut on: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    let mut ends = BTreeSet::new();
    let mut joined = Joined((0..m.elements.len() as u32).collect());
    for e in m.edges.iter().filter(|e| tree.has(e.from) && tree.has(e.to)) {
        if matches!(e.relation.as_str(), "runs_on" | "stored_in") {
            on.entry(e.from).or_default().push(e.to);
        } else if e.rel().is_some_and(|r| r.follow == Follow::Network) {
            ends.extend([e.from, e.to]);
            joined.join(e.from, e.to);
        }
    }
    if ends.is_empty() {
        return vec![];
    }
    // What's in a network, or in anything a connection ends at, is joined to it.
    let mut near: BTreeMap<Id, Id> = BTreeMap::new();
    let mut known = ends.clone();
    for &i in &tree.order {
        let Some(p) = m[i].parent else { continue };
        let net = if ends.contains(&p) || (p != ROOT && m.is(p, "network")) { Some(p) } else { near.get(&p).copied() };
        if let Some(n) = net {
            near.insert(i, n);
            known.insert(i);
            joined.join(i, n);
        }
    }
    // The nearest thing around an element that says where it is.
    let places = |i: Id| -> Vec<Id> {
        std::iter::successors(Some(i), |i| m[*i].parent.filter(|p| *p != ROOT))
            .map(|i| {
                let e = &m[i];
                let platform = e.layer == "platform" && !["resource_group", "subscription", "tenant"].iter().any(|k| m.is(i, k));
                on.get(&i).into_iter().flatten().copied().chain((platform || ends.contains(&i)).then_some(i)).collect::<Vec<_>>()
            })
            .find(|l| !l.is_empty())
            .unwrap_or_default()
    };
    let mut found: BTreeMap<Id, (Vec<Id>, BTreeSet<u32>, bool)> = BTreeMap::new();
    let mut out = Vec::new();
    for &p in tree.order.iter().filter(|&&p| !feeds.into(p).is_empty()) {
        if !m.is(p, "pipeline") && !m.is(p, "job") {
            continue;
        }
        for &(s, k) in feeds.into(p) {
            for i in [p, s] {
                found.entry(i).or_insert_with(|| {
                    let list = places(i);
                    let tops = list.iter().map(|&x| joined.top(x)).collect();
                    let described = list.iter().any(|x| known.contains(x));
                    (list, tops, described)
                });
            }
            let (a, b) = (&found[&p], &found[&s]);
            let (few, many) = if a.1.len() < b.1.len() { (a, b) } else { (b, a) };
            if few.0.is_empty() || few.1.iter().any(|t| many.1.contains(t)) || !(a.2 || b.2) {
                continue;
            }
            let [x, y] = [a, b].map(|l| names(m, l.0.iter().copied(), l.0.len()));
            let say = format!("`{}` reads `{}`, but nothing joins {x} to {y}. Add a `connects_to` line if there's a network path", m[p].path, m[s].path);
            out.push(Diagnostic::warning("W706", &m.edges[k].at, say));
        }
    }
    out
}
