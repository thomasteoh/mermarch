//! Layers, map and board: clean drawings, one line per fact, and hard input.

mod common;

use common::*;
use mermarch_core::kinds::*;
use mermarch_core::theme::Key;
use mermarch_core::{Id, Model, Paint, Reference, Rich, Run, Span};
use mermarch_layout::{Ground, Point, Scene, Style, arrange};
use mermarch_render::Faces;
use std::fmt::Write;
use std::time::Instant;

const RELS: [&str; 6] = ["->", "-[data]->", "-[access]->", "-[logs_to]->", "<->", "--"];

/// Elements in containers, with lines between cards, and between containers
/// when `coarse` is set.
fn layered(seed: u64, coarse: bool) -> String {
    let mut r = Rng::new(seed);
    let kinds = ["capability", "app", "service", "dataset", "storage", "compute"];
    let count = 8 + r.below(14);
    let mut s = String::new();
    let mut names = vec![];
    if coarse {
        let groups = 2 + r.below(4);
        for g in 0..groups {
            let _ = writeln!(s, "g{g} = group \"Group {g}\" {{");
            names.push(format!("g{g}"));
            for i in (g..count).step_by(groups) {
                let _ = writeln!(s, "n{i} = {} \"Item {i}\"{}", kinds[r.below(6)], if r.below(4) == 0 { " { domain \"Elsewhere\" }" } else { "" });
                names.push(format!("g{g}.n{i}"));
            }
            s += "}\n";
        }
    } else {
        for i in 0..count {
            let _ = writeln!(s, "n{i} = {} \"Item {i}\" {{ domain \"D{}\" }}", kinds[r.below(6)], r.below(4));
            names.push(format!("n{i}"));
        }
    }
    lines(&mut r, &names, count * 5 / 4, false) + &s
}

fn lines(r: &mut Rng, names: &[String], count: usize, labels: bool) -> String {
    let mut s = String::new();
    for i in 0..count {
        let (a, b) = (&names[r.below(names.len())], &names[r.below(names.len())]);
        if a != b && !a.starts_with(&format!("{b}.")) && !b.starts_with(&format!("{a}.")) {
            let _ = write!(s, "{a} {} {b}", RELS[r.below(6)]);
            let _ = writeln!(s, "{}", if labels { format!(" \"L{i}\"") } else { String::new() });
        }
    }
    s
}

fn board(seed: u64, coarse: bool) -> String {
    let mut r = Rng::new(seed);
    let (cols, bands, count) = (1 + r.below(6), 1 + r.below(3), 4 + r.below(30));
    let list = |c: &str, n: usize| (0..n).map(|i| format!("\"{c}{i}\"")).collect::<Vec<_>>().join(", ");
    let mut s = format!("view board\ncolumns {}\nbands {}\n", list("C", cols), list("B", bands));
    let mut names = vec![];
    let groups = if coarse { 2 + r.below(4) } else { 1 };
    for g in 0..groups {
        if coarse {
            let _ = writeln!(s, "g{g} = group \"Group {g}\" {{\n  at \"B{}\", \"C{}\"", r.below(bands), r.below(cols));
            names.push(format!("g{g}"));
        }
        for i in (g..count).step_by(groups) {
            let mut at = format!("\"B{}\"", r.below(bands));
            if r.below(4) > 0 {
                let _ = write!(at, ", \"C{}\"", r.below(cols));
            }
            let own = !coarse || r.below(4) == 0;
            let _ = writeln!(s, "n{i} = app \"Item {i}\"{}", if own { format!(" {{ at {at} }}") } else { String::new() });
            names.push(if coarse { format!("g{g}.n{i}") } else { format!("n{i}") });
        }
        if coarse {
            s += "}\n";
        }
    }
    s + &lines(&mut r, &names, count * 3 / 2, true)
}

/// Draws many random sources, and checks that the count of lines is right too.
fn clean(sources: impl Iterator<Item = String>) {
    let (mut bad, mut lines, mut outlines) = (vec![], 0, 0);
    for (n, src) in sources.enumerate() {
        for compact in [false, true] {
            let m = model(&src);
            let s = draw(&m, compact);
            bad.extend(faults(&m, &s).into_iter().map(|f| format!("{n}: {f}")));
            // One line for each pair of elements and style in the source.
            let mut facts: Vec<_> = m.edges.iter().map(|e| (e.from, e.to, e.line)).collect();
            facts.sort();
            facts.dedup();
            assert_eq!(s.routes.len(), facts.len(), "{n}");
            lines += s.routes.len();
            outlines += s.boxes.iter().filter(|b| b.container).count();
        }
    }
    println!("{lines} lines, {outlines} outlines, {} faults", bad.len());
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn layered_systems_are_clean() {
    clean((1..=150).map(|s| "view layers\n".to_string() + &layered(s, false)));
}
#[test]
fn layered_containers_are_clean() {
    clean((1..=150).map(|s| "view layers\n".to_string() + &layered(s, true)));
}
#[test]
fn boards_are_clean() {
    clean((1..=150).map(|s| board(s, false)));
}
#[test]
fn boards_of_containers_are_clean() {
    clean((1..=150).map(|s| board(s, true)));
}

#[test]
fn examples_are_clean() {
    for f in ["company", "network", "platform", "request", "meaning"] {
        let m = model(&format!("view layers\n{}", load(&format!("{f}.mermarch")).unwrap()));
        assert_eq!(faults(&m, &draw(&m, false)), Vec::<String>::new(), "{f}");
    }
    let m = model(&load("board.mermarch").unwrap());
    let s = draw(&m, false);
    assert_eq!(faults(&m, &s), Vec::<String>::new());
    assert_eq!((s.width, s.height), (730.0, 436.0), "the size it has always been");
}

#[test]
fn the_checks_notice_faults() {
    let src = "view layers\na = app \"A\" { domain \"X\" }\nb = app \"B\" { domain \"Y\" }\na -> b\n";
    let m = model(src);
    let good = draw(&m, false);
    assert!(faults(&m, &good).is_empty());
    let mut s = draw(&m, false);
    let mut copy = s.routes[0].clone();
    copy.line = Line::Data;
    s.routes.push(copy);
    assert_eq!(overlaps(&s).len(), 1);
    let mut s = draw(&m, false);
    s.routes[0].points[0].x -= 60.0;
    assert_eq!((through(&s).len(), adrift(&m, &s).len()), (1, 1));
    s.routes[0].points[1].y += 5.0;
    assert!(through(&s).iter().any(|f| f.ends_with("slants")));
    let mut s = draw(&m, false);
    s.boxes[1].rect = s.boxes[0].rect;
    assert_eq!(touching(&s).len(), 1);
}

/// Two groups of 20 and one line between them.
fn groups(view: &str) -> String {
    let mut s = format!("view {view}\ncolumns \"One\", \"Two\"\n");
    for (g, c) in [("a", "One"), ("b", "Two")] {
        let _ = writeln!(s, "{g} = group \"Group {g}\" {{\n  at \"{c}\"");
        (0..20).for_each(|i| s += &format!("n{i} = app \"Item {i}\"\n"));
        s += "}\n";
    }
    s + "a -> b\na.n3 -[data]-> b.n4\n"
}

#[test]
fn a_line_between_containers_is_one_line() {
    for view in ["flow", "layers", "map", "board"] {
        let m = model(&groups(view));
        let s = draw(&m, false);
        assert_eq!((s.routes.len(), between(&s, "a", "b", Line::Request)), (2, 1), "{view}");
        if view == "map" {
            continue;
        }
        let r = s.routes.iter().find(|r| r.from == "a").unwrap();
        for (id, p) in [("a", r.points[0]), ("b", r.points[r.points.len() - 1])] {
            let b = s.boxes.iter().find(|b| b.id == id).unwrap_or_else(|| panic!("{view} has no outline for {id}"));
            assert!((p.x - b.rect.x).abs().min((p.x - b.rect.right()).abs()).min((p.y - b.rect.y).abs()).min((p.y - b.rect.bottom()).abs()) < 0.6, "{view}");
            assert!(s.boxes.iter().filter(|c| c.id.starts_with(&format!("{id}."))).all(|c| b.rect.holds(&c.rect)));
        }
    }
}

fn curve(p: &[Point], t: f64) -> Point {
    let f = |a: f64, h: f64, b: f64| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * h + t * t * b;
    Point { x: f(p[0].x, p[1].x, p[2].x), y: f(p[0].y, p[1].y, p[2].y) }
}

#[test]
fn a_map_line_between_containers_runs_coast_to_coast() {
    let s = lay(&groups("map"));
    let coast: Vec<_> = s
        .ground
        .iter()
        .filter_map(|g| match g {
            Ground::Region { coast, .. } => Some(coast),
            _ => None,
        })
        .flatten()
        .collect();
    let r = s.routes.iter().find(|r| r.from == "a").unwrap();
    for p in [r.points[0], r.points[2]] {
        let gap = coast
            .iter()
            .map(|[a, b]| {
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (a.x + t * dx - p.x).hypot(a.y + t * dy - p.y)
            })
            .fold(f64::MAX, f64::min);
        assert!(gap < 0.5, "{gap}");
    }
}

/// Places a map's curves pass over, and curves that leave the page.
fn over_places(s: &Scene) -> (usize, usize) {
    let (mut hits, mut off) = (0, 0);
    for r in &s.routes {
        let all: Vec<Point> = (0..=2000).map(|k| curve(&r.points, k as f64 / 2000.0)).collect();
        off += usize::from(all.iter().any(|p| p.x < 0.0 || p.y < 0.0 || p.x > s.width || p.y > s.height));
        for b in s.boxes.iter().filter(|b| b.id != r.from && b.id != r.to) {
            let (x, y) = (b.rect.x + b.rect.w / 2.0, b.rect.y + b.rect.h / 2.0 + 14.0);
            hits += usize::from(all.iter().any(|p| (p.x - x).hypot(p.y - y) < 12.0));
        }
    }
    (hits, off)
}

#[test]
fn map_lines_miss_the_places_they_pass() {
    let (mut hits, mut lines) = (0, 0);
    for seed in 1..=100 {
        let s = lay(&("view map\n".to_string() + &layered(seed, false)));
        let (h, off) = over_places(&s);
        assert_eq!(off, 0, "seed {seed}");
        hits += h;
        lines += s.routes.len();
        // No two curves are the same, whichever way they run.
        for (i, a) in s.routes.iter().enumerate() {
            for b in &s.routes[i + 1..] {
                let (p, q) = (curve(&a.points, 0.5), curve(&b.points, 0.5));
                let same = |u: Point, v: Point| (u.x - v.x).hypot(u.y - v.y) < 2.0;
                assert!(!(same(p, q) && (same(a.points[0], b.points[0]) || same(a.points[0], b.points[2]))), "seed {seed}: {}>{} lies on {}>{}", a.from, a.to, b.from, b.to);
            }
        }
    }
    println!("{hits} places under {lines} lines");
    assert!(hits * 100 < lines, "{hits} places under {lines} lines");
    // One long row, where a line has 60 places to get past.
    let mut src = String::from("view map\n");
    (0..60).for_each(|i| src += &format!("n{i} = app \"P{i}\" {{ domain \"D{i}\" }}\n"));
    let s = lay(&(src + "n0 -> n59\n"));
    assert_eq!(over_places(&s).1, 0);
}

/// 1,000 elements in 40 containers with 1,250 lines.
fn large(view: &str, count: usize) -> String {
    let mut r = Rng::new(5);
    let kinds = ["app", "service", "dataset", "storage", "capability"];
    let mut s = format!("view {view}\ncolumns \"A\", \"B\", \"C\", \"D\", \"E\", \"F\", \"G\", \"H\"\nbands \"X\", \"Y\"\n");
    for i in 0..count {
        let _ = writeln!(
            s,
            "n{i} = {} \"Item number {i}\" \"Some detail\" {{ tag \"{}\", \"{}\"; domain \"Domain {}\" }}",
            kinds[r.below(5)],
            ["X", "Y"][r.below(2)],
            (b'A' + r.below(8) as u8) as char,
            r.below(12)
        );
    }
    for i in 0..count * 5 / 4 {
        let a = r.below(count);
        let b = if r.below(4) == 0 { r.below(count) } else { (a + 1 + r.below(12)) % count };
        if a != b {
            let _ = writeln!(s, "n{a} {} n{b} \"Step {}\"", RELS[r.below(4)], i % 200);
        }
    }
    s
}

#[test]
fn large_systems_are_quick() {
    for view in ["layers", "map", "board"] {
        for count in [1000, 2000] {
            let m = model(&large(view, count));
            // The best of three, because other work shares the machine.
            let best = (0..3)
                .map(|_| {
                    let t = Instant::now();
                    draw(&m, false);
                    t.elapsed()
                })
                .min()
                .unwrap();
            println!("{view} {count}: {best:.1?}");
            assert!(best.as_millis() < 2000, "{view} took {best:?} for {count}");
        }
    }
}

#[test]
fn a_large_board_is_clean() {
    let m = model(&large("board", 300));
    assert_eq!(faults(&m, &draw(&m, false)), Vec::<String>::new());
    let m = model(&large("layers", 300));
    assert_eq!(faults(&m, &draw(&m, false)), Vec::<String>::new());
}

#[test]
fn hard_sizes_still_draw() {
    let word = "x".repeat(20_000);
    let path = "/subscriptions".repeat(2000);
    let many = |line: &dyn Fn(usize) -> String| (0..2000).map(line).collect::<String>();
    let sources = [
        "a = app \"A\"\n".into(),
        "g = group \"Empty\" {\n}\n".into(),
        "g = group \"Empty\" {\n}\nh = group \"Also\" {\n}\ng -> h\n".into(),
        format!("a = app \"{word}\" \"{word}\" {{ meta \"{path}\" }}\nb = app \"{}\"\na -> b \"{word}\"\n", "many words ".repeat(3000)),
        format!("g = group \"{word}\" \"{word}\" {{\nmeta \"{path}\"\na = app \"A\"\n}}\nb = app \"B\" {{ domain \"{word}\" }}\ng -> b\n"),
        many(&|i| format!("n{i} = app \"N\"\n")),
        // One card with 2,000 lines.
        many(&|i| format!("n{i} = app \"N\"\nn{i} -> hub \"L{i}\"\n")) + "hub = app \"Hub\"\n",
        // Every element in its own domain.
        many(&|i| format!("n{i} = app \"N\" {{ domain \"D{i}\" }}\n")),
    ];
    for (n, src) in sources.iter().enumerate() {
        for view in ["flow", "layers", "map", "board", "entities", "matrix", "transit"] {
            let t = Instant::now();
            for columns in [&["One", "Two"][..], &[]] {
                let mut m = model(&format!("view {view}\n{src}"));
                m.ask.columns = columns.iter().map(|c| c.to_string()).collect();
                let s = draw(&m, n % 2 == 0);
                assert!(s.width.is_finite() && s.height.is_finite() && s.width >= 0.0 && s.width < 1e6, "{n} {view}: {} by {}", s.width, s.height);
                let whole = s.boxes.iter().flat_map(|b| &b.texts).all(|t| t.x.is_finite() && t.y.is_finite());
                assert!(whole, "{n} {view}");
            }
            println!("{n} {view}: {:.1?}", t.elapsed());
        }
    }
    for view in [View::Flow, View::Layers, View::Map, View::Board, View::Entities, View::Matrix, View::Transit] {
        let mut m = Model::default();
        m.ask.view = Some(view);
        let s = draw(&m, false);
        assert!(s.boxes.is_empty() && s.width.is_finite() && s.height > 0.0, "{view:?}");
    }
    // A model straight from code can leave the board's settings out.
    let mut m = model("view board\na -> b\n");
    m[Id(1)].column = Some(99);
    m[Id(1)].band = Some(99);
    draw(&m, false);
}

#[test]
fn output_repeats() {
    for src in [board(9, true), format!("view layers\n{}", layered(9, true)), format!("view map\n{}", layered(9, true))] {
        let m = model(&src);
        let first = serde_json::to_string(&draw(&m, false)).unwrap();
        std::thread::scope(|t| {
            let all: Vec<_> = (0..4).map(|_| t.spawn(|| serde_json::to_string(&draw(&m, false)).unwrap() == first)).collect();
            assert!(all.into_iter().all(|h| h.join().unwrap()));
        });
    }
}

fn run(text: &str, f: impl Fn(&mut Run)) -> Run {
    let mut r = Run { text: text.into(), ..Run::default() };
    f(&mut r);
    r
}

fn rich(runs: Vec<Run>) -> Rich {
    Rich { plain: runs.iter().filter(|r| r.cite.is_none()).map(|r| r.text.as_str()).collect(), runs }
}

fn lines_of(s: &Scene, id: &str, style: Style) -> Vec<String> {
    s.boxes.iter().find(|b| b.id == id).unwrap().texts.iter().filter(|t| t.style == style).map(|t| t.text.clone()).collect()
}

#[test]
fn styled_words_keep_their_style_when_wrapped() {
    let mut m = model("a = app \"A\"\n");
    let i = m.find("a").unwrap();
    m[i].detail = rich(vec![
        run("plain ", |_| ()),
        run("bold words that go on over several lines", |r| r.bold = true),
        run(" and ", |_| ()),
        run("store_id", |r| r.code = true),
        run("a", |r| r.cite = Some("policy".into())),
        run("\nlast", |_| ()),
    ]);
    let s = draw(&m, false);
    let texts: Vec<_> = s.boxes[0].texts.iter().filter(|t| t.style == Style::Text).collect();
    assert_eq!(texts.last().unwrap().text, "last");
    assert!(texts.len() > 3);
    let mut bold = String::new();
    for t in &texts {
        for r in &t.runs {
            assert!(!r.text.contains('\n'));
            if r.bold {
                bold += &format!("{} ", r.text);
            }
        }
        let words: String = t.runs.iter().filter(|r| r.cite.is_none()).map(|r| r.text.as_str()).collect();
        assert!(t.runs.is_empty() || words == t.text);
    }
    assert_eq!(bold.trim(), "bold words that go on over several lines");
    assert!(texts.iter().flat_map(|t| &t.runs).any(|r| r.code && r.text == "store_id"));
    // Raised letters keep a sign in the plain words.
    m[i].detail = rich(vec![run("m", |_| ()), run("3", |r| r.raise = 1)]);
    assert_eq!(lines_of(&draw(&m, false), "a", Style::Text), ["m^3"]);
    // A long styled word breaks with its style on both halves.
    m[i].detail = rich(vec![run(&"abc".repeat(30), |r| r.code = true)]);
    assert!(draw(&m, false).boxes[0].texts[1..].iter().filter(|t| t.text != "…").all(|t| t.runs[0].code));
}

#[test]
fn a_break_starts_a_new_line() {
    let mut m = model("a = app \"A\" \"x\"\n");
    let i = m.find("a").unwrap();
    m[i].label = "One\nTwo".into();
    assert_eq!(lines_of(&draw(&m, false), "a", Style::Title), ["One", "Two"]);
}

#[test]
fn long_ids_keep_the_end_that_names_them() {
    let id = "/subscriptions/0f1e2d3c-0000-4444-8888-9a8b7c6d5e4f/resourceGroups/rg-prod/providers/Microsoft.KeyVault/vaults/kv-prod-001";
    let s = lay(&format!("a = app \"A\" {{ meta \"{id}\" }}\n"));
    let lines = lines_of(&s, "a", Style::Mono);
    assert_eq!(lines.len(), 2);
    let all = lines.concat();
    assert!(all.starts_with("/sub") && all.contains('…') && all.ends_with("/kv-prod-001"), "{all}");
    assert!(s.boxes[0].tip.contains(id));
    // Short ones aren't touched.
    assert_eq!(lines_of(&lay("a = app \"A\" { meta \"rg-prod\" }\n"), "a", Style::Mono), ["rg-prod"]);
}

#[test]
fn long_container_names_take_two_lines() {
    let name = "A container with a name that goes on for much longer than any drawing should have to be wide";
    for dir in ["right", "down"] {
        let s = lay(&format!("direction {dir}\ng = group \"{name} {name}\" {{\na = app \"A\"\nb = app \"B\"\na -> b\n}}\n"));
        let g = &s.boxes[0];
        assert_eq!(g.texts.len(), 2);
        assert!(g.texts[1].text.ends_with('…') && g.rect.w < 400.0);
        assert!(s.boxes[1..].iter().all(|b| b.rect.y >= g.texts[1].y + 4.0));
        assert_eq!(s.warnings.len(), 1);
    }
}

#[test]
fn map_names_wrap_to_their_territory() {
    let s = lay("view map\na = app \"A\" { domain \"Household and small business lending\" }\nb = app \"B\" { domain \"Risk\" }\n");
    let (mut names, mut x) = (vec![], 0.0);
    for g in &s.ground {
        if let Ground::Title { text, region: Some(0) } = g {
            assert!(mermarch_layout::Fonts::width(&Faces::default(), Style::Head, &text.text) <= s.boxes[0].rect.w);
            names.push(text.text.clone());
            x = text.x;
        }
    }
    assert!(names.len() > 1, "{names:?}");
    assert!((x - s.boxes[0].rect.x - s.boxes[0].rect.w / 2.0).abs() < 0.1);
}

#[test]
fn looks_and_shapes_change_the_frame() {
    let mut m = model("a = database \"A\" \"Detail\" { meta \"rg\" }\nb = database \"B\" \"Detail\" { meta \"rg\" }\n");
    let i = m.find("a").unwrap();
    let mut with = |f: &dyn Fn(&mut Paint), compact| {
        m[i].paint = Paint::default();
        f(&mut m[i].paint);
        draw(&m, compact).boxes[0].clone()
    };
    let plain = with(&|_| (), false);
    let small = with(&|_| (), true);
    assert!(small.rect.w <= plain.rect.w && small.icon.as_ref().unwrap().size == 20.0);
    let tile = with(&|p| p.look = Look::Tile, false);
    let icon = tile.icon.unwrap();
    assert!(icon.size == 30.0 && tile.texts[0].y > icon.y + 30.0);
    assert!((tile.texts[0].x - tile.rect.x - tile.rect.w / 2.0).abs() < 0.01);
    let cylinder = with(&|p| p.shape = Shape::Cylinder, false);
    assert_eq!(cylinder.icon.unwrap().y - cylinder.rect.y, 18.0);
    let bar = with(&|p| p.look = Look::Bar, true);
    assert_eq!(bar.icon.unwrap().x - bar.rect.x, 10.0);
    let bare = with(&|p| p.hide = ["icon", "detail", "meta"].map(String::from).to_vec(), false);
    assert!(bare.icon.is_none() && bare.texts.len() == 1);
}

#[test]
fn the_legend_explains_styles_volumes_and_sources() {
    let mut m = model("a = app \"A\"\nb = app \"B\"\nc = app \"C\"\na -[data]-> b \"One\" { volume \"40 GB/day\" }\nb -[data]-> c { volume \"2 GB/day\" }\n");
    m.ask.labels = Some(Labels::Numbered);
    m.keys = (0..12).map(|i| Key { label: format!("Style number {i}"), paint: Paint::default() }).collect();
    let source = |key: &str, letter: &str, link: &str| Reference {
        raw: String::new(),
        key: key.into(),
        letter: letter.into(),
        label: "What it says".into(),
        link: link.into(),
        at: Span::default(),
    };
    m.refs = vec![source("used", "a", "https://www.example.com/a/very/long/path/"), source("spare", "b", "https://example.com"), source("line", "c", "")];
    let i = m.find("a").unwrap();
    m[i].detail = rich(vec![run("Seen", |_| ()), run("a", |r| r.cite = Some("used".into()))]);
    m.edges[0].label = rich(vec![run("Sent", |_| ()), run("c", |r| r.cite = Some("line".into()))]);
    let s = draw(&m, false);
    assert_eq!(s.key.len(), 1);
    assert_eq!(s.samples.iter().map(|x| x.text.text.as_str()).collect::<Vec<_>>(), ["2 GB/day", "40 GB/day"]);
    assert_eq!(s.swatches.len(), 12);
    assert!(s.swatches[11].at.y > s.swatches[0].at.y && s.swatches.iter().all(|k| k.at.x < s.width));
    assert_eq!(s.sources.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), ["used", "line"]);
    assert_eq!(s.sources[0].texts.last().unwrap().text, "example.com/a/very/long/path");
    assert!(s.sources[1].texts.iter().all(|t| t.y < s.height));
    // A source goes when the words that cite it are hidden.
    m[i].paint.hide = vec!["detail".into()];
    assert_eq!(draw(&m, false).sources.len(), 1);
}

#[test]
fn nothing_changes_the_model() {
    let m = model(&board(4, true));
    let before = serde_json::to_string(&m).unwrap();
    arrange(&m, &Faces::default(), false).unwrap();
    assert_eq!(serde_json::to_string(&m).unwrap(), before);
}

/// Every line at an icon with no box ends just outside it, whichever way the
/// drawing flows, and none of them slants.
#[test]
fn lines_reach_an_icon_with_no_box() {
    let body = "b1 -> hub\nb2 -> hub\nb3 -> hub \"label\"\nhub -[data]-> c1\nhub -[access]-> c2\nc1 -> c2\ng.in -> c2\nhub -> g.in\n";
    let names = "b1 = app \"One\"\nb2 = app \"Two\" \"Some more words\"\nb3 = app \"Three\"\nhub = app \"Hub\" \"A detail that is long enough to wrap over two lines\"\nc1 = database \"C1\"\nc2 = app \"C2\"\ng = group \"G\" { in = app \"In\" }\n";
    for head in ["direction right", "direction down", "layout grid 3", "view layers", "view board\ncolumns { a \"A\" }"] {
        for small in [false, true] {
            let mut m = model(&format!("{head}\n{names}{body}"));
            for e in &mut m.elements {
                if e.children.is_empty() {
                    e.paint.look = Look::Icon;
                }
            }
            let s = draw(&m, small);
            for r in &s.routes {
                for (id, p) in [(&r.from, r.points[0]), (&r.to, r.points[r.points.len() - 1])] {
                    let b = s.boxes.iter().find(|b| b.id == *id).unwrap();
                    let i = b.icon.as_ref().unwrap();
                    let (across, up) = ((i.x..=i.x + i.wide).contains(&p.x), (i.y..=i.y + i.size).contains(&p.y));
                    let near = |a: f64, b: f64| (a - b).abs() < 5.0;
                    let side = up && (near(p.x, i.x) || near(p.x, i.x + i.wide));
                    let low = b.texts.iter().fold(0.0f64, |y, t| y.max(t.y));
                    let q = if p == r.points[0] { r.points[1] } else { r.points[r.points.len() - 2] };
                    assert!(if side { near(p.y, q.y) } else { near(p.x, q.x) }, "{head} {small}: {} to {} meets its icon sideways {:?}", r.from, r.to, r.points);
                    assert!(side || (across && near(p.y, i.y)) || (p.y > low && p.y <= b.rect.bottom() + 8.5), "{head} {small}: {} to {} ends at {p:?}, icon {i:?}", r.from, r.to);
                }
                for w in r.points.windows(2) {
                    assert!((w[0].x - w[1].x).abs() < 0.5 || (w[0].y - w[1].y).abs() < 0.5, "{head}: a slanted line {:?}", r.points);
                }
            }
        }
    }
}
