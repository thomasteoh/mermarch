//! Writes what a pattern made as ordinary source, for when it gets someone most
//! of the way and they want to change the rest by hand.
//!
//! The text goes at the end of the file, once the pattern is out of it and the
//! decision says in words what it chose. The model is then the same, apart from
//! who made what. The order can change where a drawing also has boxes that only
//! its connections name.

use crate::diag::Span;
use crate::eval::path_part;
use crate::kinds::{End, closest, relation};
use crate::model::*;
use crate::syntax::{RESERVED, math_end};
use crate::{Rich, Run, values};
use std::collections::BTreeSet;
use std::fmt::Write;

/// The deepest a block can be and still be read back.
const DEEPEST: usize = 60;

/// Text in quotes that reads back as it is. Formulas keep their braces, as they
/// do when they're read.
fn quoted(s: &str) -> String {
    let rs: Vec<char> = s.chars().collect();
    let mut out = String::from('"');
    let put = |out: &mut String, c: char| match c {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        c => out.push(c),
    };
    let mut i = 0;
    while i < rs.len() {
        match rs[i] {
            '\\' if rs.get(i + 1) == Some(&'$') => {
                out.push_str("\\\\$");
                i += 1;
            }
            '$' => {
                let end = math_end(&rs, i).unwrap_or(i);
                rs[i..=end].iter().for_each(|c| put(&mut out, *c));
                i = end;
            }
            '{' => out.push_str("\\{"),
            c => put(&mut out, c),
        }
        i += 1;
    }
    out + "\""
}

/// Plain words as a label, where a star would otherwise start italics.
fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if "*`$<[".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    // The signs are safe now, so only quotes, braces and backslashes are left.
    let mut text = String::from('"');
    let mut it = out.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' if it.peek().is_some_and(|n| "*`$<[".contains(*n)) => {
                text.push('\\');
                text.extend(it.next());
            }
            '\\' => text.push_str("\\\\"),
            '"' => text.push_str("\\\""),
            '{' => text.push_str("\\{"),
            '\n' => text.push_str("\\n"),
            c => text.push(c),
        }
    }
    text + "\""
}

/// A name as a declaration or a reference starts with it.
fn name(s: &str) -> String {
    let word = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c == '_' || c.is_ascii_alphanumeric()) && !RESERVED.contains(&s);
    if word(s) {
        return s.into();
    }
    if let Some((base, key)) = s.strip_suffix(']').and_then(|s| s.split_once('['))
        && path_part(s) == s
    {
        return format!("{}[{}]", if word(base) { base.into() } else { quoted(base) }, quoted(key));
    }
    quoted(s)
}

/// The name of a term or an entity, where brackets mean nothing special.
fn idea(s: &str) -> String {
    if s.contains('[') { quoted(s) } else { name(s) }
}

struct Writer<'a> {
    m: &'a Model,
    out: String,
    deep: usize,
}

impl Writer<'_> {
    fn line(&mut self, s: &str) {
        let _ = writeln!(self.out, "{}{s}", "  ".repeat(self.deep));
    }
    fn set(&mut self, word: &str, s: &str) {
        if !s.is_empty() {
            self.line(&format!("{word} {}", quoted(s)));
        }
    }
    fn list<'s>(&mut self, word: &str, all: impl IntoIterator<Item = &'s String>) {
        let all: Vec<String> = all.into_iter().map(|s| quoted(s)).collect();
        if !all.is_empty() {
            self.line(&format!("{word} {}", all.join(", ")));
        }
    }

    /// A label as Markdown. Marks from `ref` lines are added when it's read.
    fn label(&self, r: &Rich, refs: usize) -> String {
        let mut runs: Vec<Run> = r.runs[..r.runs.len().saturating_sub(refs)].to_vec();
        runs.iter_mut().filter(|r| r.cite.is_some()).for_each(|r| r.text = String::new());
        let bare = |r: &Run| Run { text: String::new(), ..r.clone() } == Run::default();
        if runs.iter().all(bare) {
            return plain(&r.plain);
        }
        let key = Rich { plain: r.plain.clone(), runs };
        self.m.wrote.get(&key).map_or_else(|| plain(&r.plain), |s| quoted(s))
    }

    fn path(&self, i: Id) -> String {
        let mut up: Vec<String> = std::iter::successors(Some(i), |i| self.m[*i].parent).filter(|i| *i != ROOT).map(|i| name(&self.m[i].name)).collect();
        up.reverse();
        up.join(".")
    }
    fn target(&self, t: &Target) -> String {
        let path = self.path(t.element);
        t.column.as_ref().map_or(path.clone(), |c| format!("{path}.{}", if path_part(c) == *c && !c.contains('[') { name(c) } else { quoted(c) }))
    }

    fn element(&mut self, i: Id) -> Result<(), String> {
        if self.deep > DEEPEST {
            return Err(format!("`{}` is nested too deeply to write out", self.m[i].path));
        }
        let e = &self.m[i];
        let mut head = format!("{} = {}", name(&e.name), e.kind);
        let label = self.label(&e.label, e.refs.len());
        if label != plain(&e.name) || !e.detail.is_empty() {
            head += &format!(" {label}");
        }
        if !e.detail.is_empty() {
            head += &format!(" {}", self.label(&e.detail, 0));
        }
        let (at, was) = (self.out.len(), self.deep);
        self.line(&(head.clone() + " {"));
        let body = self.out.len();
        self.deep += 1;
        self.settings(i);
        e.fields.iter().for_each(|f| self.field(f));
        for &c in &e.children {
            self.element(c)?;
        }
        self.deep = was;
        if self.out.len() == body {
            self.out.truncate(at);
            self.line(&head);
        } else {
            self.line("}");
        }
        Ok(())
    }

    fn settings(&mut self, i: Id) {
        let m = self.m;
        let (e, up) = (&m[i], e_up(m, i));
        self.list("ref", &e.refs);
        if !e.tip.is_empty() {
            let tip = self.label(&e.tip, 0);
            self.line(&format!("tip {tip}"));
        }
        // What's handed down needn't be said again.
        let root = up.parent.is_none();
        let domain = if root && !e.is_leaf() { e.label.plain.replace('\n', " ") } else { up.domain.clone() };
        if e.domain != domain {
            self.set("domain", &e.domain);
        }
        if e.owner != up.owner {
            self.set("owner", &e.owner);
        }
        if e.layer != m.kinds.layer(&e.kind) {
            self.set("layer", &e.layer);
        }
        if e.icon != m.kinds.icon(&e.kind) {
            self.set("icon", &e.icon);
        }
        self.set("meta", &e.meta);
        if e.product != m.kinds.product(&e.kind) {
            self.set("product", &e.product);
        }
        self.set("picture", e.picture.as_ref().map_or("", |p| &p.0));
        self.set("alt", e.alt.as_ref().map_or("", |a| &a.0));
        self.set("tone", e.tone.map_or("", |t| t.word()));
        self.set("status", e.status.map_or("", |t| t.word()));
        self.set("look", e.style.look.map_or("", |t| t.word()));
        self.set("shape", e.style.shape.map_or("", |t| t.word()));
        self.list("style", &e.style.names);
        self.list("tag", &e.tags);
        self.list("class", e.classes.iter().filter(|c| !matches!(c.origin, Origin::Inferred { .. })).map(|c| &c.class));
        self.list("grain", &e.grain);
        self.set("formula", &e.formula);
        self.set("means", &e.term);
        self.set("unit", &e.unit);
        if let Some(a) = e.arrange {
            let cols = if e.cols > 0 { format!(", {}", quoted(&e.cols.to_string())) } else { String::new() };
            self.line(&format!("layout {}{cols}", a.word()));
        }
        // `Other` is where anything without a band ends up by itself.
        let column = e.column.filter(|_| e.column != up.column).and_then(|c| m.ask.columns.get(c));
        let band = e.band.filter(|_| e.band != up.band).and_then(|b| m.ask.bands.get(b)).filter(|b| *b != "Other" || !root);
        self.list("at", column.into_iter().chain(band));
        for (k, p) in e.props.iter().filter(|p| !p.1.default) {
            self.line(&format!("{k} {}", value(&p.value)));
        }
        for d in m.decisions.iter().filter(|d| d.element == i) {
            let to: Vec<String> = d.addresses.iter().map(|t| self.target(t)).collect();
            if !to.is_empty() {
                self.line(&format!("addresses {}", to.join(", ")));
            }
            self.list("choose", &d.choose);
            self.list("over", &d.over);
            self.set("because", &d.because);
        }
    }

    fn field(&mut self, f: &Field) {
        let mut head = if path_part(&f.name) == f.name { name(&f.name) } else { quoted(&f.name) };
        let kind = match f.kind.strip_suffix(')').and_then(|k| k.split_once('(')) {
            Some((word, inside)) => format!("{word}({})", inside.split(", ").map(quoted).collect::<Vec<_>>().join(", ")),
            None => f.kind.clone(),
        };
        head += &format!(": {kind}");
        if f.key {
            head += " key";
        }
        if !f.entity.is_empty() {
            head += &format!(" -> {}", quoted(&f.entity));
        }
        let (at, was) = (self.out.len(), self.deep);
        self.line(&(head.clone() + " {"));
        let body = self.out.len();
        self.deep += 1;
        self.set("unit", &f.unit);
        self.set("means", &f.term);
        self.set("note", &f.note);
        self.set("null", &f.null);
        self.list("values", &f.values);
        for (word, yes) in [("balance", f.balance), ("watermark", f.watermark)] {
            self.set(word, if yes { "yes" } else { "" });
        }
        self.list("class", f.classes.iter().filter(|c| !matches!(c.origin, Origin::Inferred { .. })).map(|c| &c.class));
        self.set("how", &f.how);
        self.list("masks", &f.masks);
        let from: Vec<String> = f.from.iter().map(|t| self.target(t)).collect();
        if !from.is_empty() {
            self.line(&format!("from {}", from.join(", ")));
        } else if f.made {
            self.line("from none");
        }
        self.deep = was;
        if self.out.len() == body {
            self.out.truncate(at);
            self.line(&head);
        } else {
            self.line("}");
        }
    }

    /// A block, or its first line alone when there's nothing in it.
    fn block(&mut self, head: String, body: impl FnOnce(&mut Self)) {
        let at = self.out.len();
        self.line(&format!("{head} {{"));
        let inside = self.out.len();
        self.deep += 1;
        body(self);
        self.deep -= 1;
        if self.out.len() == inside {
            self.out.truncate(at);
            self.line(&head);
        } else {
            self.line("}");
        }
    }

    fn class(&mut self, c: &Class) {
        self.block(format!("class {} {}", idea(&c.name), quoted(&c.label)), |w| {
            w.set("means", &c.means);
            w.set("owner", &c.owner);
        });
    }

    fn term(&mut self, t: &Term) {
        self.block(format!("term {} {}", idea(&t.name), quoted(&t.label)), |w| {
            w.set("means", &t.means);
            w.set("owner", &t.owner);
            w.list("also", &t.also);
        });
    }

    /// What its parent hands down needn't be said again.
    fn entity(&mut self, n: &Entity) {
        let up = self.m.entities.iter().find(|u| u.name == n.parent);
        let parent = if n.parent.is_empty() { String::new() } else { format!(" : {}", idea(&n.parent)) };
        self.block(format!("entity {}{parent} {}", idea(&n.name), quoted(&n.label)), |w| {
            w.set("means", &n.means);
            w.list("key", n.key.iter().filter(|_| n.own_key));
            if up.is_none_or(|u| u.owner != n.owner) {
                w.set("owner", &n.owner);
            }
            if up.is_none_or(|u| u.domain != n.domain) {
                w.set("domain", &n.domain);
            }
        });
    }

    fn relationship(&mut self, r: &Relationship) {
        let ratio = r.ratio.map_or(String::new(), |x| format!(" {}", quoted(x.word())));
        // Without a verb, how many of each stands alone.
        let inside = if r.verb.is_empty() { ratio.trim_start().to_string() } else { quoted(&r.verb) + &ratio };
        let arrow = if inside.is_empty() { "->".into() } else { format!("-[{inside}]->") };
        let means = if r.means.is_empty() { String::new() } else { format!(" {{ means {} }}", quoted(&r.means)) };
        self.line(&format!("{} {arrow} {}{means}", idea(&r.from), idea(&r.to)));
    }

    fn edge(&mut self, e: &Edge) {
        let usual = relation(&e.relation).unwrap_or(e.line).head();
        let (arrow, head, tail) = match (e.both, e.relation.as_str()) {
            (false, "") => ("->".to_string(), usual, End::None),
            (false, r) => (format!("-[{r}]->"), usual, End::None),
            (true, "") if (e.head, e.tail) == (End::None, End::None) => ("--".into(), End::None, End::None),
            (true, "") => ("<->".into(), usual, usual),
            (true, r) => (format!("<-[{r}]->"), usual, usual),
        };
        let mut s = format!("{} {arrow} {}", self.path(e.from), self.path(e.to));
        if !e.label.is_empty() || !e.label.runs.is_empty() {
            s += &format!(" {}", self.label(&e.label, 0));
        }
        let mut props = Vec::new();
        if e.head != head {
            props.push(format!("head {}", e.head.word()));
        }
        if e.tail != tail {
            props.push(format!("tail {}", e.tail.word()));
        }
        if !e.tip.is_empty() {
            props.push(format!("tip {}", self.label(&e.tip, 0)));
        }
        if let Some(t) = e.status {
            props.push(format!("status {}", t.word()));
        }
        if e.weight > 0 {
            props.push(format!("weight \"{}\"", e.weight));
        }
        if e.volume > 0.0 {
            props.push(format!("volume {}", quoted(&format!("{} {}", e.volume, e.unit))));
        }
        if !props.is_empty() {
            s += &format!(" {{ {} }}", props.join("; "));
        }
        self.line(&s);
    }
}

fn e_up(m: &Model, i: Id) -> &Element {
    &m[m[i].parent.unwrap_or(ROOT)]
}

fn value(v: &PropValue) -> String {
    match v {
        PropValue::Yes(b) => if *b { "yes" } else { "no" }.into(),
        PropValue::Number(n) => quoted(&values::show(*n)),
        PropValue::Text(s) => quoted(s),
        PropValue::List(l) => format!("[{}]", l.iter().map(value).collect::<Vec<_>>().join(", ")),
    }
}

/// Everything a pattern made, as source for the end of the file.
pub fn eject(m: &Model, pattern: &str) -> Result<String, String> {
    let Some(p) = m.patterns.iter().find(|p| p.name == pattern) else {
        let near = closest(pattern, m.patterns.iter().map(|p| p.name.as_str())).map_or(String::new(), |c| format!(", did you mean `{c}`?"));
        return Err(format!("there's no pattern called `{pattern}`{near}"));
    };
    let mine = |o: &Origin| matches!(o, Origin::Generated { from, decision: Some(_), .. } if from == pattern);
    // Patterns work at the top level, and what's inside goes with it. Lines
    // from modules count when the pattern used the module.
    let all: Vec<Id> = m[ROOT].children.iter().copied().filter(|i| mine(&m[*i].origin)).collect();
    let whole: BTreeSet<Id> = all.iter().flat_map(|i| std::iter::once(*i).chain(m.walk(*i))).collect();
    let used: BTreeSet<&Span> = whole.iter().map(|i| &m[*i].at).collect();
    let ours = |o: &Origin| mine(o) || matches!(o, Origin::Generated { at, decision: Some(_), .. } if used.contains(at));
    // A decision says what it addresses itself.
    let edges: Vec<&Edge> = m.edges.iter().filter(|e| ours(&e.origin) && e.relation != "addresses").collect();
    let terms: Vec<&Term> = m.terms.iter().filter(|t| ours(&t.origin)).collect();
    let entities: Vec<&Entity> = m.entities.iter().filter(|n| ours(&n.origin)).collect();
    let relationships: Vec<&Relationship> = m.relationships.iter().filter(|r| ours(&r.origin)).collect();
    let classes: Vec<&Class> = m.classes.iter().filter(|c| ours(&c.origin)).collect();
    let words = classes.iter().map(|c| &c.origin).chain(terms.iter().map(|t| &t.origin)).chain(entities.iter().map(|n| &n.origin)).chain(relationships.iter().map(|r| &r.origin));
    let made = whole.iter().map(|i| &m[*i].origin).chain(edges.iter().map(|e| &e.origin)).chain(words);
    let chose: BTreeSet<&str> = made.filter_map(Origin::decision).collect();
    if chose.is_empty() {
        return Err(format!("the pattern `{pattern}` hasn't made anything, because no decision that fits chooses it"));
    }
    let mut w = Writer { m, out: String::new(), deep: 0 };
    let chose: Vec<String> = chose.into_iter().map(|d| format!("`{}`", d.replace('\n', " "))).collect();
    w.line(&format!("# From the pattern `{pattern}`, which {} chose. Take the pattern out, and change", chose.join(", ")));
    w.line(&format!("# `choose {pattern}` to words, such as `choose {}`.", quoted(&format!("{}, written out", p.label.replace(['\n', '`'], " ")))));
    classes.into_iter().for_each(|c| w.class(c));
    terms.into_iter().for_each(|t| w.term(t));
    entities.into_iter().for_each(|n| w.entity(n));
    for i in all {
        w.element(i)?;
    }
    for r in m.rules.iter().filter(|r| r.members.len() > 1 && r.members.iter().any(|i| whole.contains(i))) {
        let names: Vec<String> = r.members.iter().map(|i| w.path(*i)).collect();
        w.line(&format!("{} {}", if r.row { "row" } else { "column" }, names.join(", ")));
    }
    edges.into_iter().for_each(|e| w.edge(e));
    relationships.into_iter().for_each(|r| w.relationship(r));
    Ok(w.out)
}
