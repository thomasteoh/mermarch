//! Checks the logic against a second, much simpler version of it, written here
//! from what the documentation says and sharing none of its code. Small designs
//! are checked exhaustively, on the idea that a fault in this sort of logic
//! nearly always shows in a small case. Larger ones are drawn at random.

mod common;
use common::*;
use mermarch_core::access::readers;
use mermarch_core::{Model, ROOT, meaning};
use std::collections::{BTreeMap, BTreeSet};

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }
}

// ---- Who can read what -----------------------------------------------------

/// Two people and three roles. The last role has the grant, and `joins` says
/// who is a member of what. Every simple path from a person to that role is a
/// way in.
fn ways_in(joins: &BTreeSet<(usize, usize)>, who: usize, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    if who == 4 {
        out.push(path.clone());
        return;
    }
    for &(_, to) in joins.iter().filter(|j| j.0 == who) {
        if !path.contains(&to) {
            path.push(to);
            ways_in(joins, to, path, out);
            path.pop();
        }
    }
}

#[test]
fn access_is_right_for_every_small_design() {
    let names = ["ann", "bob", "a", "b", "r"];
    let all: Vec<(usize, usize)> = (0..5).flat_map(|i| (2..5).filter(move |j| *j != i).map(move |j| (i, j))).collect();
    assert_eq!(all.len(), 12);
    for bits in 0..1u32 << all.len() {
        let joins: BTreeSet<_> = all.iter().enumerate().filter(|(k, _)| bits >> k & 1 == 1).map(|x| *x.1).collect();
        let mut src = String::from("ann = person\nbob = person\na = role\nb = role\nr = role\nd = dataset\nr -[grants]-> d\n");
        joins.iter().for_each(|(i, j)| src += &format!("{} -[member_of]-> {}\n", names[*i], names[*j]));
        let m = model(&src);
        let got = readers(&m, m.find("d").unwrap()).unwrap();
        for person in [0, 1] {
            let mut want = Vec::new();
            ways_in(&joins, person, &mut vec![], &mut want);
            // One line for each membership of theirs that leads to the data.
            let doors: BTreeSet<&str> = want.iter().map(|w| names[w[0]]).collect();
            let mine: Vec<Vec<&str>> = got.iter().filter(|g| m[g.who].path == names[person]).map(|g| g.through.iter().map(|i| m[*i].path.as_str()).collect()).collect();
            assert_eq!(mine.iter().map(|w| w[0]).collect::<BTreeSet<_>>(), doors, "{src}");
            assert_eq!(mine.len(), doors.len(), "{mine:?}\n{src}");
            // And each is a real way in.
            for w in &mine {
                assert!(want.iter().any(|x| x.iter().map(|i| names[*i]).eq(w.iter().copied())), "{w:?}\n{src}");
            }
        }
        assert!(!got.is_empty(), "the right exists, even with nobody to use it\n{src}");
    }
}

// ---- What a class reaches --------------------------------------------------

#[derive(Clone, Debug, Default)]
struct Column {
    /// A column, or a whole element when the second is None. `none` is `from none`.
    from: Vec<(usize, Option<usize>)>,
    none: bool,
    class: bool,
    masks: bool,
}

#[derive(Clone, Debug, Default)]
struct Thing {
    parent: Option<usize>,
    class: bool,
    columns: Vec<Column>,
}

#[derive(Clone, Debug, Default)]
struct Design {
    things: Vec<Thing>,
    lines: Vec<(usize, usize)>,
}

impl Design {
    fn path(&self, i: usize) -> String {
        self.things[i].parent.map_or(format!("t{i}"), |p| format!("{}.t{i}", self.path(p)))
    }
    fn kids(&self, i: Option<usize>) -> Vec<usize> {
        (0..self.things.len()).filter(|k| self.things[*k].parent == i).collect()
    }
    fn write(&self, i: usize, out: &mut String) {
        let t = &self.things[i];
        let kids = self.kids(Some(i));
        let kind = if !kids.is_empty() {
            "group"
        } else if t.columns.is_empty() {
            "pipeline"
        } else {
            "dataset"
        };
        *out += &format!("t{i} = {kind} {{\n");
        *out += if t.class { "class pii\n" } else { "" };
        for (k, c) in t.columns.iter().enumerate() {
            let from: Vec<String> = c.from.iter().map(|(e, k)| k.map_or(self.path(*e), |k| format!("{}.c{k}", self.path(*e)))).collect();
            let mut set = Vec::new();
            if c.none {
                set.push("from none".to_string());
            } else if !from.is_empty() {
                set.push(format!("from {}", from.join(", ")));
            }
            set.extend(c.class.then(|| "class pii".into()));
            set.extend(c.masks.then(|| "masks pii".into()));
            *out += &format!("c{k}: int {{ {} }}\n", set.join("; "));
        }
        kids.into_iter().for_each(|k| self.write(k, out));
        *out += "}\n";
    }
    fn source(&self) -> String {
        let mut s = String::from("class pii \"P\" { }\n");
        self.kids(None).into_iter().for_each(|i| self.write(i, &mut s));
        self.lines.iter().for_each(|(a, b)| s += &format!("{} -[data]-> {}\n", self.path(*a), self.path(*b)));
        s
    }

    /// Everything the class reaches, by going over the rules until nothing new
    /// follows. This is slow and plain on purpose.
    fn reaches(&self) -> BTreeSet<String> {
        let n = self.things.len();
        let (mut arrives, mut leaves) = (vec![false; n], vec![false; n]);
        let mut has: Vec<Vec<bool>> = self.things.iter().map(|t| t.columns.iter().map(|c| c.class).collect()).collect();
        // A class on an element is about everything in it, and only a mask
        // takes it off. Marking one column says nothing about the others.
        let mut held = vec![false; n];
        for i in 0..n {
            held[i] = std::iter::successors(Some(i), |i| self.things[*i].parent).any(|i| self.things[i].class);
            if held[i] {
                leaves[i] = true;
                self.things[i].columns.iter().enumerate().for_each(|(k, c)| has[i][k] |= !c.masks);
            }
        }
        loop {
            let before = (arrives.clone(), leaves.clone(), has.clone());
            for &(a, b) in &self.lines {
                arrives[b] |= leaves[a];
            }
            for (i, t) in self.things.iter().enumerate() {
                if let Some(p) = t.parent {
                    arrives[i] |= arrives[p];
                    leaves[p] |= leaves[i];
                }
                if t.columns.is_empty() && self.kids(Some(i)).is_empty() {
                    leaves[i] |= arrives[i];
                }
                for (k, c) in t.columns.iter().enumerate() {
                    let open = c.from.is_empty() && !c.none;
                    let gets = (open && arrives[i]) || (!c.none && c.from.iter().any(|(e, k)| k.map_or(leaves[*e], |k| has[*e][k])));
                    has[i][k] |= gets && !c.masks;
                    leaves[i] |= has[i][k];
                }
            }
            if before == (arrives.clone(), leaves.clone(), has.clone()) {
                break;
            }
        }
        let mut out = BTreeSet::new();
        for i in 0..n {
            has[i].iter().enumerate().filter(|h| *h.1).for_each(|(k, _)| out.extend([format!("{}.c{k}", self.path(i))]));
            if held[i] || has[i].contains(&true) || (arrives[i] && self.things[i].columns.is_empty()) {
                out.insert(self.path(i));
            }
        }
        out
    }
}

fn marked(m: &Model) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for i in m.walk(ROOT) {
        let e = &m[i];
        out.extend((!e.classes.is_empty()).then(|| e.path.clone()));
        out.extend(e.fields.iter().filter(|f| !f.classes.is_empty()).map(|f| format!("{}.{}", e.path, f.name)));
    }
    out
}

fn agree(d: &Design) -> usize {
    let src = d.source();
    let c = read(&src);
    // A few of these say something faulty, such as a class on what masks it.
    if c.failed() {
        return 0;
    }
    assert_eq!(marked(&c.model), d.reaches(), "{src}");
    1
}

/// Three things in a row or in a circle, with every way to join and map them.
#[test]
fn a_class_goes_where_the_rules_say_for_every_small_design() {
    let maps = |other: usize| -> Vec<Column> {
        let from = |from| Column { from, ..Default::default() };
        vec![
            Column::default(),
            Column { none: true, ..Default::default() },
            from(vec![(other, Some(0))]),
            from(vec![(other, None)]),
            Column { masks: true, ..Default::default() },
            Column { masks: true, ..from(vec![(other, Some(0))]) },
        ]
    };
    let pairs = [(0, 1), (1, 0), (0, 2), (2, 0), (1, 2), (2, 1)];
    let mut checked = 0;
    // What the second and third are: nothing inside, or one column of each sort.
    for second in std::iter::once(None).chain(maps(0).into_iter().map(Some)) {
        for third in std::iter::once(None).chain(maps(1).into_iter().map(Some)) {
            for lines in 0..1u32 << pairs.len() {
                // The class is on the first element or on its column, and the
                // second and third are apart or in a group together.
                for shape in 0..4 {
                    let first = Thing { class: shape & 1 == 1, columns: vec![Column { class: shape & 1 == 0, ..Default::default() }], ..Default::default() };
                    let parent = (shape & 2 == 2).then_some(3);
                    let thing = |c: &Option<Column>| Thing { parent, columns: c.iter().cloned().collect(), ..Default::default() };
                    let mut things = vec![first, thing(&second), thing(&third)];
                    if parent.is_some() {
                        things.push(Thing::default());
                    }
                    // In a group, lines to the second go to the group instead.
                    let to = |i: usize| if i == 1 && parent.is_some() && lines >> 5 & 1 == 1 { 3 } else { i };
                    let lines = pairs.iter().enumerate().filter(|(k, _)| lines >> k & 1 == 1).map(|(_, (a, b))| (to(*a), to(*b)));
                    let lines = lines.filter(|(a, b)| !(*a == 3 && *b == 2 || *a == 2 && *b == 3)).collect();
                    checked += agree(&Design { things, lines });
                }
            }
        }
    }
    assert!(checked > 12_000, "only {checked}");
}

#[allow(clippy::needless_range_loop)]
#[test]
fn a_class_goes_where_the_rules_say_in_larger_designs() {
    let mut r = Rng(11);
    let mut checked = 0;
    for _ in 0..4000 {
        let n = 4 + r.below(9);
        // Containers come first, so what's in one always comes after it.
        let groups = r.below(4);
        let mut d = Design { things: vec![Thing::default(); n], lines: vec![] };
        for i in 0..n {
            d.things[i].parent = (i > 0 && groups > 0 && r.below(2) == 0).then(|| r.below(i.min(groups)));
        }
        let leaves: Vec<usize> = (0..n).filter(|i| d.kids(Some(*i)).is_empty()).collect();
        for &i in &leaves {
            d.things[i].columns = vec![Column::default(); r.below(4)];
        }
        for i in 0..n {
            d.things[i].class = r.below(12) == 0;
            for k in 0..d.things[i].columns.len() {
                let mut c = Column { none: r.below(8) == 0, class: r.below(9) == 0, ..Default::default() };
                c.masks = !c.class && r.below(5) == 0;
                for _ in 0..if c.none { 0 } else { r.below(3) } {
                    let e = leaves[r.below(leaves.len())];
                    let columns = d.things[e].columns.len();
                    let from = (e, (columns > 0 && r.below(5) > 0).then(|| r.below(columns)));
                    // Naming one twice, or itself, is an error.
                    if from != (i, Some(k)) && !c.from.contains(&from) {
                        c.from.push(from);
                    }
                }
                d.things[i].columns[k] = c;
            }
        }
        let inside = |a: usize, b: usize| std::iter::successors(Some(a), |i| d.things[*i].parent).any(|i| i == b);
        let mut lines = Vec::new();
        for _ in 0..r.below(2 * n) {
            let (a, b) = (r.below(n), r.below(n));
            if !inside(a, b) && !inside(b, a) {
                lines.push((a, b));
            }
        }
        d.lines = lines;
        checked += agree(&d);
    }
    assert!(checked > 3000, "only {checked}");
}

/// Adding a line or a mapping can only add to what a class reaches, and the
/// order things are written in changes nothing but the drawing.
#[test]
fn order_never_changes_the_meaning() {
    let mut r = Rng(5);
    for _ in 0..400 {
        let n = 6;
        let mut parts: Vec<String> = (0..n)
            .map(|i| {
                let from = if r.below(3) == 0 { String::new() } else { format!(" {{ from t{}.c{} }}", r.below(n), r.below(2)) };
                let class = if i == 0 { "{ class pii }" } else { "" };
                format!("t{i} = dataset {{ c0: int{from}; c1: int {class} }}")
            })
            .collect();
        for _ in 0..r.below(6) {
            let (a, b) = (r.below(n), r.below(n));
            if a != b {
                parts.push(format!("t{a} -[data]-> t{b}"));
            }
        }
        parts.push("class pii \"P\" { }".into());
        parts.push("ann = person\nr = role\nann -[member_of]-> r\nr -[grants]-> t1".into());
        parts.push("rule x \"X\" { for c in every column where c has pii; needs c.dataset.name == \"t0\"; says \"{c}\" }".into());
        let tell = |parts: &[String]| {
            let c = read(&parts.join("\n"));
            assert!(c.model.findings.len() < 100);
            let found: BTreeMap<_, _> = c.model.findings.iter().map(|f| (f.on.as_ref().map(|t| t.path.clone()), f.rule.clone())).collect();
            (marked(&c.model), format!("{found:?}"), readers(&c.model, c.model.find("t1").unwrap()).unwrap().len())
        };
        let want = tell(&parts);
        for _ in 0..3 {
            for i in (1..parts.len()).rev() {
                parts.swap(i, r.below(i + 1));
            }
            assert_eq!(tell(&parts), want, "{}", parts.join("\n"));
        }
    }
}

/// A pattern as a tree, to match in the plainest way there is.
#[derive(Clone)]
enum Pat {
    /// What it's written as, and the letters it takes.
    One(&'static str, &'static str),
    Start,
    End,
    Then(Box<Pat>, Box<Pat>),
    Or(Box<Pat>, Box<Pat>),
    Times(Box<Pat>, &'static str, usize, usize),
}

impl Pat {
    fn write(&self) -> String {
        match self {
            Pat::One(s, _) => s.to_string(),
            Pat::Start => "^".into(),
            Pat::End => "$".into(),
            Pat::Then(a, b) => format!("{}{}", a.write(), b.write()),
            Pat::Or(a, b) => format!("({}|{})", a.write(), b.write()),
            Pat::Times(a, sign, ..) => format!("({}){sign}", a.write()),
        }
    }
    /// Every place a match that starts here can end.
    fn ends(&self, text: &[char], from: usize) -> std::collections::BTreeSet<usize> {
        let one = |yes: bool, to: usize| yes.then_some(to).into_iter().collect();
        match self {
            Pat::One(_, set) => one(text.get(from).is_some_and(|c| set.contains(*c)), from + 1),
            Pat::Start => one(from == 0, from),
            Pat::End => one(from == text.len(), from),
            Pat::Then(a, b) => a.ends(text, from).into_iter().flat_map(|i| b.ends(text, i)).collect(),
            Pat::Or(a, b) => a.ends(text, from).into_iter().chain(b.ends(text, from)).collect(),
            Pat::Times(a, _, least, most) => {
                let (mut now, mut all) = (std::collections::BTreeSet::from([from]), std::collections::BTreeSet::new());
                for n in 0..=*most {
                    if n >= *least {
                        all.extend(&now);
                    }
                    now = now.into_iter().flat_map(|i| a.ends(text, i)).collect();
                }
                all
            }
        }
    }
}

#[test]
fn the_matcher_is_right_for_every_small_pattern() {
    let leaves = [Pat::One("a", "a"), Pat::One("[^a]", "bc"), Pat::One(".", "abc"), Pat::One("[ab]", "ab"), Pat::Start, Pat::End];
    // More turns than there are letters change nothing.
    let grow = |of: &[Pat], with: &[Pat]| {
        let mut out = of.to_vec();
        for a in of {
            for (sign, least, most) in [("*", 0, 5), ("+", 1, 5), ("?", 0, 1), ("{2}", 2, 2), ("{1,2}", 1, 2), ("{2,}", 2, 5)] {
                out.push(Pat::Times(Box::new(a.clone()), sign, least, most));
            }
            for b in with {
                out.push(Pat::Then(Box::new(a.clone()), Box::new(b.clone())));
                out.push(Pat::Or(Box::new(a.clone()), Box::new(b.clone())));
            }
        }
        out
    };
    let all = grow(&grow(&leaves, &leaves), &leaves);
    let mut texts = vec![String::new()];
    for i in 0..40 {
        texts.extend(["a", "b", "c"].map(|c| format!("{}{c}", texts[i])));
    }
    let mut checked = 0;
    for p in &all {
        let written = p.write();
        let Ok(m) = mermarch_core::matcher::Matcher::new(&written) else { continue };
        for t in &texts {
            let cs: Vec<char> = t.chars().collect();
            let want = (0..=cs.len()).any(|i| !p.ends(&cs, i).is_empty());
            assert_eq!(m.matches(t), want, "`{written}` against `{t}`");
            checked += 1;
        }
    }
    assert!(checked > 150_000, "{checked} of {} patterns", all.len());
}

/// Every small set of entities, in every arrangement of parents, against the
/// plain rule: a table holds an entity when a column points at it, at
/// something it's a kind of, or at one of its kinds.
#[test]
fn entities_no_table_holds_for_every_small_design() {
    const N: usize = 4;
    let mut tried = 0;
    for shape in 0..(N + 1).pow(N as u32) {
        let parent: Vec<usize> = (0..N).map(|i| shape / (N + 1).pow(i as u32) % (N + 1)).collect();
        // Itself and everything it's a kind of, or nothing for a ring.
        let line = |i: usize| -> Option<Vec<usize>> {
            let mut out = vec![i];
            while parent[*out.last()?] < N {
                let up = parent[*out.last()?];
                if out.contains(&up) {
                    return None;
                }
                out.push(up);
            }
            Some(out)
        };
        let lines: Option<Vec<Vec<usize>>> = (0..N).map(line).collect();
        for held in 0..1 << N {
            let columns: String = (0..N).filter(|i| held >> i & 1 == 1).map(|i| format!("c{i}: int -> e{i}; ")).collect();
            let mut all: Vec<String> = (0..N).map(|i| if parent[i] < N { format!("entity e{i} : e{}", parent[i]) } else { format!("entity e{i}") }).collect();
            all.push(format!("t = dataset {{ {columns} other: int }}"));
            let c = read(&all.join("\n"));
            tried += 1;
            let Some(lines) = &lines else {
                assert!(c.failed(), "{}", all.join("\n"));
                break;
            };
            assert!(!c.failed(), "{}", say(&c.problems));
            let has = |i: usize| held >> i & 1 == 1;
            let want: BTreeSet<String> =
                (0..N).filter(|&i| held > 0 && !(0..N).any(|j| has(j) && (lines[i].contains(&j) || lines[j].contains(&i)))).map(|i| format!("no table holds `e{i}`")).collect();
            let got: BTreeSet<String> = meaning::review(&c.model).iter().filter(|p| p.code == "W306").map(|p| p.message.split('.').next().unwrap().into()).collect();
            assert_eq!(got, want, "{}", all.join("\n"));
            // The order they're written in makes no difference.
            all.reverse();
            let back = read(&all.join("\n"));
            let turned: BTreeSet<String> = meaning::review(&back.model).iter().filter(|p| p.code == "W306").map(|p| p.message.split('.').next().unwrap().into()).collect();
            assert_eq!(turned, want);
        }
    }
    assert!(tried > 2000, "{tried}");
}

/// Whether an arrow joins entities or boxes can't depend on what comes first.
#[test]
fn order_never_changes_what_an_arrow_joins() {
    let mut r = Rng(11);
    for _ in 0..600 {
        let mut parts: Vec<String> =
            (0..4).map(|i| if r.below(3) == 0 { format!("n{i} = dataset {{ k: int -> n{} }}", r.below(4)) } else { format!("entity n{i} {{ key k }}") }).collect();
        for _ in 0..1 + r.below(4) {
            let (a, b) = (r.below(4), r.below(4));
            let inside = ["->", "-[has]->", "-[\"looks after\"]->", "-[data]->", "-[owns \"one to many\"]->"][r.below(5)];
            parts.push(format!("n{a} {inside} n{b}"));
        }
        let tell = |parts: &[String]| {
            let c = read(&parts.join("\n"));
            let mut codes: Vec<_> = c.problems.iter().map(|p| p.code).collect();
            codes.sort_unstable();
            let ideas: BTreeSet<String> = c.model.relationships.iter().map(|x| format!("{} {} {} {:?}", x.from, x.verb, x.to, x.ratio)).collect();
            let lines: BTreeSet<String> = c.model.edges.iter().map(|e| format!("{} {} {}", c.model[e.from].path, e.relation, c.model[e.to].path)).collect();
            (codes, ideas, lines)
        };
        let want = tell(&parts);
        for _ in 0..3 {
            for i in (1..parts.len()).rev() {
                parts.swap(i, r.below(i + 1));
            }
            assert_eq!(tell(&parts), want, "{}", parts.join("\n"));
        }
    }
}
