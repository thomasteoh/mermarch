//! One page that works offline and can switch views, trace and search.
//!
//! The page holds each card once, and each view as a list of cards with
//! positions and a list of lines. It builds a view when someone opens it.

mod facts;
mod pieces;

use crate::draw::{missing, shown};
use crate::many::many;
use crate::{Faces, Icons, Setup, Sheet, stroke};
use mermarch_core::kinds::{Line, Status, View};
use mermarch_core::theme::Interact;
use mermarch_core::{Compiled, Diagnostic, Id, Model, ROOT, Severity, Theme, concepts, focus::focus, theme, view};
use mermarch_layout::{Ground, Part, Point, Rect, Route, Scene, arrange};
use pieces::{Store, groups, lines, numbers, quotes, shorten, tenths, without};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write;

const VIEWER: &str = include_str!("viewer.html");

/// Each element adds a Focus view of 1 to 2.5 KB and one layout. Past this
/// many a page would be over about 2 MB and take over a second, so it leaves
/// them out.
pub const MOST_FOCUS: usize = 1000;
/// Levels of detail offered in the Flow view.
const MOST_LEVELS: usize = 5;

pub struct Page<'a> {
    pub theme: &'a Theme,
    pub icons: &'a dyn Icons,
    /// Steps a Focus view shows, 3 when 0.
    pub hops: usize,
    /// The file's named views. Each is compiled for itself, as it can ask for
    /// an environment of its own.
    pub named: &'a [Named],
    /// The one to open with.
    pub opens: Option<&'a str>,
}

/// `view name "Label" { ... }`, with the model it asks for.
pub struct Named {
    pub name: String,
    pub label: String,
    pub model: Model,
}

/// Elements in the order a page numbers them.
struct Order {
    list: Vec<Id>,
    at: BTreeMap<Id, usize>,
    /// Entities come after the elements, then terms, then the domains that
    /// entities are in.
    by_path: BTreeMap<String, usize>,
}

impl Order {
    fn new(m: &Model) -> Self {
        let list = m.walk(ROOT);
        let at = list.iter().enumerate().map(|(i, &e)| (e, i)).collect();
        let entities = m.entities.iter().map(|n| concepts::entity_id(&n.name));
        let by_path = list
            .iter()
            .map(|&e| m[e].path.clone())
            .chain(entities)
            .chain(m.terms.iter().map(|t| facts::term(&t.name)))
            .chain(concepts::domains(m).into_iter().map(concepts::domain_id))
            .zip(0..)
            .collect();
        Self { list, at, by_path }
    }
}

struct Job {
    kind: &'static str,
    depth: usize,
    root: Option<Id>,
    /// By position in the page's named views.
    named: Option<usize>,
}

/// A part of the drawing at a position, for an element or line by number.
type Placed = (usize, String, f64, f64);

/// One view, still holding its own copy of each part.
struct Cut {
    kind: &'static str,
    depth: usize,
    root: Option<usize>,
    named: Option<usize>,
    /// The view a named one asks for.
    like: Option<&'static str>,
    /// What the lines are in a drawing of tables, which aren't connections.
    relations: Option<Vec<facts::Relation>>,
    size: (f64, f64),
    ground: Vec<String>,
    /// The key to numbered labels.
    key: Vec<(String, f64, f64)>,
    under: Vec<Placed>,
    coast: Vec<String>,
    lines: Vec<(usize, usize, String, String)>,
    marks: Vec<Placed>,
    over: Vec<Placed>,
    tags: Vec<Placed>,
    warnings: Vec<Diagnostic>,
}

fn zero(n: &usize) -> bool {
    *n == 0
}

/// A view as the page gets it. The lists of numbers are packed, with positions
/// in tenths.
#[derive(Serialize)]
struct Packed {
    k: &'static str,
    #[serde(skip_serializing_if = "zero")]
    d: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    r: Option<usize>,
    /// Which named view, by position.
    #[serde(skip_serializing_if = "Option::is_none")]
    n: Option<usize>,
    /// What a named view is a kind of.
    #[serde(skip_serializing_if = "Option::is_none")]
    v: Option<&'static str>,
    /// Which of the worlds it shows.
    #[serde(skip_serializing_if = "zero")]
    e: usize,
    w: i64,
    h: i64,
    /// Behind everything.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    g: Vec<usize>,
    /// The key to numbered labels: part, x, y.
    #[serde(skip_serializing_if = "String::is_empty")]
    y: String,
    /// Containers: element, part, x, y.
    #[serde(skip_serializing_if = "String::is_empty")]
    u: String,
    /// Between containers and lines.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    c: Vec<usize>,
    /// Lines: from, to, style.
    #[serde(skip_serializing_if = "String::is_empty")]
    l: String,
    /// The path of each line, with a space between.
    #[serde(skip_serializing_if = "String::is_empty")]
    p: String,
    /// Direction marks: line, part, x, y.
    #[serde(skip_serializing_if = "String::is_empty")]
    m: String,
    /// Cards: element, part, x, y.
    o: String,
    /// Labels: line, part, x, y.
    #[serde(skip_serializing_if = "String::is_empty")]
    t: String,
}

/// What an environment says about the elements. Views number elements by
/// their position here.
#[derive(Serialize)]
struct World<'a> {
    /// It starts with the elements of this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    base: Option<usize>,
    elements: Vec<facts::Element<'a>>,
    links: Vec<facts::Link<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    terms: Vec<facts::Meaning<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    flow: Option<facts::Flow>,
}

impl<'a> World<'a> {
    fn new(m: &'a Model, by: &Order, refs: &[&mermarch_core::Reference]) -> Self {
        let flow = facts::flow(m, &by.list, &by.at);
        let terms = if flow.is_some() { facts::meanings(m) } else { vec![] };
        Self { base: None, elements: facts::elements(m, &by.list, &by.at, refs), links: facts::links(m, &by.at), terms, flow }
    }
}

/// A named view, and the trace it follows.
#[derive(Serialize)]
struct Choice<'a> {
    name: &'a str,
    label: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    walk: Option<&'a str>,
}

#[derive(Serialize)]
struct Data<'a> {
    start: &'a str,
    /// The named view, or the trace, to open with.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    walk: Option<&'a str>,
    depth: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    focus: Option<usize>,
    show: Vec<&'static str>,
    interact: &'a Interact,
    /// Names of the line styles, by number.
    kinds: [&'static str; 4],
    /// The first is the file's own, and most files have no other.
    worlds: Vec<World<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    named: Vec<Choice<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    walks: Vec<facts::Walk<'a>>,
    refs: Vec<facts::Source>,
    strings: &'a [String],
    /// What each part is made of, as packed positions in `strings`.
    parts: String,
    views: Vec<Packed>,
}

/// Draws every view of a model into one page.
pub fn html(c: &Compiled, o: &Page) -> Result<(String, Vec<Diagnostic>), Diagnostic> {
    // A page shows everything. What the drawing asked for decides how it opens.
    let mut full = c.model.clone();
    let ask = std::mem::take(&mut full.ask);
    full.ask = mermarch_core::Ask {
        title: ask.title.clone(),
        direction: ask.direction,
        labels: ask.labels,
        show: ask.show.clone(),
        columns: ask.columns.clone(),
        bands: ask.bands.clone(),
        logo: ask.logo.clone(),
        alt: ask.alt.clone(),
        ..Default::default()
    };
    let own = Order::new(&full);
    let order = &own.list;
    let mut dressed = full.clone();
    let mut problems = theme::dress(&mut dressed, o.theme);

    let jobs = jobs(&full, order, ask.view, o.named);
    if order.len() > MOST_FOCUS {
        problems.push(Diagnostic::warning("W407", &Default::default(), format!("over {MOST_FOCUS} elements, so the page leaves out Focus views")));
    }
    let others: Vec<Order> = o.named.iter().map(|n| Order::new(&n.model)).collect();
    let mut faces = Faces::new(o.theme).with_pictures(&dressed, o.icons);
    let mut extra = vec![];
    for n in o.named {
        let mut m = n.model.clone();
        problems.extend(theme::dress(&mut m, o.theme));
        faces = faces.with_pictures(&m, o.icons);
        extra.push(m);
    }
    let setup = Setup { page: true, ..Setup::new(o.theme, &faces, o.icons) };
    let drawn = many(jobs.len(), |i| {
        let mut sheet = Sheet::new(&setup);
        let paths = jobs[i].named.map_or(&own.by_path, |n| &others[n].by_path);
        let cut = draw(&full, &jobs[i], &faces, &mut sheet, o, paths, ask.view);
        (cut, sheet)
    });

    let mut sheet = Sheet::new(&setup);
    let mut store = Store::default();
    let mut relations = vec![];
    let mut views = Vec::with_capacity(drawn.len());
    for (cut, used) in drawn {
        let Some(mut cut) = cut? else { continue };
        sheet.absorb(used);
        problems.append(&mut cut.warnings);
        relations.extend(cut.relations.take().map(|r| (views.len(), r)));
        views.push(pack(cut, &mut store));
    }
    problems.extend(faces.problems.iter().map(|p| Diagnostic::warning("W403", &Default::default(), p.clone())));
    problems.extend(
        sheet
            .missing()
            .iter()
            .filter_map(|x| std::iter::once(&dressed).chain(&extra).find_map(|m| missing(m, x, o.icons).filter(|d| d.at.line > 0)).or_else(|| missing(&dressed, x, o.icons))),
    );
    // Each view says the same things.
    let mut said = std::collections::BTreeSet::new();
    problems.retain(|p| said.insert((p.at.clone(), p.message.clone())));

    let mut refs = full.cited();
    for n in o.named {
        let more = n.model.cited().into_iter().filter(|r| refs.iter().all(|x| x.key != r.key)).collect::<Vec<_>>();
        refs.extend(more);
    }
    let bad = |e: serde_json::Error| Diagnostic::error("E403", &Default::default(), e.to_string());
    let mut worlds = vec![World::new(&full, &own, &refs)];
    let (mut named, mut world) = (vec![], vec![]);
    // Most views share the file's own environment, so its facts are there once.
    let mut told = if o.named.is_empty() { vec![] } else { vec![serde_json::to_string(&worlds[0]).map_err(bad)?] };
    for (n, by) in o.named.iter().zip(&others) {
        let w = World::new(&n.model, by, &refs);
        let text = serde_json::to_string(&w).map_err(bad)?;
        let same = told.iter().position(|x| *x == text);
        named.push(Choice { name: &n.name, label: &n.label, walk: n.model.ask.follow.as_deref() });
        world.push(same.unwrap_or(worlds.len()));
        if same.is_none() {
            worlds.push(w);
            told.push(text);
        }
    }
    for v in &mut views {
        v.e = v.n.map_or(0, |n| world[n]);
    }
    // Tables have relationships in place of connections, and entities too.
    for (v, list) in relations {
        let (m, by) = views[v].n.map_or((&full, &own), |n| (&o.named[n].model, &others[n]));
        worlds.push(World { base: Some(views[v].e), elements: facts::extras(m, by.list.len()), links: facts::relations(list), terms: vec![], flow: None });
        views[v].e = worlds.len() - 1;
    }
    let name = o.opens.filter(|x| o.named.iter().any(|n| n.name == *x));
    let data = Data {
        name,
        walk: ask.follow.as_deref(),
        start: if name.is_some() {
            "named"
        } else if ask.focus.is_some() && ask.view.is_none() {
            "focus"
        } else {
            ask.view.map_or("flow", View::word)
        },
        depth: ask.depth,
        focus: ask.focus.and_then(|f| own.at.get(&f).copied()),
        show: ask.lines.iter().map(|l| l.name()).collect(),
        interact: &o.theme.interact,
        kinds: Line::ALL.map(Line::name),
        worlds,
        named,
        walks: facts::walks(&full, &own.at),
        refs: facts::sources(&refs),
        strings: &store.strings,
        parts: store.parts.iter().map(|p| numbers(p.iter().map(|&s| s as i64), 0)).collect::<Vec<_>>().join(" "),
        views,
    };
    let legend = legend(&dressed, &extra, &data.refs, &mut sheet, o.theme);
    let logo = logo(&ask, &mut sheet);
    // Only strings hold `<`. Closing the element and opening a comment are the
    // two ways out of it, and the third is for anyone searching the file.
    let json = serde_json::to_string(&data).map_err(bad)?.replace("</", "<\\/").replace("<!", "\\u003c!").replace("<script", "\\u003cscript");
    // The page's own words use the same fonts, and so can any label.
    sheet.also(&(' '..='~').collect::<String>());
    sheet.also(VIEWER_WORDS);
    order.iter().for_each(|&e| sheet.also(&full[e].label));
    for n in o.named {
        sheet.also(&n.label);
        n.model.elements.iter().for_each(|e| sheet.also(&e.label));
    }
    for t in &full.traces {
        sheet.also(&t.label);
        t.steps.iter().for_each(|s| sheet.also(&s.label));
    }
    let title = if ask.title.is_empty() { "System map" } else { &ask.title };
    Ok((page(title, &sheet, &logo, &legend, &json, o.theme), problems))
}

const VIEWER_WORDS: &str = "−×←→↔\u{2013}…";

/// What the page offers when there's something to show in it.
fn worth(m: &Model, v: View) -> bool {
    match v {
        View::Board => !m.ask.columns.is_empty(),
        View::Entities => !m.entities.is_empty() || m.elements.iter().any(|e| e.is_leaf() && !e.fields.is_empty()),
        View::Meaning => !m.terms.is_empty(),
        // Without a relationship or a domain it's a page of loose cards.
        View::Concepts => !m.relationships.is_empty() || m.entities.iter().any(|n| !n.parent.is_empty() || !n.domain.is_empty()),
        View::Matrix => !m.edges.is_empty(),
        View::Transit => m.edges.iter().any(|e| e.line == Line::Data),
        _ => true,
    }
}

fn jobs(m: &Model, order: &[Id], asked: Option<View>, named: &[Named]) -> Vec<Job> {
    let level = |mut i: Id| {
        let mut n = 0;
        while let Some(p) = m[i].parent {
            (i, n) = (p, n + 1);
        }
        n
    };
    let levels = order.iter().map(|&i| level(i)).max().unwrap_or(1);
    // A file of ideas alone has nothing to put in the views that draw a system.
    let system = !order.is_empty() || matches!(asked, None | Some(View::Flow));
    let mut out: Vec<Job> =
        (1..=levels.min(MOST_LEVELS)).filter(|_| system).map(|l| Job { kind: "flow", depth: if l == levels { 0 } else { l }, root: None, named: None }).collect();
    // Cutting the list short must not lose the view that shows everything.
    if levels > MOST_LEVELS {
        out.push(Job { kind: "flow", depth: 0, root: None, named: None });
    }
    // The one that was asked for is there even when it's empty.
    let whole = [View::Layers, View::Map, View::Board, View::Entities, View::Matrix, View::Transit, View::Meaning, View::Concepts]
        .into_iter()
        .filter(|&v| if system || !matches!(v, View::Layers | View::Map) { worth(m, v) || asked == Some(v) } else { asked == Some(v) });
    out.extend(whole.map(|v| Job { kind: v.word(), depth: 0, root: None, named: None }));
    out.extend((0..named.len()).map(|n| Job { kind: "named", depth: 0, root: None, named: Some(n) }));
    if order.len() <= MOST_FOCUS {
        out.extend(order.iter().map(|&i| Job { kind: "focus", depth: 0, root: Some(i), named: None }));
    }
    out
}

fn draw(full: &Model, job: &Job, faces: &Faces, sheet: &mut Sheet, o: &Page, ids: &BTreeMap<String, usize>, asked: Option<View>) -> Result<Option<Cut>, Diagnostic> {
    let mut m = match (job.root, job.named) {
        (_, Some(n)) => shown(&o.named[n].model),
        (Some(r), _) => focus(full, r, o.hops),
        _ if job.kind == View::Concepts.word() => {
            let mut full = full.clone();
            full.ask.view = Some(View::Concepts);
            view::view(&full, 0)
        }
        _ => view::view(full, job.depth),
    };
    if job.named.is_none() {
        m.ask.view = View::read(job.kind).or(m.ask.view);
    }
    theme::dress(&mut m, o.theme);
    // The page has its own legend and list of references.
    m.keys.clear();
    m.refs.clear();
    m.ask.logo = None;
    m.ask.legend = None;
    // The page steps through a trace itself.
    m.ask.follow = None;
    let mut scene = arrange(&m, faces, o.theme.compact).map_err(|e| Diagnostic::error("E400", &Default::default(), e.to_string()))?;
    let kind = m.ask.view.filter(|_| job.root.is_none());
    if job.named.is_none() && kind != asked && matches!(kind, Some(View::Map | View::Entities | View::Matrix | View::Transit | View::Meaning | View::Concepts)) {
        // Nobody asked for this one, so what it leaves out is no fault.
        scene.warnings.clear();
        if kind == Some(View::Transit) && scene.routes.iter().all(|r| r.track.is_none()) {
            return Ok(None); // too large, so it's a flow drawing
        }
    }
    let mut out = cut(scene, job, sheet, ids, matches!(kind, Some(View::Entities | View::Meaning | View::Concepts)));
    out.like = kind.filter(|_| job.named.is_some()).map(View::word);
    Ok(Some(out))
}

/// Cuts a scene into parts. Each is drawn alone at the top left corner, so the
/// same card in another view gives the same part.
fn cut(mut scene: Scene, job: &Job, sheet: &mut Sheet, ids: &BTreeMap<String, usize>, tables: bool) -> Cut {
    let number = |id: &str| ids.get(id).copied().unwrap_or(0);
    let boxes = std::mem::take(&mut scene.boxes);
    let routes = std::mem::take(&mut scene.routes);
    let ground = std::mem::take(&mut scene.ground);
    let warnings = scene.warnings.iter().map(|w| Diagnostic { severity: Severity::Warning, ..Diagnostic::warning("W401", &w.at, w.text.clone()) }).collect();
    let size = (scene.width, above_legend(&scene));
    // Some views explain marks of their own, which the page's footer doesn't.
    let own: Vec<String> = scene.samples.iter().filter(|k| own_mark(k)).map(|k| sheet.explain(k)).collect();
    scene.samples.clear();
    scene.swatches.clear();
    scene.sources.clear();
    scene.steps.clear();
    let mut out = Cut {
        kind: job.kind,
        depth: job.depth,
        root: job.root.and(boxes.iter().find(|b| b.root)).map(|b| number(&b.id)),
        named: job.named,
        like: None,
        relations: tables.then(Vec::new),
        size,
        warnings,
        ground: own,
        key: vec![],
        under: vec![],
        coast: vec![],
        lines: vec![],
        marks: vec![],
        over: vec![],
        tags: vec![],
    };
    let mut keep = |list: &mut Vec<String>, s: &Scene| {
        let b = sheet.body(s);
        if !b.is_empty() {
            list.push(b);
        }
    };
    let key = std::mem::take(&mut scene.key);
    keep(&mut out.ground, &scene); // the rule over the key
    scene.key_rule = None;
    // A coast lies over the map's cells, which belong to elements.
    for g in ground {
        // A name is in many views, so it goes in like the key.
        if let Ground::Title { mut text, region } = g {
            let (x, y) = (std::mem::take(&mut text.x), std::mem::take(&mut text.y));
            scene.ground = vec![Ground::Title { text, region }];
            let mut name = vec![];
            keep(&mut name, &scene);
            out.key.extend(name.pop().map(|n| (n, x, y)));
            continue;
        }
        let (list, parts) = match g {
            Ground::Region { index, name, radius, cells, coast } => {
                scene.ground = vec![Ground::Region { index, name: name.clone(), radius, cells: vec![], coast }];
                keep(&mut out.coast, &scene);
                (&mut out.ground, Ground::Region { index, name, radius, cells, coast: vec![] })
            }
            g => (&mut out.ground, g),
        };
        scene.ground = vec![parts];
        keep(list, &scene);
    }
    scene.ground.clear();
    for mut k in key {
        let Point { x, y } = std::mem::take(&mut k.centre);
        k.texts.iter_mut().for_each(|t| (t.x, t.y) = (t.x - x, t.y - y));
        // The words are apart from the number, as many views share only one.
        let words = k.texts.split_off(k.texts.len().min(1));
        scene.key = vec![k];
        let number = sheet.body(&scene);
        scene.key[0].texts.extend(words);
        let both = sheet.body(&scene);
        if let Some(words) = both.strip_prefix(number.as_str()) {
            out.key.push((words.to_string(), x, y));
        }
        out.key.push((number, x, y));
    }
    scene.key.clear();

    let mut backs = backs(sheet, &mut scene, &boxes, &routes);
    for mut b in boxes {
        let (el, x, y) = (number(&b.id), b.rect.x, b.rect.y);
        let back = if b.container { backs.0.next() } else { None };
        shift(&mut b, -x, -y);
        scene.boxes = vec![b];
        let svg = sheet.body(&scene);
        let mut parts: Vec<_> = groups(&svg).into_iter().filter(|g| g.0.starts_with("el")).map(|g| without(g.1, &["data-id"])).collect();
        // The last one has the words. A container's first goes under the lines.
        let top = parts.pop().map(|p| repaint(p, back));
        out.under.extend(parts.into_iter().map(|p| (el, p, x, y)));
        out.over.extend(top.map(|p| (el, p, x, y)));
    }
    scene.boxes.clear();

    let upright = upright(&routes);
    let crossed = |a: f64, b: f64, y: f64| {
        let from = upright.partition_point(|u| u.0 < a - 0.02);
        upright[from..].iter().take_while(|u| u.0 <= b + 0.02).filter(|u| u.1 < y && u.2 > y).fold(0, |s, u| s | u.3)
    };
    for r in routes {
        let i = out.lines.len();
        let (from, to) = (number(&r.from), number(&r.to));
        // The mark in a matrix is the same shape in every cell.
        if let (Some(_), [at, ..]) = (r.mark, &r.points[..]) {
            let mark = Route { points: vec![Point::default()], ..stub(&r) };
            out.marks.extend(part(sheet, &mut scene, mark, |_, i| i == 0).map(|p| (i, p, at.x, at.y)));
        }
        for (at, turn) in &r.marks {
            let mark = Route { marks: vec![(Point::default(), *turn)], ..stub(&r) };
            if let Some(p) = part(sheet, &mut scene, mark, |c, i| c == "ln" && i > 0) {
                out.marks.push((i, p, at.x, at.y));
            }
        }
        if let Some(mut tag) = r.tag.clone() {
            let (x, y, numbered) = (tag.rect.x, tag.rect.y, tag.number.is_some());
            tag.rect = Rect { x: 0.0, y: 0.0, ..tag.rect };
            tag.text.x -= x;
            tag.text.y -= y;
            if let Some(p) = part(sheet, &mut scene, Route { tag: Some(tag), ..stub(&r) }, |c, _| c == "ln tag") {
                out.tags.push((i, if numbered { p } else { repaint(p, backs.1.next()) }, x, y));
            }
        }
        if let Some(p) = r.doubt {
            let mark = Route { doubt: Some(Point::default()), ..stub(&r) };
            if let Some(part) = part(sheet, &mut scene, mark, |c, _| c == "ln tag") {
                out.tags.push((i, part, p.x, p.y));
            }
        }
        if r.mark.is_some() {
            out.lines.push((from, to, format!("<g class=\"ln\" data-line=\"{}\"></g>", r.line.name()), String::new()));
            continue;
        }
        let bare = Route { marks: vec![], tag: None, doubt: None, ..r };
        if let Some(list) = &mut out.relations {
            list.push(facts::Relation { from, to, columns: bare.tip.clone(), ends: (bare.tail, bare.head) });
        }
        let track = bare.track;
        let mut svg = part(sheet, &mut scene, bare, |_, i| i == 0).unwrap_or_default();
        // Two traces can share a stretch, side by side.
        if let Some(n) = track.filter(|_| svg.starts_with("<g ")) {
            svg.insert_str(2, &format!(" data-track=\"{n}\""));
        }
        let (style, paths) = lines(&svg);
        let path: Vec<String> = paths.iter().map(|d| shorten(d, &crossed)).collect();
        out.lines.push((from, to, style, path.join("~")));
    }
    out
}

/// A route with nowhere to go, to draw what hangs on one.
fn stub(r: &Route) -> Route {
    let points = vec![Point::default(), Point { x: 1.0, y: 0.0 }];
    Route { points, curved: false, hops: vec![], marks: vec![], tag: None, doubt: None, tip: String::new(), from: String::new(), to: String::new(), ..r.clone() }
}

fn part(sheet: &mut Sheet, stage: &mut Scene, r: Route, pick: impl Fn(&str, usize) -> bool) -> Option<String> {
    stage.routes = vec![r];
    let svg = sheet.body(stage);
    stage.routes.clear();
    let g = groups(&svg).into_iter().enumerate().find(|(i, g)| pick(g.0, *i))?.1.1;
    let mut g = without(g, &["data-from", "data-to"]);
    // Hops written for a page that redraws them itself.
    if let Some(i) = g.find(" data-d=\"")
        && let Some(end) = g[i + 9..].find('"')
    {
        g.replace_range(i..i + end + 10, "");
    }
    Some(g)
}

type Fills = std::vec::IntoIter<String>;

/// The colour behind the words of each container, and behind each label that
/// isn't a number. A container with a fill of its own, or one that lets what's
/// around it show, changes these, so they're read from the whole view. Both
/// are empty when no container has a fill, as a part alone is right then.
fn backs(sheet: &mut Sheet, stage: &mut Scene, boxes: &[mermarch_layout::Box], routes: &[Route]) -> (Fills, Fills) {
    let mut out = (vec![], vec![]);
    if boxes.iter().any(|b| b.container && !b.paint.fill.is_empty()) {
        let bare = |b: &mermarch_layout::Box| mermarch_layout::Box {
            patches: vec![Rect::default()],
            texts: vec![],
            icon: None,
            picture: None,
            tone: None,
            rule: None,
            doubt: None,
            ..b.clone()
        };
        stage.boxes = boxes.iter().filter(|b| b.container).map(bare).collect();
        stage.routes = routes.iter().filter(|r| r.tag.as_ref().is_some_and(|t| t.number.is_none())).map(|r| Route { tag: r.tag.clone(), ..stub(r) }).collect();
        let svg = sheet.body(stage);
        let first = |g: &str| fill(g).map_or(String::new(), |(a, b)| g[a..b].to_string());
        let all = groups(&svg);
        let els = all.iter().filter(|g| g.0 == "el").skip(stage.boxes.len());
        out = (els.map(|g| first(g.1)).collect(), all.iter().filter(|g| g.0 == "ln tag").map(|g| first(g.1)).collect());
        stage.boxes.clear();
        stage.routes.clear();
    }
    (out.0.into_iter(), out.1.into_iter())
}

/// Where the fill of a drawing's first rectangle is, when it starts with one.
fn fill(g: &str) -> Option<(usize, usize)> {
    let from = g.find('>')? + 1;
    let from = from + g[from..].find('<').filter(|&i| g[from + i..].starts_with("<rect "))?;
    let a = from + g[from..].find(" fill=\"")? + 7;
    Some((a, a + g[a..].find('"')?))
}

/// Gives the plain rectangles at the start of a part another colour.
fn repaint(part: String, back: Option<String>) -> String {
    let (Some(back), Some((a, b))) = (back, fill(&part)) else { return part };
    let old = format!(" fill=\"{}\"/>", &part[a..b]);
    let end = part.find("<text").or_else(|| part.find("<g transform")).unwrap_or(part.len());
    format!("{}{}", part[..end].replace(&old, &format!(" fill=\"{back}\"/>")), &part[end..])
}

fn shift(b: &mut mermarch_layout::Box, x: f64, y: f64) {
    let mv = |p: &mut Point| (p.x, p.y) = (p.x + x, p.y + y);
    (b.rect.x, b.rect.y) = (0.0, 0.0);
    if let Some(t) = &mut b.tone {
        mv(&mut t.1);
    }
    if let Some(i) = &mut b.icon {
        (i.x, i.y) = (i.x + x, i.y + y);
    }
    if let Some(r) = &mut b.rule {
        mv(&mut r.0);
    }
    if let Some(p) = &mut b.picture {
        (p.rect.x, p.rect.y) = (p.rect.x + x, p.rect.y + y);
    }
    b.doubt.iter_mut().for_each(mv);
    if let Some(r) = &mut b.stop {
        (r.x, r.y) = (r.x + x, r.y + y);
    }
    for p in &mut b.patches {
        (p.x, p.y) = (p.x + x, p.y + y);
    }
    for t in &mut b.texts {
        (t.x, t.y) = (t.x + x, t.y + y);
    }
}

/// Every upright stretch, in order across the page: x, top, bottom, line style.
fn upright(routes: &[Route]) -> Vec<(f64, f64, f64, u8)> {
    let mut out: Vec<_> = routes
        .iter()
        .flat_map(|r| r.points.windows(2).filter(|p| (p[0].x - p[1].x).abs() <= 0.5).map(|p| (p[0].x, p[0].y.min(p[1].y), p[0].y.max(p[1].y), 1 << r.line as u8)))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// What only one view uses, such as the colour of a trace. The footer has
/// the rest, for every view.
fn own_mark(k: &mermarch_layout::Sample) -> bool {
    k.part != Part::Whole && k.status.is_none()
}

/// The height without what the page shows in its own footer.
fn above_legend(s: &Scene) -> f64 {
    let samples = s.samples.iter().filter(|k| !own_mark(k)).map(|k| k.at.y - 14.0);
    let swatches = s.swatches.iter().map(|k| k.at.y - 8.0);
    let sources = s.sources.iter().flat_map(|k| k.texts.iter().map(|t| t.y - 16.0));
    let top = samples.chain(swatches).chain(sources).fold(s.height, f64::min);
    // What a view explains for itself stays, and can share a row with the rest.
    s.samples.iter().filter(|k| own_mark(k)).map(|k| k.at.y + 12.0).fold(top, f64::max)
}

fn pack(c: Cut, store: &mut Store) -> Packed {
    let mut place = |list: Vec<Placed>| numbers(list.into_iter().flat_map(|(n, p, x, y)| [n as i64, store.part(&p) as i64, tenths(x), tenths(y)]), 4);
    let (u, m, o, t) = (place(c.under), place(c.marks), place(c.over), place(c.tags));
    let y = numbers(c.key.into_iter().flat_map(|(p, x, y)| [store.part(&p) as i64, tenths(x), tenths(y)]), 3);
    let mut whole = |list: Vec<String>| -> Vec<usize> { list.iter().map(|p| store.part(p)).collect() };
    let (g, coast) = (whole(c.ground), whole(c.coast));
    let l = numbers(c.lines.iter().flat_map(|(from, to, style, _)| [*from as i64, *to as i64, store.string(&quotes(style)) as i64]), 3);
    // A space inside an unfamiliar path would look like the next one.
    let p = c.lines.iter().map(|l| l.3.replace(' ', "_")).collect::<Vec<_>>().join(" ");
    Packed { k: c.kind, d: c.depth, r: c.root, n: c.named, v: c.like, e: 0, w: tenths(c.size.0), h: tenths(c.size.1), g, y, u, c: coast, l, p, m, o, t }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The logo at the start of the heading, or nothing.
fn logo(ask: &mermarch_core::Ask, sheet: &mut Sheet) -> String {
    const HIGH: f64 = 28.0;
    let Some((wide, svg)) = ask.logo.as_ref().and_then(|l| sheet.logo(&l.0, HIGH)) else { return String::new() };
    let says = ask.alt.as_ref().map_or(r#"aria-hidden="true""#.into(), |a| format!(r#"role="img" aria-label="{}""#, esc(&a.0)));
    format!(r#"<svg class="logo" width="{wide:.1}" height="{HIGH}" {says}>{svg}</svg>"#)
}

fn legend(m: &Model, others: &[Model], refs: &[facts::Source], sheet: &mut Sheet, t: &Theme) -> String {
    let mut out = String::new();
    for l in Line::ALL.into_iter().filter(|&l| m.edges.iter().any(|e| e.line == l)) {
        let name = l.name();
        let _ = write!(
            out,
            r#"<button class="line" data-show="{name}" aria-pressed="true" title="Show or hide these lines"><svg width="30" height="8" aria-hidden="true"><path d="M1 4h28" {}/></svg>{name}</button>"#,
            stroke(t, l)
        );
    }
    let all = || std::iter::once(m).chain(others);
    let planned = all().any(|m| m.edges.iter().any(|e| e.status == Some(Status::Planned)));
    let unsure = all().any(|m| m.edges.iter().map(|e| e.status).chain(m.elements.iter().map(|e| e.status)).any(|s| s == Some(Status::Unconfirmed)));
    let cards = all().any(|m| m.elements.iter().any(|e| e.status == Some(Status::Planned)));
    if cards && !all().flat_map(|m| &m.keys).any(|k| k.label.eq_ignore_ascii_case("planned")) {
        let _ = write!(out, r#"<span><svg width="26" height="16" aria-hidden="true">{}</svg>Planned</span>"#, sheet.planned(Part::Card, Point { x: 13.0, y: 8.0 }));
    }
    let line = if cards { "Planned line" } else { "Planned" };
    for (_, status, label) in [(planned, Status::Planned, line), (unsure, Status::Unconfirmed, "Not confirmed")].into_iter().filter(|x| x.0) {
        let _ = write!(out, r#"<span><svg width="30" height="16" aria-hidden="true">{}</svg>{label}</span>"#, sheet.status(status, Point { x: 1.0, y: 8.0 }));
    }
    for k in &m.keys {
        let _ = write!(out, r#"<span><svg width="22" height="15" aria-hidden="true">{}</svg>{}</span>"#, sheet.swatch(&k.paint, Point { x: 1.0, y: 1.0 }), esc(&k.label));
    }
    if !refs.is_empty() {
        out += r#"<details id="sources"><summary>References</summary><ol>"#;
        for s in refs {
            let text = if s.url.is_empty() { esc(&s.text) } else { format!(r#"<a href="{}" target="_blank" rel="noopener">{}</a>"#, esc(&s.url), esc(&s.text)) };
            let _ = write!(out, "<li><sup>{}</sup> {text}</li>", esc(&s.mark));
        }
        out += "</ol></details>";
    }
    out
}

/// Names with a space need quotes. `</style>` can't get in, as `<` is dropped.
fn families(s: &str) -> String {
    let name = |f: &str| {
        let f: String = f.trim().chars().filter(|c| !"'\"<>;{}\\".contains(*c)).collect();
        if f.contains(' ') { format!("'{f}'") } else { f }
    };
    s.split(',').map(name).filter(|f| !f.is_empty()).collect::<Vec<_>>().join(",")
}

/// Fills in the page. It goes over the page once, so a label that looks like
/// a gap is left alone.
fn page(title: &str, sheet: &Sheet, logo: &str, legend: &str, json: &str, t: &Theme) -> String {
    let night = theme::dark(&t.paper);
    const PALE: [&str; 8] = ["#CFE3F3", "#F5DFB3", "#CBE5D2", "#EBCFDD", "#D9D3EE", "#C9E4E6", "#EED5C2", "#DFE5B8"];
    const DEEP: [&str; 8] = ["#3E9BE0", "#D69A1E", "#3FA866", "#D1568A", "#8A74DB", "#2FA5AD", "#D07A3C", "#97A82C"];
    let tints: Vec<String> = if night { DEEP.iter().map(|c| theme::mix(&t.card, c, 0.34)).collect() } else { PALE.map(String::from).into() };
    let blank = if night { theme::mix(&t.card, &t.ink, 0.12) } else { "#ECEFF2".into() };
    let (css, defs) = (sheet.style(), sheet.defs());
    let mut out = String::with_capacity(VIEWER.len() + css.len() + json.len() + legend.len() + 4096);
    let mut rest = VIEWER;
    while let Some(i) = rest.find('%') {
        let Some(end) = rest[i + 1..].find('%').map(|e| i + 1 + e) else { break };
        let data = &t.line(Line::Data).colour;
        let value = match &rest[i + 1..end] {
            "TITLE" => &esc(title),
            "CSS" => &css,
            "DEFS" => &defs,
            "LOGO" => logo,
            "KEY" => legend,
            "DATA" => json,
            "TINTS" => &format!("{tints:?}"),
            "BLANK" => &blank,
            "SCHEME" => {
                if night {
                    "dark"
                } else {
                    "light"
                }
            }
            // Names in a matrix are under the shapes that get coloured.
            "BLEND" => {
                if night {
                    "screen"
                } else {
                    "multiply"
                }
            }
            "SANS" => &families(&t.sans),
            "MONO" => &families(&t.mono),
            "PAPER" => &t.paper,
            "INK" => &t.ink,
            "MUTED" => &t.muted,
            "BORDER" => &t.border,
            "CARD" => &t.card,
            "SURFACE" => &t.surfaces[0],
            "ACCENT" | "LINK" => data,
            _ => {
                out.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
                continue;
            }
        };
        out.push_str(&rest[..i]);
        out.push_str(value);
        rest = &rest[end + 1..];
    }
    out + rest
}
