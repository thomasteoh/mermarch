//! A legend goes where it's asked for, and a standalone drawing keeps its words
//! and its shape, whatever the view.

use mermarch_core::kinds::{LegendAt, View};
use mermarch_core::{Compiled, Theme, compile};
use mermarch_layout::{Page, Point, Rect, Scene, Sides, Text};
use mermarch_render::pixels::{Png, png};
use mermarch_render::{Drawing, NoIcons, Options, draw};

fn example(p: &str) -> Option<String> {
    std::fs::read_to_string(format!("{}/../../../examples/{p}", env!("CARGO_MANIFEST_DIR"))).ok()
}

fn read(src: &str) -> Compiled {
    let c = compile("t.mermarch", src, &example);
    assert!(!c.failed(), "{:?}\n{src}", c.problems);
    c
}

fn drawn(c: &Compiled, page: Option<Page>) -> Drawing {
    let t = Theme::default();
    draw(c, &Options { page, ..Options::new(&t, &NoIcons) }).unwrap()
}

/// Every example in several views, which between them have each part a scene
/// can hold.
fn cases() -> Vec<(String, Compiled)> {
    let mut out = vec![];
    for f in ["company", "network", "platform", "rich", "styles", "governed", "meaning", "request"] {
        let mut c = read(&example(&format!("{f}.mermarch")).unwrap_or_else(|| panic!("{f}")));
        for view in [None, Some(View::Layers), Some(View::Map), Some(View::Matrix), Some(View::Transit), Some(View::Entities)] {
            c.model.ask.view = view;
            if drawn(&c, None).scene.boxes.is_empty() {
                continue; // this view has nothing to show
            }
            out.push((format!("{f} {view:?}"), Compiled { model: c.model.clone(), problems: vec![] }));
        }
    }
    out
}

fn inside(s: &Scene, name: &str) {
    let page = Rect { x: -0.5, y: -0.5, w: s.width + 1.0, h: s.height + 1.0 };
    let point =
        |p: &Point, what: &str| assert!(p.x >= page.x && p.x <= page.right() && p.y >= page.y && p.y <= page.bottom(), "{name}: {what} at {p:?} in {} by {}", s.width, s.height);
    let text = |t: &Text| point(&Point { x: t.x, y: t.y }, &t.text);
    for b in &s.boxes {
        assert!(page.holds(&b.rect), "{name}: {} at {:?}", b.id, b.rect);
        b.texts.iter().for_each(text);
    }
    s.routes.iter().flat_map(|r| &r.points).for_each(|p| point(p, "a line"));
    s.samples.iter().map(|k| &k.text).chain(s.swatches.iter().map(|k| &k.text)).for_each(text);
    s.key.iter().flat_map(|k| &k.texts).chain(s.sources.iter().flat_map(|k| &k.texts)).chain(s.page.iter().flat_map(|p| &p.texts)).for_each(text);
}

/// What the drawing looks like from its first box, so a move doesn't count.
fn shape(s: &Scene) -> Vec<(i64, i64)> {
    let from = s.boxes[0].rect;
    let at = |x: f64, y: f64| (((x - from.x) * 100.0).round() as i64, ((y - from.y) * 100.0).round() as i64);
    let marks = s
        .routes
        .iter()
        .flat_map(|r| r.points.iter().chain(r.marks.iter().map(|m| &m.0)).chain(&r.doubt).map(|p| at(p.x, p.y)).chain(r.hops.iter().map(|h| (at(h.from, 0.0).0, 0))));
    s.boxes.iter().map(|b| at(b.rect.x, b.rect.y)).chain(marks).collect()
}

#[test]
fn a_legend_goes_where_its_asked_for() {
    let mut seen = 0;
    for (name, mut c) in cases() {
        let plain = drawn(&c, None).scene;
        let count = plain.samples.len() + plain.swatches.len();
        for side in [LegendAt::Top, LegendAt::Left, LegendAt::Right, LegendAt::None] {
            let name = format!("{name} {side:?}");
            c.model.ask.legend = Some(side);
            let s = drawn(&c, None).scene;
            inside(&s, &name);
            assert_eq!(shape(&s), shape(&plain), "{name}: the drawing changed");
            let spots: Vec<Point> = s.samples.iter().map(|k| k.at).chain(s.swatches.iter().map(|k| k.at)).collect();
            assert_eq!(spots.len(), if side == LegendAt::None { 0 } else { count }, "{name}");
            if count == 0 {
                continue;
            }
            seen += 1;
            let (left, right) = s.boxes.iter().fold((f64::MAX, 0.0f64), |a, b| (a.0.min(b.rect.x), a.1.max(b.rect.right())));
            let top = s.boxes.iter().fold(f64::MAX, |a, b| a.min(b.rect.y));
            assert!(
                spots.iter().all(|p| match side {
                    LegendAt::Left => p.x < left,
                    LegendAt::Right => p.x > right,
                    _ => p.y < top,
                }),
                "{name}"
            );
            if side == LegendAt::None {
                assert!(s.height < plain.height && s.width <= plain.width, "{name}: the gap is still there");
            }
        }
    }
    assert!(seen > 60, "{seen}");
}

const HEAD: &str =
    "title \"How an order is paid for\"\ncaption \"Card details never reach the shop, because each payment goes straight to the gateway.\"\nfooter \"Data team\", \"Version 3\"\n";

#[test]
fn a_page_has_its_shape_and_its_words() {
    let sides = |wide, high, edge, turns| Some(Sides { wide, high, edge, turns });
    for (name, mut c) in cases() {
        c.model.ask.title = "How an order is paid for".into();
        c.model.ask.caption = "Card details never reach the shop.".into();
        c.model.ask.footer = vec!["Data team".into(), "Version 3".into()];
        for s in [None, sides(1600.0, 900.0, 0.0, false), sides(210.0, 297.0, 10.0, true), sides(30.0, 2000.0, 0.0, false)] {
            let page = Page { words: true, border: true, margin: 24.0, sides: s };
            let d = drawn(&c, Some(page)).scene;
            inside(&d, &name);
            let p = d.page.as_ref().unwrap();
            let words: Vec<&str> = p.texts.iter().map(|t| t.text.as_str()).collect();
            assert!(words.join(" ").contains("How an order is paid for") && words.join(" ").contains("Data team \u{b7} Version 3"), "{name}: {words:?}");
            let border = p.border.unwrap();
            assert!(d.boxes.iter().all(|b| border.holds(&b.rect)), "{name}");
            // The title is above everything, and the rest is below.
            let (top, bottom) = d.boxes.iter().fold((f64::MAX, 0.0f64), |a, b| (a.0.min(b.rect.y), a.1.max(b.rect.bottom())));
            assert!(p.texts.iter().all(|t| t.y < top || t.y > bottom), "{name}");
            if let Some(s) = s {
                let (a, b) = (d.width / d.height, s.wide / s.high);
                assert!((a / b - 1.0).abs() < 1e-9 || s.turns && (a * b - 1.0).abs() < 1e-9, "{name}: {a} is not {b}");
            }
        }
    }
}

/// With an exact size, the direction is the one that fills it best.
#[test]
fn a_drawing_turns_to_suit_its_page() {
    let c = read(&format!("{HEAD}a -> b -> c -> d -> e"));
    let of = |wide, high| {
        let s = drawn(&c, Some(Page { words: true, border: true, margin: 24.0, sides: Some(Sides { wide, high, edge: 0.0, turns: false }) })).scene;
        s.boxes[4].rect.x > s.boxes[0].rect.right()
    };
    assert_eq!((of(1600.0, 500.0), of(900.0, 1600.0)), (true, false));
}

#[test]
fn words_are_drawn_only_when_it_stands_alone() {
    let c = read(&format!("{HEAD}a -> b"));
    let d = drawn(&c, None);
    assert!(d.scene.page.is_none() && !d.svg.contains("never reach") && !d.svg.contains("Version 3"));
    let bare = drawn(&read("a -> b"), None);
    assert_eq!(d.svg.replace("How an order is paid for", "Diagram"), bare.svg, "they changed an embedded drawing");
    // None of it is needed.
    let d = drawn(&read("a -> b"), Some(Page { words: true, border: false, margin: 24.0, sides: None })).scene;
    assert!(d.page.unwrap().texts.is_empty() && d.width == bare.scene.width + 48.0 && d.height == bare.scene.height + 48.0);
}

/// Drawn on any colour, a see-through PNG looks like one with that paper.
#[test]
fn a_clear_png_shows_what_is_behind_it() {
    let c = read("a = app \"A\"");
    let png = |t: &Theme| {
        let svg = draw(&c, &Options::new(t, &NoIcons)).unwrap().svg;
        let file = png(&svg, &Png { zoom: 1.0, clear: t.clear, ..Png::default() }).unwrap();
        let mut r = png::Decoder::new(std::io::Cursor::new(&file)).read_info().unwrap();
        let mut px = vec![0; r.output_buffer_size().unwrap()];
        let i = r.next_frame(&mut px).unwrap();
        (px, i.color_type)
    };
    let (solid, kind) = png(&Theme::default());
    assert_eq!(kind, png::ColorType::Rgb);
    let (clear, kind) = png(&Theme { clear: true, ..Theme::default() });
    assert_eq!((kind, &clear[..4]), (png::ColorType::Rgba, &[0u8, 0, 0, 0][..]));
    assert!(clear.as_chunks::<4>().0.iter().any(|p| p[3] == 255), "the card is solid");
    for (p, q) in clear.as_chunks::<4>().0.iter().zip(solid.as_chunks::<3>().0) {
        for i in 0..3 {
            let on_white = p[i] as f64 * p[3] as f64 / 255.0 + 255.0 - p[3] as f64;
            assert!((on_white - q[i] as f64).abs() <= 3.0, "{p:?} {q:?}");
        }
    }
}
