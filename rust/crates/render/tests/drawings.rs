//! Checks on whole drawings: they repeat, stay clean and survive bad input.

use mermarch_core::Theme;
use mermarch_core::{compile, view};
use mermarch_layout::{Point, Rect, Scene, arrange};
use mermarch_render::{Faces, NoIcons, Options};
use std::fmt::Write;

fn load(p: &str) -> Option<String> {
    std::fs::read_to_string(format!("{}/../../../examples/{p}", env!("CARGO_MANIFEST_DIR"))).ok()
}

fn lay(src: &str) -> Scene {
    let c = compile("t.mermarch", src, &load);
    assert!(!c.failed(), "{:?}\n{src}", c.problems);
    arrange(&view::view(&c.model, c.model.ask.depth), &Faces::default(), false).unwrap()
}

fn draw(src: &str) -> String {
    let c = compile("t.mermarch", src, &load);
    mermarch_render::draw(&c, &Options::new(&Theme::default(), &NoIcons)).unwrap().svg
}

/// A small fixed generator, so a failure can be repeated.
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// `groups` of 0 gives a flat system.
fn system(seed: u64, groups: usize) -> String {
    let mut r = Rng(seed * 7919 + 17);
    let kinds = ["app", "service", "dataset", "storage", "report", "secret"];
    let rels = ["->", "-[data]->", "-[access]->", "-[operations]->"];
    let count = 8 + r.below(14);
    let mut s = String::from("direction right\n");
    let mut names = Vec::new();
    for g in 0..groups.max(1) {
        if groups > 0 {
            let _ = writeln!(s, "g{g} = group \"Group {g}\" {{");
        }
        for i in (0..count).filter(|i| i % groups.max(1) == g) {
            let _ = writeln!(s, "n{i} = {} \"Item {i}\"", kinds[r.below(kinds.len())]);
            names.push(if groups > 0 { format!("g{g}.n{i}") } else { format!("n{i}") });
        }
        if groups > 0 {
            s.push_str("}\n");
        }
    }
    for _ in 0..count * 5 / 4 {
        let (a, b) = (r.below(count), r.below(count));
        if a != b {
            let _ = writeln!(s, "{} {} {}", names[a], rels[r.below(rels.len())], names[b]);
        }
    }
    s
}

fn segments(p: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    p.windows(2).map(|w| (w[0], w[1]))
}

/// Lines of different kinds, or with no end in common, that share a stretch.
fn overlaps(s: &Scene) -> usize {
    let mut n = 0;
    for (i, a) in s.routes.iter().enumerate() {
        for b in &s.routes[i + 1..] {
            if a.line == b.line && (a.from == b.from || a.to == b.to) {
                continue;
            }
            let hit = segments(&a.points).any(|(p, q)| {
                segments(&b.points).any(|(u, v)| {
                    let along = |a0: f64, a1: f64, b0: f64, b1: f64| a0.max(a1).min(b0.max(b1)) - a0.min(a1).max(b0.min(b1)) > 3.0;
                    (p.y == q.y && u.y == v.y && (p.y - u.y).abs() < 1.5 && along(p.x, q.x, u.x, v.x))
                        || (p.x == q.x && u.x == v.x && (p.x - u.x).abs() < 1.5 && along(p.y, q.y, u.y, v.y))
                })
            });
            n += usize::from(hit);
        }
    }
    n
}

/// Lines that run through a card.
fn through(s: &Scene) -> usize {
    let hits = |r: &Rect, p: Point, q: Point| p.x.min(q.x) < r.right() - 2.0 && p.x.max(q.x) > r.x + 2.0 && p.y.min(q.y) < r.bottom() - 2.0 && p.y.max(q.y) > r.y + 2.0;
    s.routes.iter().map(|l| s.boxes.iter().filter(|b| !b.container && segments(&l.points).any(|(p, q)| hits(&b.rect, p, q))).count()).sum()
}

fn cards_apart(s: &Scene) {
    for (i, a) in s.boxes.iter().enumerate().filter(|b| !b.1.container) {
        for b in s.boxes[i + 1..].iter().filter(|b| !b.container) {
            let (p, q) = (&a.rect, &b.rect);
            assert!(p.x >= q.right() || q.x >= p.right() || p.y >= q.bottom() || q.y >= p.bottom(), "{} overlaps {}", a.id, b.id);
        }
    }
}

fn random(groups: usize) {
    let (mut over, mut thru, mut lines) = (0, 0, 0);
    for seed in 1..=60 {
        let s = lay(&system(seed, groups));
        cards_apart(&s);
        let (o, t) = (overlaps(&s), through(&s));
        if o + t > 0 {
            println!("seed {seed}: {o} overlaps, {t} through a card");
        }
        over += o;
        thru += t;
        lines += s.routes.len();
    }
    println!("{groups} groups: {over} overlaps and {thru} lines through cards, in {lines} lines");
    assert_eq!((over, thru), (0, 0));
}

#[test]
fn the_checks_notice_faults() {
    let mut s = lay("direction right\na = app \"A\"\nb = app \"B\"\na -> b\n");
    let mut copy = s.routes[0].clone();
    (copy.from, copy.to) = ("x".into(), "y".into());
    s.routes.push(copy);
    assert_eq!((overlaps(&s), through(&s)), (1, 0));
    s.routes[1].points = vec![Point { x: -50.0, y: 20.0 }, Point { x: 900.0, y: 20.0 }];
    assert_eq!(through(&s), 2);
}

#[test]
fn flat_systems_are_clean() {
    random(0);
}
#[test]
fn grouped_systems_are_clean() {
    random(4);
}

#[test]
fn examples_are_clean() {
    for f in ["company", "network", "platform", "request"] {
        let s = lay(&load(&format!("{f}.mermarch")).unwrap());
        cards_apart(&s);
        assert_eq!((overlaps(&s), through(&s)), (0, 0), "{f}");
    }
}

#[test]
fn output_repeats_on_every_thread() {
    let src = system(3, 4);
    let first = draw(&src);
    std::thread::scope(|t| {
        let all: Vec<_> = (0..8).map(|_| t.spawn(|| (0..4).all(|_| draw(&src) == first))).collect();
        assert!(all.into_iter().all(|h| h.join().unwrap()));
    });
}

#[test]
fn bad_input_gives_problems_not_crashes() {
    let deep = "a = group \"A\" {\n".repeat(5000);
    let wide = "for i in 1..100000 { for j in 1..100000 { x = app \"X\" } }".to_string();
    let quote = "a = app \"never closed\n".to_string();
    let cases = [
        deep,
        wide,
        quote,
        "include \"../../etc/passwd\"".into(),
        "a -> ".into(),
        "}}}}".into(),
        "a = nonsense \"x\"".into(),
        "\u{0}\u{1}\u{2}".into(),
        "a = a\na -> a.b.c".into(),
    ];
    for src in cases {
        let c = compile("t.mermarch", &src, &load);
        assert!(c.failed(), "accepted {:?}", src.chars().take(40).collect::<String>());
    }
}

#[test]
fn odd_text_stays_valid() {
    for label in ["R&D <b> 'x' > y", "日本語 テスト", "😀 party", "Ωμέγα", "tab\there", "\u{7}bell"] {
        let out = draw(&format!("a = app \"{label}\"\n"));
        assert!(!out.contains('\u{7}') && !out.contains("<b>"));
        #[cfg(feature = "pixels")]
        mermarch_render::pixels::png(&out, &mermarch_render::pixels::Png { zoom: 1.0, ..Default::default() }).unwrap();
    }
}

#[test]
fn every_nesting_cut_of_an_example_is_handled() {
    // Cutting a file anywhere must never crash, as an editor does it all day.
    let src = load("company.mermarch").unwrap();
    for i in (0..src.len()).step_by(7).filter(|&i| src.is_char_boundary(i)) {
        let c = compile("t.mermarch", &src[..i], &load);
        if !c.failed() {
            arrange(&view::view(&c.model, c.model.ask.depth), &Faces::default(), false).unwrap();
        }
    }
}

#[test]
fn a_followed_trace_stands_out() {
    let src = "g = group \"G\" {\n  a = app\n  b = app\n  c = app\n}\ng.a -> g.b\ng.b -> g.c\ng.a -> g.c\ntrace t { g.a -> g.b }\n";
    assert!(!draw(src).contains("opacity=\"0.35\""));
    let s = lay(&format!("{src}follow t"));
    let faint: Vec<&str> = s.boxes.iter().filter(|b| b.faint).map(|b| b.id.as_str()).collect();
    assert_eq!((faint, s.routes.iter().filter(|r| r.faint).count()), (vec!["g.c"], 2));
    assert!(draw(&format!("{src}follow t")).contains("opacity=\"0.35\""));
}
