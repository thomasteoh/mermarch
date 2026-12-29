//! Flow drawings with lines to and from containers, and very large ones.

mod common;

use common::*;
use mermarch_layout::Point;
use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Containers, some inside others, with lines that end at any of them.
fn nested(seed: u64) -> String {
    let mut r = Rng::new(seed);
    let mut s = ["", "direction right\n", "direction down\n"][r.below(3)].to_string();
    let groups = 2 + r.below(4);
    let mut names = vec!["x".to_string(), "y".to_string()];
    s += "x = app \"X\"\ny = app \"Y\"\n";
    for g in 0..groups {
        let _ = writeln!(s, "g{g} = group \"Group {g}\" {{");
        names.push(format!("g{g}"));
        for i in 0..1 + r.below(5) {
            let _ = writeln!(s, "n{i} = dataset \"Item {i}\"");
            names.push(format!("g{g}.n{i}"));
        }
        if r.below(3) == 0 {
            s += "in = group \"Inner\" {\na = app \"A\"\nb = app \"B\"\n}\n";
            names.extend(["", ".a", ".b"].map(|n| format!("g{g}.in{n}")));
        }
        s += "}\n";
    }
    for _ in 0..names.len() * 5 / 4 {
        let (a, b) = (&names[r.below(names.len())], &names[r.below(names.len())]);
        if a != b && !a.starts_with(&format!("{b}.")) && !b.starts_with(&format!("{a}.")) {
            let _ = writeln!(s, "{a} {} {b}", ["->", "-[data]->", "-[access]->"][r.below(3)]);
        }
    }
    s
}

#[test]
fn lines_meet_containers_clear_of_their_corners() {
    // ELK gives up by panicking, which would put a message on stderr.
    static STOPS: AtomicUsize = AtomicUsize::new(0);
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if p.location().is_some_and(|l| l.file().contains("elk")) {
            STOPS.fetch_add(1, Ordering::Relaxed);
        } else {
            usual(p);
        }
    }));
    let (mut bad, mut ends) = (vec![], 0);
    for seed in 1..=120 {
        let m = model(&nested(seed));
        let s = draw(&m, false);
        ends += s.routes.iter().filter(|r| s.boxes.iter().any(|b| b.container && (b.id == r.from || b.id == r.to))).count();
        bad.extend([hugging(&s), faults(&m, &s)].concat().into_iter().map(|f| format!("seed {seed}: {f}")));
    }
    println!("{ends} lines end at a container, {} faults", bad.len());
    bad.iter().take(40).for_each(|b| println!("{b}"));
    assert!(ends > 200 && bad.is_empty());
    assert_eq!(STOPS.load(Ordering::Relaxed), 0);
}

#[test]
fn the_border_check_notices_faults() {
    let s = lay("a = app \"A\"\ng = group \"G\" {\nb = app \"B\"\nc = app \"C\"\n}\na -> g\n");
    assert!(hugging(&s).is_empty());
    let r = s.boxes.iter().find(|b| b.id == "g").unwrap().rect;
    let mut bad = s.clone();
    bad.routes[0].points = vec![Point { x: r.x + 2.0, y: r.y - 50.0 }, Point { x: r.x + 2.0, y: r.y }];
    assert!(hugging(&bad)[0].contains("corner"), "{:?}", hugging(&bad));
    bad.routes[0].points = vec![Point { x: r.x - 20.0, y: r.y - 2.0 }, Point { x: r.x + 60.0, y: r.y - 2.0 }, Point { x: r.x + 60.0, y: r.y }];
    assert!(hugging(&bad)[0].contains("along the border"), "{:?}", hugging(&bad));
}

/// Cards in a chain, either dealt out between the groups in turn or filling
/// one group after another.
fn chain(cards: usize, groups: usize, dealt: bool) -> String {
    let home = |i: usize| if dealt { i % groups } else { i * groups / cards };
    let mut s = String::new();
    for g in 0..groups {
        writeln!(s, "g{g} = group \"Group {g}\" {{").unwrap();
        for i in (0..cards).filter(|&i| home(i) == g) {
            writeln!(s, "  n{i} = service \"Service {i}\"").unwrap();
        }
        s.push_str("}\n");
    }
    for i in 1..cards {
        writeln!(s, "g{}.n{} -> g{}.n{i}", home(i - 1), i - 1, home(i)).unwrap();
    }
    s
}

#[test]
fn chains_that_weave_between_many_containers_become_layers() {
    let said = |src: &str| lay(src).warnings.iter().any(|w| w.text.contains("weave between"));
    assert!(said(&chain(900, 60, true)));
    assert!(!said(&chain(200, 20, false)));
}

/// A container that runs down the page is as wide as its title row, and no
/// taller than what it holds.
#[test]
fn a_narrow_container_fits_its_own_title() {
    let s = lay("direction down\nhub = network \"Hub\" { edge = subnet \"Edge subnet\" { meta \"10.60.16.0/24\"; gw = gateway \"GW\" } }\nx = app\nx -> hub.edge.gw");
    let find = |id: &str| s.boxes.iter().find(|b| b.id == id).unwrap().rect;
    let (edge, gw) = (find("hub.edge"), find("hub.edge.gw"));
    assert!(edge.w > gw.w + 40.0, "{edge:?} {gw:?}");
    assert!(edge.y + edge.h - gw.y - gw.h < 40.0, "{edge:?} {gw:?}");
}

#[test]
fn nesting_does_not_double_the_time() {
    let src = format!("{}y = app{}\n", "x = group { ".repeat(60), " }".repeat(60));
    let from = std::time::Instant::now();
    let s = lay(&src);
    assert!(s.boxes.len() == 61 && from.elapsed().as_secs() < 20, "{} in {:?}", s.boxes.len(), from.elapsed());
}
