pub use crate::defs::*;
use crate::diag::Span;
use crate::kinds::*;
use crate::rich::{Rich, Run};
use crate::theme::{Change, Interact, Key, Paint, Style, StyleRule};
use crate::types::Kinds;
use serde::{Serialize, Serializer};
use std::sync::Arc;

/// The shape of the model as JSON. It changes only when that shape does.
pub const MODEL_FORMAT: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub u32);

pub const ROOT: Id = Id(0);

#[derive(Clone, Debug, Default)]
pub struct Element {
    /// Built from names and loop keys, never from positions.
    pub path: String,
    pub name: String,
    pub kind: String,
    /// The nearest kind that comes with the tool. Icons go by it.
    pub base: &'static str,
    pub label: Rich,
    pub detail: Rich,
    pub meta: String,
    /// What it's made with, such as PostgreSQL. A drawing says it before `detail`.
    pub product: String,
    pub tip: Rich,
    pub icon: String,
    /// A large image across the card, by the name a renderer finds it with.
    pub picture: Option<(String, Span)>,
    /// The picture in words.
    pub alt: Option<(String, Span)>,
    pub tone: Option<Tone>,
    pub status: Option<Status>,
    pub layer: String,
    pub domain: String,
    pub owner: String,
    pub tags: Vec<String>,
    pub classes: Vec<Mark>,
    pub fields: Vec<Field>,
    pub grain: Vec<String>,
    pub grain_at: Span,
    pub formula: String,
    pub term: String,
    pub term_at: Span,
    pub unit: String,
    pub arrange: Option<Arrange>,
    pub cols: usize,
    pub parent: Option<Id>,
    pub children: Vec<Id>,
    /// Elements folded away by `depth`.
    pub hidden: usize,
    /// Its place on a board, by position in `Ask::columns` and `Ask::bands`.
    /// Inherited from the container. With no bands, everything is in band 0.
    pub column: Option<usize>,
    pub band: Option<usize>,
    /// Keys of the references it cites with `ref`, in order. Their marks are
    /// already at the end of `label`, so don't draw them again.
    pub refs: Vec<String>,
    /// Look, shape and named styles set on the element itself.
    pub style: Style,
    /// Where it asks for each of those names.
    pub styled: Vec<Span>,
    /// Settled by `theme::dress`.
    pub paint: Paint,
    /// The element a focus view is built around.
    pub root: bool,
    /// Values for the properties its kind declares, or free ones on a `box`.
    pub props: std::collections::BTreeMap<String, Prop>,
    pub origin: Origin,
    pub at: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Prop {
    pub value: PropValue,
    /// Whether it's the kind's default, and nobody wrote it here.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
    pub at: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum PropValue {
    Yes(bool),
    Number(f64),
    Text(String),
    List(Vec<PropValue>),
}

/// Where a fact came from.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase", tag = "by")]
pub enum Origin {
    /// A person wrote it.
    #[default]
    Declared,
    /// A pattern or module made it. `from` names what, `at` is where it was
    /// used, and `decision` is the decision that chose the pattern.
    Generated {
        from: String,
        at: Span,
        #[serde(skip_serializing_if = "Option::is_none")]
        decision: Option<String>,
    },
    /// The compiler worked it out. `why` says how.
    Inferred { why: String },
}

impl Origin {
    pub fn is_declared(&self) -> bool {
        *self == Origin::Declared
    }
    /// The decision that chose the pattern this came from.
    pub fn decision(&self) -> Option<&str> {
        if let Origin::Generated { decision, .. } = self { decision.as_deref() } else { None }
    }
    pub fn is_inferred(&self) -> bool {
        matches!(self, Origin::Inferred { .. })
    }
    pub fn is_generated(&self) -> bool {
        matches!(self, Origin::Generated { .. })
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub key: bool,
    pub entity: String,
    pub unit: String,
    pub term: String,
    /// What it is, in words that are only about this column.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub null: String,
    pub values: Vec<String>,
    pub balance: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<Mark>,
    /// The columns it comes from. A target with no column means the whole
    /// dataset, which is coarse.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<Target>,
    /// Whether the pipeline makes it, so it has no source by design.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub made: bool,
    /// Names in `from` that nothing has now, as written. `diff` says what
    /// they lost.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub how: String,
    /// Classes that stop here, by the author's claim.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<String>,
    /// Whether a traced drawing only knows that data could come this way.
    #[serde(skip)]
    pub maybe: bool,
    /// Whether an incremental load can tell new rows by it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub watermark: bool,
    pub at: Span,
}

impl Field {
    /// Whether it gets whatever arrives at its dataset, as nobody said more.
    pub fn open(&self) -> bool {
        self.from.is_empty() && !self.made
    }
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub from: Id,
    pub to: Id,
    pub relation: String,
    pub line: Line,
    pub label: Rich,
    pub head: End,
    pub tail: End,
    pub both: bool,
    pub tip: Rich,
    pub status: Option<Status>,
    pub origin: Origin,
    /// 1 to 5, or 0 when not given.
    pub weight: u8,
    pub volume: f64,
    pub unit: String,
    /// How many connections this one stands for.
    pub count: usize,
    /// The columns it joins, by position, in a drawing that traces a column.
    pub rows: (Option<usize>, Option<usize>),
    pub at: Span,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub row: bool,
    pub members: Vec<Id>,
    pub at: Span,
}

#[derive(Clone, Debug, Serialize)]
pub struct Term {
    pub name: String,
    pub label: String,
    pub means: String,
    pub owner: String,
    pub also: Vec<String>,
    #[serde(skip)]
    pub origin: Origin,
    pub at: Span,
}

#[derive(Clone, Debug, Serialize)]
pub struct Entity {
    pub name: String,
    pub label: String,
    pub means: String,
    pub owner: String,
    pub key: Vec<String>,
    /// The entity this is a kind of, or empty. It hands down its owner, domain
    /// and key.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub parent: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub domain: String,
    /// Whether the key is its own, and not its parent's.
    #[serde(skip)]
    pub own_key: bool,
    /// Whether several tables or entities have its key, because it's a name
    /// such as `id`, so having it says nothing.
    #[serde(skip)]
    pub vague: bool,
    #[serde(skip)]
    pub origin: Origin,
    pub at: Span,
}

/// What one entity has to do with another, such as a customer places orders.
#[derive(Clone, Debug, Serialize)]
pub struct Relationship {
    pub from: String,
    pub to: String,
    pub verb: String,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "ratio_word")]
    pub ratio: Option<Ratio>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub means: String,
    #[serde(skip)]
    pub origin: Origin,
    pub at: Span,
}

fn ratio_word<S: Serializer>(r: &Option<Ratio>, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(r.map_or("", Ratio::word))
}

/// What the source asks of the drawing. It never changes the model.
#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub title: String,
    pub direction: Option<Direction>,
    pub labels: Option<Labels>,
    pub show: Vec<Show>,
    pub only: Vec<Id>,
    pub depth: usize,
    pub view: Option<View>,
    /// Redraws everything from this element, `hops` steps each way.
    pub focus: Option<Id>,
    pub hops: usize,
    pub columns: Vec<String>,
    pub bands: Vec<String>,
    /// Line styles to show, all when empty.
    pub lines: Vec<Line>,
    /// Smallest title on paper that `check` accepts, in points.
    pub min_text: Option<f64>,
    pub theme: Option<(String, Span)>,
    /// Style rules in the drawing itself, after the theme's. Views share them.
    pub styles: Arc<Vec<StyleRule>>,
    pub interact: Option<Interact>,
    /// A picture at the top of the drawing, and the same in words.
    pub logo: Option<(String, Span)>,
    pub alt: Option<(String, Span)>,
    /// Words under a standalone drawing, and the small print at its foot.
    pub caption: String,
    pub footer: Vec<String>,
    /// Whether a standalone drawing has a line round it.
    pub border: Option<bool>,
    pub legend: Option<LegendAt>,
    /// The width and height of the page to fill, in any unit, and whether it
    /// can lie on its side. Whoever draws it says so, never the source.
    pub room: Option<(f64, f64, bool)>,
    /// What the drawing changes in its theme. `theme::choose` applies it.
    pub changes: Arc<Vec<Change>>,
    /// Where the last of those changes is.
    pub changed: Option<Span>,
    /// Keeps only what feeds an element, or what it feeds.
    pub trace: Option<Along>,
    /// Keeps only the reasons for an element.
    pub why: Option<Target>,
    /// Whether cards list only the columns that a trace reached.
    pub path: bool,
    /// The named trace whose steps are numbered.
    pub follow: Option<String>,
}

/// A source that cards and lines cite.
#[derive(Clone, Debug, Serialize)]
pub struct Reference {
    pub key: String,
    /// a, b, ... z, aa. The same in every figure from one file.
    pub letter: String,
    pub label: Rich,
    /// The words as written. They may hold a citation such as `[@smith2024]`,
    /// for a document to read.
    pub raw: String,
    /// A web address, or empty.
    pub link: String,
    pub at: Span,
}

/// `view name "Label" { ... }`. A file has these or one unnamed view.
#[derive(Clone, Debug)]
pub struct NamedView {
    pub name: String,
    pub label: String,
    pub ask: Ask,
    /// The environment it asks for with `use`. To draw it, compile with
    /// `CompileOptions::view`, which picks the environment as well.
    pub env: Option<String>,
    /// How it arranges the top level, and in how many columns.
    pub arrange: (Option<Arrange>, usize),
    pub at: Span,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub elements: Vec<Element>, // the first is the root
    pub edges: Vec<Edge>,
    pub rules: Vec<Rule>,
    pub terms: Vec<Term>,
    pub entities: Vec<Entity>,
    /// Between entities, in the order they're written.
    pub relationships: Vec<Relationship>,
    /// In the order of their letters.
    pub refs: Vec<Reference>,
    /// Styles the legend explains, settled by `theme::dress`.
    pub keys: Vec<Key>,
    /// How to paint the cards that a view makes itself, by id, such as
    /// `entity:customer`. Settled by `theme::dress`.
    pub cards: std::collections::BTreeMap<String, Paint>,
    pub ask: Ask,
    pub views: Vec<NamedView>,
    /// Every kind, the tool's own included.
    pub kinds: Kinds,
    pub classes: Vec<Class>,
    pub checks: Vec<RuleDef>,
    pub waivers: Vec<Waiver>,
    pub controls: Vec<Control>,
    pub patterns: Vec<PatternDef>,
    pub decisions: Vec<Decision>,
    pub traces: Vec<Trace>,
    pub moves: Vec<Moved>,
    /// Where a rule doesn't hold, waived or not. Settled by `Stage::govern`.
    pub findings: Vec<Finding>,
    pub environments: Vec<Environment>,
    /// The environment this model is for. None is the shared design.
    pub env: Option<String>,
    /// What a view leaves out on purpose, for the reader to see.
    pub notes: Vec<String>,
    /// The Markdown behind styled labels that patterns made, for `eject`.
    pub(crate) wrote: std::collections::BTreeMap<Rich, String>,
}

impl std::ops::Index<Id> for Model {
    type Output = Element;
    fn index(&self, i: Id) -> &Element {
        &self.elements[i.0 as usize]
    }
}
impl std::ops::IndexMut<Id> for Model {
    fn index_mut(&mut self, i: Id) -> &mut Element {
        &mut self.elements[i.0 as usize]
    }
}

impl Default for Model {
    fn default() -> Self {
        Self {
            elements: vec![Element::default()],
            edges: vec![],
            rules: vec![],
            terms: vec![],
            entities: vec![],
            relationships: vec![],
            refs: vec![],
            keys: vec![],
            cards: Default::default(),
            ask: Ask::default(),
            views: vec![],
            kinds: Kinds::default(),
            classes: vec![],
            checks: vec![],
            waivers: vec![],
            controls: vec![],
            patterns: vec![],
            decisions: vec![],
            traces: vec![],
            moves: vec![],
            findings: vec![],
            environments: vec![],
            env: None,
            notes: vec![],
            wrote: Default::default(),
        }
    }
}

impl Edge {
    pub fn rel(&self) -> Option<&'static Relation> {
        relation_named(&self.relation)
    }
    /// The arrow as it's written.
    pub fn arrow(&self) -> String {
        match (self.both, self.relation.as_str()) {
            (true, "") if (self.head, self.tail) == (End::None, End::None) => "--".into(),
            (true, "") => "<->".into(),
            (true, r) => format!("<-[{r}]->"),
            (false, "") => "->".into(),
            (false, r) => format!("-[{r}]->"),
        }
    }
    /// Which way things move. Data runs against the arrow of `reads`.
    pub fn flow(&self) -> (Id, Id) {
        if self.rel().is_some_and(|r| r.against) { (self.to, self.from) } else { (self.from, self.to) }
    }
}

impl Element {
    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }
    pub fn field(&self, name: &str) -> Option<&Field> {
        let low = name.to_lowercase();
        self.fields.iter().find(|f| f.name.eq_ignore_ascii_case(name) || (!f.name.is_ascii() && f.name.to_lowercase() == low))
    }
    /// The line under the name: what it's made with, then the detail.
    pub fn under(&self) -> Rich {
        Rich::from(self.product.as_str()).then(", ", self.detail.clone())
    }
    pub fn glyph(&self) -> &'static str {
        kind(if self.base.is_empty() { &self.kind } else { self.base }).map_or("", |k| k.glyph)
    }
}

/// Drawing order, where everything inside an element is one unbroken stretch.
pub(crate) struct Spans {
    pub order: Vec<Id>,
    at: Vec<(usize, usize)>,
}

impl Spans {
    /// The positions of an element and everything inside it.
    pub fn of(&self, i: Id) -> (usize, usize) {
        self.at[i.0 as usize]
    }
    pub fn has(&self, i: Id) -> bool {
        self.of(i).0 != usize::MAX
    }
}

impl Model {
    /// Everything under an element, parents first, in drawing order.
    pub fn walk(&self, from: Id) -> Vec<Id> {
        let mut out = Vec::new();
        let mut todo: Vec<Id> = self[from].children.iter().rev().copied().collect();
        while let Some(i) = todo.pop() {
            out.push(i);
            todo.extend(self[i].children.iter().rev());
        }
        out
    }
    pub(crate) fn spans(&self) -> Spans {
        let order = self.walk(ROOT);
        let mut at = vec![(usize::MAX, 0); self.elements.len()];
        for (i, id) in order.iter().enumerate() {
            at[id.0 as usize] = (i, i + 1);
        }
        for id in order.iter().rev() {
            if let Some(p) = self[*id].parent {
                at[p.0 as usize].1 = at[p.0 as usize].1.max(at[id.0 as usize].1);
            }
        }
        Spans { order, at }
    }
    pub fn leaves(&self, from: Id) -> Vec<Id> {
        if self[from].is_leaf() {
            return vec![from];
        }
        self.walk(from).into_iter().filter(|&i| self[i].is_leaf()).collect()
    }
    pub fn child(&self, of: Id, name: &str) -> Option<Id> {
        self[of].children.iter().copied().find(|&c| self[c].name == name)
    }
    pub fn within(&self, mut a: Id, b: Id) -> bool {
        loop {
            if a == b {
                return true;
            }
            match self[a].parent {
                Some(p) => a = p,
                None => return false,
            }
        }
    }
    pub fn find(&self, path: &str) -> Option<Id> {
        self.walk(ROOT).into_iter().find(|&i| self[i].path == path)
    }
    /// Finds an element by its path today, or by one it had before a `moved`.
    pub fn find_moved(&self, path: &str) -> Option<Id> {
        let mut path = path;
        for _ in 0..=self.moves.len().min(100) {
            if let Some(i) = self.find(path) {
                return Some(i);
            }
            path = &self.moves.iter().find(|m| m.from == path)?.to;
        }
        None
    }
    /// Whether an element's kind is `kind`, or is built on it.
    pub fn is(&self, i: Id, kind: &str) -> bool {
        self.kinds.is(&self[i].kind, kind)
    }
    /// The model as a named view asks for it. The environment stays as it is.
    pub fn named_view(&self, name: &str) -> Option<Model> {
        let v = self.views.iter().find(|v| v.name == name)?;
        let mut m = self.clone();
        m.turn(v);
        Some(m)
    }
    pub(crate) fn turn(&mut self, v: &NamedView) {
        self.ask = v.ask.clone();
        (self[ROOT].arrange, self[ROOT].cols) = v.arrange;
    }
    pub fn class(&self, name: &str) -> Option<&Class> {
        self.classes.iter().find(|c| c.name == name)
    }
    pub fn term(&self, name: &str) -> Option<&Term> {
        self.terms.iter().find(|t| t.name == name)
    }
    /// The references whose marks show in this drawing, in letter order.
    pub fn cited(&self) -> Vec<&Reference> {
        let mut seen = std::collections::BTreeSet::new();
        let mut see = |r: &Rich| seen.extend(r.runs.iter().filter_map(|r| r.cite.clone()));
        for i in self.walk(ROOT) {
            see(&self[i].label);
            if !self[i].paint.hides("detail") {
                see(&self[i].detail);
            }
        }
        self.edges.iter().for_each(|e| see(&e.label));
        self.refs.iter().filter(|r| seen.contains(&r.key)).collect()
    }
    pub fn entity(&self, name: &str) -> Option<&Entity> {
        self.entities.iter().find(|t| t.name == name)
    }
}

impl Serialize for Model {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct E<'a> {
            id: &'a str,
            kind: &'a str,
            label: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            detail: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            meta: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            product: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            tip: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            parent: Option<&'a str>,
            layer: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            domain: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            owner: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            tone: Option<Tone>,
            #[serde(skip_serializing_if = "Option::is_none")]
            status: Option<Status>,
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            tags: &'a [String],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            columns: &'a [Field],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            grain: &'a [String],
            #[serde(skip_serializing_if = "str::is_empty")]
            formula: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            term: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            unit: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            icon: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            picture: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            alt: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            look: Option<Look>,
            #[serde(skip_serializing_if = "Option::is_none")]
            shape: Option<Shape>,
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            styles: &'a [String],
            #[serde(skip_serializing_if = "Option::is_none")]
            board: Option<Place<'a>>,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            refs: Vec<&'a str>,
            #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
            props: &'a std::collections::BTreeMap<String, Prop>,
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            classes: &'a [Mark],
            #[serde(skip_serializing_if = "Origin::is_declared")]
            origin: &'a Origin,
            at: &'a Span,
        }
        #[derive(Serialize)]
        struct Place<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            column: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            band: Option<&'a str>,
        }
        #[derive(Serialize)]
        struct Board<'a> {
            columns: &'a [String],
            bands: &'a [String],
        }
        #[derive(Serialize)]
        struct R<'a> {
            from: &'a str,
            to: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            relation: &'a str,
            line: Line,
            #[serde(skip_serializing_if = "str::is_empty")]
            label: &'a str,
            #[serde(skip_serializing_if = "str::is_empty")]
            tip: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            status: Option<Status>,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            refs: Vec<&'a str>,
            head: End,
            tail: End,
            #[serde(skip_serializing_if = "std::ops::Not::not")]
            both: bool,
            #[serde(skip_serializing_if = "no_weight")]
            weight: u8,
            #[serde(skip_serializing_if = "no_volume")]
            volume: f64,
            #[serde(skip_serializing_if = "str::is_empty")]
            unit: &'a str,
            #[serde(skip_serializing_if = "alone")]
            count: usize,
            #[serde(skip_serializing_if = "Origin::is_declared")]
            origin: &'a Origin,
            at: &'a Span,
        }
        fn alone(n: &usize) -> bool {
            *n == 1
        }
        fn no_weight(w: &u8) -> bool {
            *w == 0
        }
        fn no_volume(v: &f64) -> bool {
            *v == 0.0
        }
        #[derive(Serialize)]
        struct M<'a> {
            format: u32,
            #[serde(skip_serializing_if = "str::is_empty")]
            title: &'a str,
            elements: Vec<E<'a>>,
            connections: Vec<R<'a>>,
            terms: &'a [Term],
            entities: &'a [Entity],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            relationships: &'a [Relationship],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            refs: &'a [Reference],
            #[serde(skip_serializing_if = "Option::is_none")]
            board: Option<Board<'a>>,
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            notes: &'a [String],
            #[serde(skip_serializing_if = "Option::is_none")]
            environment: Option<&'a str>,
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            environments: &'a [Environment],
            #[serde(skip_serializing_if = "Vec::is_empty")]
            kinds: Vec<K<'a>>,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            views: Vec<V<'a>>,
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            classes: &'a [Class],
            #[serde(skip_serializing_if = "Vec::is_empty")]
            rules: Vec<D<'a>>,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            patterns: Vec<D<'a>>,
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            waivers: &'a [Waiver],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            controls: &'a [Control],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            decisions: &'a [Decision],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            traces: &'a [Trace],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            moves: &'a [Moved],
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            findings: &'a [Finding],
        }
        #[derive(Serialize)]
        struct K<'a> {
            name: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            parent: Option<&'a str>,
            at: &'a Span,
        }
        #[derive(Serialize)]
        struct V<'a> {
            name: &'a str,
            label: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            view: Option<View>,
            #[serde(skip_serializing_if = "Option::is_none")]
            environment: Option<&'a str>,
            at: &'a Span,
        }
        /// Something whose body runs later, so only its name can be shown.
        #[derive(Serialize)]
        struct D<'a> {
            name: &'a str,
            label: &'a str,
            at: &'a Span,
        }
        fn cites<'a>(list: impl Iterator<Item = &'a Run>) -> Vec<&'a str> {
            let mut seen = std::collections::BTreeSet::new();
            list.filter_map(|r| r.cite.as_deref()).filter(|k| seen.insert(*k)).collect()
        }
        let ask = &self.ask;
        let elements = self.walk(ROOT).into_iter().map(|i| {
            let e = &self[i];
            let place = Place { column: e.column.and_then(|c| ask.columns.get(c)).map(String::as_str), band: e.band.and_then(|b| ask.bands.get(b)).map(String::as_str) };
            E {
                id: &e.path,
                kind: &e.kind,
                label: &e.label,
                detail: &e.detail,
                meta: &e.meta,
                product: &e.product,
                tip: &e.tip,
                parent: e.parent.filter(|&p| p != ROOT).map(|p| self[p].path.as_str()),
                layer: &e.layer,
                domain: &e.domain,
                owner: &e.owner,
                tone: e.tone,
                status: e.status,
                tags: &e.tags,
                columns: &e.fields,
                grain: &e.grain,
                formula: &e.formula,
                term: &e.term,
                unit: &e.unit,
                icon: &e.icon,
                picture: e.picture.as_ref().map(|p| &*p.0),
                alt: e.alt.as_ref().map(|a| &*a.0),
                look: e.style.look,
                shape: e.style.shape,
                styles: &e.style.names,
                board: (place.column.is_some() || place.band.is_some()).then_some(place),
                refs: cites(e.label.runs.iter().chain(&e.detail.runs).chain(&e.tip.runs)),
                props: &e.props,
                classes: &e.classes,
                origin: &e.origin,
                at: &e.at,
            }
        });
        let connections = self.edges.iter().map(|e| R {
            from: &self[e.from].path,
            to: &self[e.to].path,
            relation: &e.relation,
            line: e.line,
            label: &e.label,
            tip: &e.tip,
            status: e.status,
            refs: cites(e.label.runs.iter().chain(&e.tip.runs)),
            head: e.head,
            tail: e.tail,
            both: e.both,
            weight: e.weight,
            volume: e.volume,
            unit: &e.unit,
            count: e.count,
            origin: &e.origin,
            at: &e.at,
        });
        M {
            format: MODEL_FORMAT,
            title: &self.ask.title,
            elements: elements.collect(),
            connections: connections.collect(),
            terms: &self.terms,
            entities: &self.entities,
            relationships: &self.relationships,
            refs: &self.refs,
            notes: &self.notes,
            board: (!ask.columns.is_empty() || !ask.bands.is_empty()).then_some(Board { columns: &ask.columns, bands: &ask.bands }),
            environment: self.env.as_deref(),
            environments: &self.environments,
            classes: &self.classes,
            waivers: &self.waivers,
            controls: &self.controls,
            decisions: &self.decisions,
            traces: &self.traces,
            moves: &self.moves,
            findings: &self.findings,
            kinds: self.kinds.declared().map(|k| K { name: &k.name, parent: k.parent.as_deref(), at: &k.at }).collect(),
            views: self.views.iter().map(|v| V { name: &v.name, label: &v.label, view: v.ask.view, environment: v.env.as_deref(), at: &v.at }).collect(),
            rules: self.checks.iter().map(|d| D { name: &d.name, label: &d.label, at: &d.at }).collect(),
            patterns: self.patterns.iter().map(|d| D { name: &d.name, label: &d.label, at: &d.at }).collect(),
        }
        .serialize(s)
    }
}
