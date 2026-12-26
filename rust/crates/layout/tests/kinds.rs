//! The entities, matrix and transit views, and numbered steps.

mod common;

use common::*;
use mermarch_core::kinds::{End, Line, View};
use mermarch_layout::{Ground, OTHERS, Point, Route, Scene};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::time::Instant;

const SHOP: &str = r#"view entities
entity customer "Customer" { key customer_id }
entity store "Store" { key store_id }
entity day "Day" { key date }
gold = group "Gold" {
  customers = dataset "Customers" { grain customer
    customer_id: string key -> customer
  }
  orders = dataset "Orders" { grain order_id
    order_id: string key
    customer_id: string -> customer { null "guest" }
    sold_at: string -> store
    sent_from: string -> store
  }
  lines = dataset "Lines" { grain order_id, line_no
    order_id: string
    line_no: int
  }
  parcels = dataset "Parcels" {
    parcel_id: string key
    order_id: string
    line_no: int
  }
  notes = dataset "Notes"
}
"#;

fn ends(s: &Scene, from: &str, to: &str) -> Vec<(End, End)> {
    s.routes.iter().filter(|r| r.from == from && r.to == to).map(|r| (r.tail, r.head)).collect()
}

#[test]
fn table_ends_come_from_keys_and_grain() {
    let s = lay(SHOP);
    assert_eq!(ends(&s, "gold.customers", "entity:customer"), [(End::Bar, End::Bar)]);
    assert_eq!(ends(&s, "gold.orders", "entity:customer"), [(End::Many, End::Circle)]);
    // Two columns to one entity are two roles, each with its name.
    assert_eq!(ends(&s, "gold.orders", "entity:store"), [(End::Many, End::Bar); 2]);
    assert_eq!(ends(&s, "gold.lines", "gold.orders"), [(End::Many, End::Bar)]);
    // A parcel holds a line's whole key, which already leads to the order.
    assert_eq!(ends(&s, "gold.parcels", "gold.lines"), [(End::Many, End::Bar)]);
    assert_eq!(ends(&s, "gold.parcels", "gold.orders"), []);
    assert_eq!(s.routes.len(), 6);
    assert!(s.warnings.iter().any(|w| w.text.contains("1 dataset has no columns")), "{:?}", s.warnings);
    // An entity with no table is still drawn.
    assert!(s.boxes.iter().any(|b| b.id == "entity:day"));
    // Dropping the grain changes what one row is.
    let loose = lay(&SHOP.replace(" { grain customer", " {").replace("string key -> customer", "string -> customer"));
    assert_eq!(ends(&loose, "gold.customers", "entity:customer"), [(End::Many, End::Bar)]);
}

#[test]
fn long_tables_keep_their_keys() {
    let columns: String = (0..40).map(|i| format!("c{i}: string\n")).collect();
    let src = format!("view entities\nentity e \"E\" {{ key e_id }}\nt = dataset \"T\" {{ grain t_id\n{columns}t_id: string key\nx: string -> e\n}}\n");
    let words = |s: &Scene| -> Vec<String> { s.boxes.iter().filter(|b| b.id == "t").flat_map(|b| &b.texts).map(|t| t.text.clone()).collect() };
    let short = words(&lay(&src));
    for want in ["t_id", "x", "and 31 more columns"] {
        assert!(short.iter().any(|t| t == want), "{want} in {short:?}");
    }
    assert!(words(&lay(&format!("show columns\n{src}"))).iter().any(|t| t == "c39"));
}

/// The names beside and above a mark.
fn cell(s: &Scene, r: &Route) -> (String, String) {
    let at = r.points[0];
    let titles: Vec<_> =
        s.ground.iter().filter_map(|g| if let Ground::Title { text, .. } = g { Some(text) } else { None }).filter(|t| t.text != "From" && t.text != "To").collect();
    let lines = s.ground.iter().find_map(|g| if let Ground::Rules { lines } = g { Some(lines) } else { None }).unwrap();
    let top = lines.iter().flatten().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let near = |list: Vec<(f64, &String)>| list.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1.clone();
    let row = near(titles.iter().filter(|t| t.y > top).map(|t| ((t.y - 4.0 - at.y).abs(), &t.text)).collect());
    (row, near(titles.iter().filter(|t| t.y < top).map(|t| ((t.x - at.x).abs(), &t.text)).collect()))
}

/// What the names of a line's two ends say.
fn named(m: &mermarch_core::Model, r: &Route) -> (String, String) {
    let name = |p: &str| m[m.find(p).unwrap()].label.to_string();
    (name(&r.from), name(&r.to))
}

fn square(count: usize, seed: u64) -> String {
    let mut r = Rng::new(seed);
    let mut s = "view matrix\n".to_string();
    for g in 0..count.div_ceil(8) {
        let _ = writeln!(s, "g{g} = group \"Group number {g}\" {{");
        for i in g * 8..(g * 8 + 8).min(count) {
            let _ = writeln!(s, "n{i} = app \"Application {i}\"");
        }
        s += "}\n";
    }
    for a in 0..count {
        for _ in 0..3 {
            let b = r.below(count);
            if a != b {
                let _ = writeln!(s, "g{}.n{a} {} g{}.n{b}", a / 8, ["->", "-[data]->", "-[access]->", "-[logs_to]->"][r.below(4)], b / 8);
            }
        }
    }
    // Every element is both a row and a column.
    for a in 0..count {
        let b = (a + 1) % count;
        let _ = writeln!(s, "g{}.n{a} -> g{}.n{b}", a / 8, b / 8);
    }
    s
}

#[test]
fn marks_are_in_the_cell_of_their_two_ends() {
    let m = model(&square(24, 3));
    let s = draw(&m, false);
    assert!(s.routes.len() > 60);
    let mut spots = BTreeSet::new();
    for r in &s.routes {
        assert!(r.mark.is_some());
        assert_eq!(cell(&s, r), named(&m, r));
        let key = ((r.points[0].x * 10.0) as i64, (r.points[0].y * 10.0) as i64);
        assert!(spots.insert(key), "two marks at one spot");
    }
    // The check notices a mark in the wrong cell.
    let mut wrong = s.routes[0].clone();
    wrong.points[0].y += 22.0;
    assert_ne!(cell(&s, &wrong), named(&m, &wrong));
    let m = model("view matrix\na -> b\nb -> a\ng = group \"G\" {\nc = app \"C\"\n}\na -[data]-> g\n");
    let both = draw(&m, false);
    assert_eq!(both.routes.len(), 3);
    both.routes.iter().for_each(|r| assert_eq!(cell(&both, r), named(&m, r)));
}

#[test]
fn forty_by_forty_fits_a_page() {
    let s = lay(&square(40, 1));
    assert!(s.warnings.is_empty(), "{:?} at {} by {}", s.warnings, s.width, s.height);
    // The smallest words are 12 pixels, on a page of 186 by 273 mm.
    let scale = |w: f64, h: f64| (w / s.width).min(h / s.height).min(1.0);
    let points = 12.0 * 0.75 * scale(703.0, 1032.0).max(scale(1032.0, 703.0));
    assert!(points >= 5.95, "{points}");
    assert!(lay(&square(120, 1)).warnings.iter().any(|w| w.text.contains("A4")));
}

fn network(seed: u64) -> String {
    let mut r = Rng::new(seed);
    let mut s = "view transit\n".to_string();
    let depth = 3 + r.below(4);
    let mut rows: Vec<Vec<String>> = vec![];
    for d in 0..depth {
        let count = 1 + r.below(6);
        let _ = writeln!(s, "z{d} = group \"Stage {d}\" {{");
        rows.push((0..count).map(|i| format!("z{d}.n{i}")).collect());
        for i in 0..count {
            let _ = writeln!(s, "n{i} = {} \"Station {d} {i}\"", if d == 0 { "source" } else { "dataset" });
        }
        s += "}\n";
    }
    let mut made = BTreeSet::new();
    for d in 1..depth {
        for to in &rows[d] {
            for _ in 0..1 + r.below(2) {
                let from = &rows[if r.below(4) == 0 { r.below(d) } else { d - 1 }];
                let from = &from[r.below(from.len())];
                if made.insert((from.clone(), to.clone())) {
                    let _ = writeln!(s, "{from} -[data]-> {to}");
                }
            }
        }
    }
    s
}

/// Straight pieces of the lines with a colour, long enough to notice.
fn tracks(s: &Scene) -> Vec<(usize, &Route, Point, Point)> {
    s.routes.iter().filter_map(|r| Some((r.track?, r))).flat_map(|(t, r)| r.points.windows(2).map(move |w| (t, r, w[0], w[1]))).collect()
}

/// What a client would see as wrong on a transit map.
fn muddled(s: &Scene) -> Vec<String> {
    let mut out = vec![];
    let all = tracks(s);
    for (i, (t, a, p, q)) in all.iter().enumerate() {
        let (dx, dy) = ((q.x - p.x).abs(), (q.y - p.y).abs());
        if dx > 0.01 && dy > 0.01 && (dx - dy).abs() > 0.01 {
            out.push(format!("{}>{} isn't level, upright or at 45 degrees", a.from, a.to));
        }
        for (u, b, m, n) in &all[i + 1..] {
            // Turned so that pieces the same way are level.
            let long = (q.x - p.x).hypot(q.y - p.y);
            if t == u || long < 1.0 {
                continue;
            }
            let (ex, ey) = ((q.x - p.x) / long, (q.y - p.y) / long);
            let along = |c: &Point| (c.x - p.x) * ex + (c.y - p.y) * ey;
            let across = |c: &Point| ((c.y - p.y) * ex - (c.x - p.x) * ey).abs();
            let shared = along(m).max(along(n)).min(long) - along(m).min(along(n)).max(0.0);
            if across(m) < 4.0 && across(n) < 4.0 && shared > 10.0 {
                out.push(format!("{}>{} lies on {}>{} for {shared}", a.from, a.to, b.from, b.to));
            }
        }
        for b in s.boxes.iter().filter(|b| b.id != a.from && b.id != a.to) {
            let Some(r) = b.stop else { continue };
            let clear = (0..=40).map(|k| f64::from(k) / 40.0).all(|k| {
                let c = Point { x: p.x + (q.x - p.x) * k, y: p.y + (q.y - p.y) * k };
                c.x < r.x || c.x > r.right() || c.y < r.y || c.y > r.bottom()
            });
            if !clear {
                out.push(format!("{}>{} runs through {}", a.from, a.to, b.id));
            }
        }
    }
    let stops: Vec<_> = s.boxes.iter().filter_map(|b| Some((b, b.stop?))).collect();
    for (i, (a, p)) in stops.iter().enumerate() {
        for (b, q) in &stops[i + 1..] {
            if p.x < q.right() && q.x < p.right() && p.y < q.bottom() && q.y < p.bottom() {
                out.push(format!("{} is on {}", a.id, b.id));
            }
        }
    }
    // Each colour gets on and off at a stop.
    for r in s.routes.iter().filter(|r| r.track.is_some()) {
        for (id, p) in [(&r.from, r.points[0]), (&r.to, r.points[r.points.len() - 1])] {
            let Some((_, q)) = stops.iter().find(|b| b.0.id == *id) else { continue };
            if p.x < q.x - 0.1 || p.x > q.right() + 0.1 || p.y < q.y - 0.1 || p.y > q.bottom() + 0.1 {
                out.push(format!("{}>{} misses {id}", r.from, r.to));
            }
        }
    }
    out
}

#[test]
fn transit_maps_are_clean() {
    let (mut bad, mut lines) = (vec![], 0);
    for seed in 1..=200 {
        let s = lay(&network(seed));
        lines += s.routes.len();
        bad.extend(muddled(&s).into_iter().map(|f| format!("seed {seed}: {f}")));
    }
    println!("{lines} lines, {} faults", bad.len());
    bad.iter().take(40).for_each(|b| println!("{b}"));
    assert!(lines > 2000 && bad.is_empty());
}

#[test]
fn the_transit_checks_notice_faults() {
    let s = lay("view transit\na = source \"A\"\nb = source \"B\"\na -[data]-> c -[data]-> d\nb -[data]-> c\n");
    assert_eq!(muddled(&s), Vec::<String>::new());
    // Both colours in one place.
    let mut on = s.clone();
    let base = on.routes[0].points.clone();
    let twin = on.routes.iter().position(|r| r.from == s.routes[0].from && r.track != s.routes[0].track);
    let other = twin.or_else(|| on.routes.iter().position(|r| r.track != s.routes[0].track)).unwrap();
    on.routes[other].points = base;
    assert!(muddled(&on).iter().any(|f| f.contains("lies on")));
    let mut slant = s.clone();
    let n = slant.routes[0].points.len();
    slant.routes[0].points[n - 1].y += 3.0;
    assert!(muddled(&slant).iter().any(|f| f.contains("45")));
    let mut over = s.clone();
    let at = over.boxes.iter().find(|b| b.id == "c").unwrap().stop.unwrap();
    over.boxes.iter_mut().filter(|b| b.id == "d").for_each(|b| b.stop = Some(at));
    assert!(muddled(&over).iter().any(|f| f.contains("is on")));
}

#[test]
fn colours_run_out_politely() {
    let src: String = (0..20).map(|i| format!("s{i} = source \"Source {i}\"\ns{i} -[data]-> hub\n")).collect();
    let s = lay(&format!("view transit\n{src}"));
    let used: BTreeSet<usize> = s.routes.iter().filter_map(|r| r.track).collect();
    assert!(used.contains(&OTHERS) && used.len() <= 13, "{used:?}");
    assert!(!s.warnings.is_empty());
    assert_eq!(muddled(&s).iter().filter(|f| !f.contains("lies on")).count(), 0);
}

/// The same source with a trace to follow, given as pairs and words.
fn follow(src: &str, steps: &[(&str, &str, &str)]) -> String {
    let steps: String = steps.iter().map(|(a, b, w)| if w.is_empty() { format!("{a} -> {b}\n") } else { format!("{a} -> {b} \"{w}\"\n") }).collect();
    format!("{src}trace order \"Order\" {{\n{steps}}}\nfollow order\n")
}

const VIEWS: [View; 6] = [View::Flow, View::Layers, View::Map, View::Board, View::Matrix, View::Transit];

#[test]
fn steps_are_numbered_along_the_lines_in_order() {
    let src = "a = source \"A\"\ng = group \"G\" {\nb = app \"B\"\nc = app \"C\"\n}\na -[data]-> g.b \"loads\"\ng.b -[data]-> g.c\ng.c -[data]-> d\na -[data]-> d \"other\"\n";
    let steps = [("a", "g.b", "First of all"), ("g.b", "g.c", ""), ("g.c", "d", "Out again"), ("a", "g.b", "")];
    for view in VIEWS {
        let mut m = model(&follow(src, &steps));
        m.ask.view = Some(view);
        let s = draw(&m, false);
        assert_eq!(s.steps.iter().map(|b| b.number).collect::<Vec<_>>(), [1, 2, 3, 4], "{view:?}");
        let key: BTreeMap<usize, String> = s.key.iter().map(|k| (k.number, k.texts[1].text.clone())).collect();
        assert_eq!(key.into_values().collect::<Vec<_>>(), ["First of all", "B to C", "Out again", "loads"], "{view:?}");
        // Each is on its line, or right beside it, and clear of the others.
        for (b, (from, to, _)) in s.steps.iter().zip(&steps) {
            let r = s.routes.iter().find(|r| r.from == *from && r.to == *to).unwrap();
            let far = |c: Point, p: Point, q: Point| {
                let (dx, dy) = (q.x - p.x, q.y - p.y);
                let k = (((c.x - p.x) * dx + (c.y - p.y) * dy) / (dx * dx + dy * dy).max(0.01)).clamp(0.0, 1.0);
                (p.x + dx * k - c.x).hypot(p.y + dy * k - c.y)
            };
            let near = match &r.points[..] {
                [p] => far(b.centre, *p, *p),
                all => all.windows(2).map(|w| far(b.centre, w[0], w[1])).fold(f64::INFINITY, f64::min),
            };
            assert!(near < 45.0, "{view:?} step {} is {near} from its line", b.number);
            let close = s.steps.iter().filter(|o| (o.centre.x - b.centre.x).hypot(o.centre.y - b.centre.y) < 18.0).count();
            assert_eq!(close, 1, "{view:?} step {}", b.number);
        }
        assert!(s.key.iter().flat_map(|k| &k.texts).all(|t| t.y < s.height));
        // The same lines are drawn without the trace.
        m.ask.follow = None;
        assert_eq!(draw(&m, false).routes.len(), s.routes.len(), "{view:?}");
    }
}

#[test]
fn a_step_with_no_line_says_so() {
    let mut m = model(&follow("a = app \"A\"\nb = app \"B\"\nc = app \"C\"\na -> b\nb -> c\n", &[("a", "b", ""), ("b", "c", "")]));
    m.edges.pop();
    let s = draw(&m, false);
    assert_eq!(s.steps.len(), 1);
    assert!(s.warnings.iter().any(|w| w.text.contains("step 2 of the trace")), "{:?}", s.warnings);
}

#[test]
fn a_hub_too_big_for_a_flow_is_drawn_another_way() {
    let src: String = (0..2000).map(|i| format!("n{i} = app \"N\"\nn{i} -> hub \"L{i}\"\n")).collect();
    let t = Instant::now();
    let s = lay(&src);
    assert!(t.elapsed().as_millis() < 4000, "{:?}", t.elapsed());
    assert!(s.warnings.iter().any(|w| w.text.contains("not as a flow")), "{:?}", s.warnings);
    assert!(lay("a -> b\n").warnings.is_empty());
}

#[test]
fn the_new_views_are_quick_and_steady() {
    let mut r = Rng::new(5);
    let mut flows = String::new();
    let mut tables = "view entities\n".to_string();
    for i in 0..1000 {
        let _ = writeln!(flows, "n{i} = {} \"Item {i}\"", if i < 30 { "source" } else { "dataset" });
        if i >= 30 {
            let _ = writeln!(flows, "n{} -[data]-> n{i}", r.below(i));
        }
        let _ = writeln!(tables, "entity e{i} \"E{i}\" {{ key e{i}_id }}\nt{i} = dataset \"T{i}\" {{\nt{i}_id: string key\ne{}_id: string\n}}", r.below(1000));
    }
    for src in [tables, format!("view matrix\n{flows}"), format!("view transit\n{flows}")] {
        let m = model(&src);
        let t = Instant::now();
        let s = draw(&m, false);
        println!("{:?}: {:.1?} {} by {}", m.ask.view, t.elapsed(), s.width, s.height);
        assert!(t.elapsed().as_millis() < 5000);
        assert!(s.width.is_finite() && s.height.is_finite());
        assert_eq!(serde_json::to_string(&s).unwrap(), serde_json::to_string(&draw(&m, false)).unwrap());
    }
}

#[test]
fn a_matrix_mark_says_the_line_style() {
    let s = lay("view matrix\na -[data]-> b\na -> b\na -[access]-> c\n");
    let lines: BTreeSet<Line> = s.routes.iter().map(|r| r.line).collect();
    assert_eq!(lines.len(), 3);
    assert!(s.samples.len() >= 3);
}

#[test]
fn traces_colour_a_transit_map() {
    let src = "view transit\na = source \"A\"\nb = source \"B\"\na -[data]-> c -[data]-> d\nb -[data]-> c\ntrace one \"The first way\" {\na -> c\nc -> d\n}\n";
    let s = lay(src);
    let names: Vec<&str> = s.samples.iter().map(|k| k.text.text.as_str()).collect();
    assert_eq!(names, ["The first way", "Other data"]);
    // A folded step has no line of its own.
    let deep = "depth 1\ng = group \"G\" {\na = app \"A\"\nb = app \"B\"\na -> b\n}\ng.b -[data]-> h\n";
    for view in VIEWS {
        let mut m = model(&follow(deep, &[("g.a", "g.b", ""), ("g.b", "h", "Out")]));
        m.ask.view = Some(view);
        let s = draw(&m, false);
        assert_eq!(s.steps.iter().map(|b| b.number).collect::<Vec<_>>(), [2], "{view:?}");
        assert_eq!(s.key.iter().map(|b| b.number).collect::<Vec<_>>(), [2], "{view:?}: the key leaves it out too");
    }
}

/// The room a line of text takes, turned headings aside.
fn room(faces: &mermarch_render::Faces, t: &mermarch_layout::Text) -> Option<mermarch_layout::Rect> {
    let w = mermarch_layout::Fonts::width(faces, t.style, &t.text);
    let x = match t.anchor {
        mermarch_layout::Anchor::Start => t.x,
        mermarch_layout::Anchor::Middle => t.x - w / 2.0,
        mermarch_layout::Anchor::End => t.x - w,
    };
    (t.turn == 0.0).then_some(mermarch_layout::Rect { x, y: t.y - 9.0, w, h: 11.0 })
}

#[test]
fn a_question_mark_is_clear_of_every_name() {
    let mut src = String::from("a = source \"Orders and returns from the shop\" { status unconfirmed }\nb = source \"Web\" { status unconfirmed }\n");
    for i in 0..9 {
        let _ = writeln!(src, "r{i} = report \"Weekly report number {i}\" {{ status unconfirmed }}\nc -[data]-> r{i}");
    }
    src += "c = dataset \"Sales\" { status unconfirmed }\na -[data]-> c\nb -[data]-> c\n";
    // Fewer columns have level headings.
    let few = src.lines().filter(|l| !["r3", "r4", "r5", "r6", "r7", "r8"].iter().any(|r| l.contains(r))).collect::<Vec<_>>().join("\n");
    for (view, src) in [("transit", &src), ("matrix", &src), ("matrix", &few)] {
        let s = lay(&format!("view {view}\n{src}"));
        let faces = mermarch_render::Faces::default();
        let mut names: Vec<_> = s.boxes.iter().flat_map(|b| &b.texts).filter_map(|t| room(&faces, t)).collect();
        names.extend(s.ground.iter().filter_map(|g| if let Ground::Title { text, .. } = g { room(&faces, text) } else { None }));
        let marks: Vec<Point> = s.boxes.iter().filter_map(|b| b.doubt).collect();
        assert_eq!(marks.len(), s.boxes.len());
        for (i, p) in marks.iter().enumerate() {
            let hit = names.iter().find(|r| p.x + 7.5 > r.x && p.x - 7.5 < r.right() && p.y + 7.5 > r.y && p.y - 7.5 < r.bottom());
            assert!(hit.is_none(), "{view}: {p:?} is over {hit:?}");
            assert!(p.x > 7.5 && p.y > 7.5 && p.x < s.width - 7.5 && p.y < s.height - 7.5, "{view}: {p:?} is off the page");
            assert!(marks[..i].iter().all(|q| (p.x - q.x).hypot(p.y - q.y) > 15.0), "{view}: {p:?} touches another");
            if view == "transit" {
                let on = s
                    .routes
                    .iter()
                    .flat_map(|r| r.points.windows(2))
                    .any(|w| w[0].y == w[1].y && (w[0].y - p.y).abs() < 11.0 && w[0].x.min(w[1].x) < p.x && p.x < w[0].x.max(w[1].x));
                assert!(!on, "{p:?} is on a line");
            }
        }
    }
}

#[test]
fn tables_that_are_not_joined_fill_a_page() {
    let mut src = String::from("view entities\n");
    for g in 0..14 {
        for t in 0..=g % 3 {
            let _ = writeln!(src, "d{g}_{t} = dataset \"Table {g} {t}\" {{ grain id{g}_{t}\nid{g}_{t}: string key");
            if t > 0 {
                let _ = writeln!(src, "id{g}_{}: string", t - 1);
            }
            src += "}\n";
        }
    }
    let s = lay(&src);
    assert_eq!((s.boxes.len(), s.routes.len()), (27, 13));
    assert!((0.5..1.1).contains(&(s.width / s.height)), "{} by {}", s.width, s.height);
    for (i, a) in s.boxes.iter().enumerate() {
        assert!(
            s.boxes[..i]
                .iter()
                .all(|b| a.rect.right() + 15.0 < b.rect.x || b.rect.right() + 15.0 < a.rect.x || a.rect.bottom() + 15.0 < b.rect.y || b.rect.bottom() + 15.0 < a.rect.y)
        );
    }
    for r in &s.routes {
        let of = |id: &str| s.boxes.iter().find(|b| b.id == id).unwrap().rect;
        for (p, b) in [(r.points[0], of(&r.from)), (r.points[r.points.len() - 1], of(&r.to))] {
            assert!(p.x > b.x - 0.5 && p.x < b.right() + 0.5 && p.y > b.y - 0.5 && p.y < b.bottom() + 0.5, "{p:?} left {b:?}");
        }
    }
    assert_eq!(format!("{s:?}"), format!("{:?}", lay(&src)));
}

#[test]
fn short_cards_beside_a_tall_one_are_centred() {
    let s = lay("a = app \"Short\"\nb = app \"A much longer title that wraps on to several lines\" \"With some detail as well, enough to wrap again and again\"\na -> b\n");
    let [a, b] = [&s.boxes[0], &s.boxes[1]];
    assert!(a.rect.h == b.rect.h && a.rect.h > 80.0);
    let i = a.icon.as_ref().unwrap();
    let middle = a.rect.y + a.rect.h / 2.0;
    assert!((i.y + i.size / 2.0 - middle).abs() < 1.0 && (a.texts[0].y - 4.5 - middle).abs() < 1.5);
    assert!((b.icon.as_ref().unwrap().y - b.rect.y - 12.0).abs() < 0.01, "the icon goes with the first line");
}
