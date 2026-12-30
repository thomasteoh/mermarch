//! Draws every look, shape, texture and status, from scenes made by hand. Set
//! `DRAW_TO` to a folder to keep the drawings and look at them.

use mermarch_core::kinds::*;
use mermarch_core::theme::{Paint, Stroke, Theme, Tint};
use mermarch_core::{Run, compile};
use mermarch_layout::*;
use mermarch_render::{Faces, Icons, NoIcons, Options, Picture, Setup, draw, mermaid, svg};

type Boxed = mermarch_layout::Box;

fn text(style: Style, ink: Ink, anchor: Anchor, x: f64, y: f64, s: &str) -> Text {
    Text { style, ink, anchor, x, y, turn: 0.0, text: s.into(), runs: vec![] }
}

fn paint(t: &Theme) -> Paint {
    Paint { fill: t.card.clone(), border: t.border.clone(), ink: t.ink.clone(), muted: t.muted.clone(), accent: t.glyph.clone(), glyph: t.glyph.clone(), ..Paint::default() }
}

fn card(id: &str, x: f64, y: f64, words: &str, paint: Paint) -> Boxed {
    let rect = Rect { x, y, w: 160.0, h: 56.0 };
    let texts = vec![text(Style::Title, Ink::Ink, Anchor::Start, x + 46.0, y + 25.0, words), text(Style::Text, Ink::Muted, Anchor::Start, x + 46.0, y + 41.0, "Orders service")];
    Boxed {
        id: id.into(),
        rect,
        container: false,
        depth: 0,
        planned: false,
        unconfirmed: false,
        faint: false,
        doubt: None,
        paint,
        hex: None,
        stop: None,
        region: None,
        root: false,
        tone: None,
        icon: Some(Icon { x: x + 12.0, y: y + 16.0, size: 24.0, wide: 24.0, glyph: "window".into(), vendor: String::new() }),
        picture: None,
        rule: None,
        patches: vec![],
        texts,
        tip: String::new(),
    }
}

fn group(id: &str, rect: Rect, depth: usize, paint: Paint) -> Boxed {
    let mut b = card(id, rect.x, rect.y, id, paint);
    (b.rect, b.container, b.depth, b.icon) = (rect, true, depth, None);
    b.texts = vec![text(Style::Head, Ink::Ink, Anchor::Start, rect.x + 16.0, rect.y + 24.5, id)];
    b.patches = vec![Rect { x: rect.x + 12.0, y: rect.y + 11.0, w: 70.0, h: 18.0 }];
    b
}

fn route(line: Line, points: &[(f64, f64)]) -> Route {
    Route {
        from: "a".into(),
        to: "b".into(),
        line,
        head: line.head(),
        tail: End::None,
        both: false,
        weight: 0,
        share: 0.0,
        status: None,
        points: points.iter().map(|&(x, y)| Point { x, y }).collect(),
        curved: false,
        mark: None,
        track: None,
        hops: vec![],
        marks: vec![],
        faint: false,
        doubt: None,
        tag: None,
        tip: String::new(),
    }
}

fn scene(width: f64, height: f64) -> Scene {
    Scene {
        format: SCENE_FORMAT,
        title: "Looks".into(),
        description: String::new(),
        width,
        height,
        logo: None,
        ground: vec![],
        boxes: vec![],
        routes: vec![],
        key_rule: None,
        key_sides: None,
        page: None,
        bare: width,
        key: vec![],
        samples: vec![],
        swatches: vec![],
        sources: vec![],
        steps: vec![],
        warnings: vec![],
    }
}

fn themes() -> Vec<(&'static str, Theme)> {
    let stroke = |colour: &str, width, dash| Stroke { colour: colour.into(), width, dash };
    let print = Theme {
        ink: "#000000".into(),
        muted: "#404040".into(),
        border: "#707070".into(),
        surfaces: ["#F5F5F5".into(), "#EAEAEA".into()],
        glyph: "#000000".into(),
        radius: 2.0,
        lines: [stroke("#000000", 1.2, Dash::Solid), stroke("#000000", 2.4, Dash::Solid), stroke("#000000", 1.5, Dash::Dashed), stroke("#404040", 1.5, Dash::Dotted)],
        ..Theme::default()
    };
    let blue = Theme {
        paper: "#0B2E59".into(),
        ink: "#FFFFFF".into(),
        muted: "#C3DBF2".into(),
        border: "#5E8BB8".into(),
        card: "#0F3868".into(),
        surfaces: ["#0E3563".into(), "#133F72".into()],
        glyph: "#A8D4FF".into(),
        badge: "#FFFFFF".into(),
        on_badge: "#000000".into(),
        radius: 0.0,
        lines: [stroke("#FFFFFF", 1.5, Dash::Solid), stroke("#8CC8FF", 3.2, Dash::Long), stroke("#FFD37A", 1.5, Dash::Dashed), stroke("#B4CBE2", 1.5, Dash::Dotted)],
        regions: vec![Tint { fill: "#1B4A80".into(), ink: "#A8D4FF".into() }, Tint { fill: "#4A4430".into(), ink: "#FFD37A".into() }],
        ..Theme::default()
    };
    vec![("clean", Theme::default()), ("print", print), ("blueprint", blue)]
}

/// What `dress` does for each look.
fn look(t: &Theme, l: Look) -> Paint {
    let mut p = Paint { look: l, ..paint(t) };
    match l {
        Look::Solid => (p.fill, p.border, p.ink, p.muted, p.glyph) = ("#0A5C8F".into(), "#0A5C8F".into(), "#FFFFFF".into(), "#FFFFFF".into(), "#FFFFFF".into()),
        Look::Outline | Look::Plain => (p.fill, p.border) = (String::new(), p.accent.clone()),
        _ => {}
    }
    p
}

const LOOKS: [Look; 7] = [Look::Card, Look::Bar, Look::Solid, Look::Outline, Look::Plain, Look::Tile, Look::Icon];
const SHAPES: [Shape; 5] = [Shape::Box, Shape::Round, Shape::Cylinder, Shape::Cut, Shape::Fold];

fn gallery(t: &Theme) -> Scene {
    let mut s = scene(1080.0, 900.0);
    let at = |c: usize, r: usize| (16.0 + c as f64 * 176.0, 16.0 + r as f64 * 72.0);
    for (r, shape) in SHAPES.into_iter().enumerate() {
        for (c, l) in LOOKS.into_iter().enumerate() {
            let (x, y) = at(c, r);
            let mut b = card(&format!("{}.{}", shape.word(), l.word()), x, y, &format!("{} {}", shape.word(), l.word()), Paint { shape, ..look(t, l) });
            b.tone = (c < 2).then_some((Tone::Gold, Point { x: b.rect.right() - if shape == Shape::Fold { 20.0 } else { 12.0 }, y: y + 12.0 }));
            s.boxes.push(b);
        }
    }
    let mark = |p: &Paint| if p.fill == "#0A5C8F" { "#2F76A3" } else { "#D5E4EE" };
    for (c, texture) in [Texture::Hatch, Texture::Crosshatch, Texture::Dots, Texture::Lines].into_iter().enumerate() {
        for (r, l) in [Look::Card, Look::Solid].into_iter().enumerate() {
            let (x, y) = at(c, 5 + r);
            let mut p = Paint { texture, shape: SHAPES[c + r], ..look(t, l) };
            p.mark = mark(&p).into();
            s.boxes.push(card(&format!("t{c}{r}"), x, y, texture.word(), p));
        }
    }
    for (r, opacity) in [0.2, 0.6].into_iter().enumerate() {
        let (x, y) = at(4, 5 + r);
        s.boxes.push(card(&format!("o{r}"), x, y, &format!("opacity {opacity}"), Paint { opacity, fill: "#F2B200".into(), ..paint(t) }));
    }
    for (c, dash) in [Dash::Solid, Dash::Dashed, Dash::Dotted, Dash::Long].into_iter().enumerate() {
        let (x, y) = at(c, 7);
        s.boxes.push(card(dash.word(), x, y, dash.word(), Paint { dash, ..look(t, Look::Outline) }));
    }
    let (x, y) = at(4, 7);
    s.boxes.push(Boxed { planned: true, ..card("planned", x, y, "planned", paint(t)) });
    let (x, y) = at(5, 7);
    s.boxes.push(Boxed { root: true, ..card("root", x, y, "focus", paint(t)) });
    for (c, shape) in SHAPES.into_iter().enumerate() {
        let (x, y) = at(c, 8);
        let b = card(&format!("u{c}"), x, y, "unconfirmed", Paint { shape, ..paint(t) });
        s.boxes.push(Boxed { unconfirmed: true, doubt: Some(Point { x: b.rect.right() - 14.0, y: b.rect.bottom() - 3.0 }), ..b });
    }
    // One inside another, each see-through, with a label's patch on both.
    let wash = Paint { fill: "#2E8555".into(), opacity: 0.25, texture: Texture::Hatch, mark: "#A9CDB9".into(), ..paint(t) };
    s.boxes.push(group("Outer", Rect { x: 16.0, y: 670.0, w: 520.0, h: 200.0 }, 0, wash.clone()));
    s.boxes.push(group("Inner", Rect { x: 40.0, y: 720.0, w: 470.0, h: 130.0 }, 1, Paint { texture: Texture::None, ..wash }));
    s.boxes.push(group("Plain", Rect { x: 560.0, y: 670.0, w: 500.0, h: 200.0 }, 0, Paint { fill: String::new(), dash: Dash::Long, ..paint(t) }));
    let mut tagged = route(Line::Data, &[(60.0, 800.0), (490.0, 800.0)]);
    tagged.tag = Some(Tag {
        rect: Rect { x: 230.0, y: 790.0, w: 90.0, h: 20.0 },
        on: Some(1),
        text: text(Style::Small, Ink::Ink, Anchor::Middle, 275.0, 804.0, "on its patch"),
        number: None,
    });
    s.routes.push(tagged);
    s
}

fn lines(t: &Theme) -> Scene {
    let mut s = scene(700.0, 420.0);
    for (i, l) in Line::ALL.into_iter().enumerate() {
        for (j, status) in [None, Some(Status::Planned), Some(Status::Unconfirmed)].into_iter().enumerate() {
            let (x, y) = (20.0 + j as f64 * 225.0, 20.0 + i as f64 * 36.0);
            let mut r = route(l, &[(x, y), (x + 200.0, y)]);
            r.status = status;
            r.doubt = (j == 2).then_some(Point { x: x + 100.0, y });
            s.routes.push(r);
        }
    }
    for (i, head) in [End::Arrow, End::Open, End::Hollow, End::Diamond, End::Circle, End::Bar, End::Many].into_iter().enumerate() {
        let x = 30.0 + i as f64 * 95.0;
        let mut r = route(Line::Request, &[(x, 180.0), (x + 40.0, 180.0), (x + 40.0, 230.0), (x + 70.0, 230.0)]);
        (r.head, r.tail, r.weight) = (head, head, (i % 6) as u8);
        s.routes.push(r);
    }
    for (i, share) in [0.01, 0.25, 1.0].into_iter().enumerate() {
        let y = 300.0 - i as f64 * 20.0;
        s.routes.push(Route {
            share,
            curved: true,
            marks: vec![(Point { x: 165.0, y: y + 30.0 }, 0.0)],
            status: (i == 2).then_some(Status::Unconfirmed),
            ..route(Line::Data, &[(20.0, y), (165.0, y + 60.0), (310.0, y)])
        });
    }
    let mut over = route(Line::Request, &[(400.0, 300.0), (640.0, 300.0)]);
    over.hops = vec![Hop { segment: 0, from: 450.0, to: 460.0 }, Hop { segment: 0, from: 540.0, to: 540.0 }];
    s.routes.push(over);
    for (x, l) in [(450.0, Line::Data), (460.0, Line::Access), (540.0, Line::Data)] {
        s.routes.push(route(l, &[(x, 260.0), (x, 340.0)]));
    }
    s.routes.push(Route { from: "x\"<y>".into(), both: true, tail: End::Arrow, ..route(Line::Request, &[(400.0, 370.0), (640.0, 370.0)]) });
    s.samples = vec![
        Sample {
            at: Point { x: 4.0, y: 400.0 },
            line: Line::Data,
            part: Part::Whole,
            share: 0.0,
            status: None,
            text: text(Style::Small, Ink::Muted, Anchor::Start, 40.0, 404.0, "Data"),
        },
        Sample {
            at: Point { x: 100.0, y: 400.0 },
            line: Line::Request,
            part: Part::Whole,
            share: 0.0,
            status: Some(Status::Unconfirmed),
            text: text(Style::Small, Ink::Muted, Anchor::Start, 136.0, 404.0, "Not confirmed"),
        },
    ];
    for (i, l) in LOOKS.into_iter().enumerate() {
        let mut p = Paint { shape: if i == 5 { Shape::Cylinder } else { Shape::Box }, texture: if i == 0 { Texture::Dots } else { Texture::None }, ..look(t, l) };
        p.mark = "#9FB9C9".into();
        let x = 250.0 + i as f64 * 75.0;
        s.swatches.push(Swatch { at: Point { x, y: 393.0 }, paint: p, text: text(Style::Small, Ink::Muted, Anchor::Start, x + 28.0, 403.0, l.word()) });
    }
    s
}

fn map(_: &Theme) -> Scene {
    let mut s = scene(560.0, 420.0);
    for (i, layer) in ["business", "data"].into_iter().enumerate() {
        let y = 60.0 + i as f64 * 160.0;
        let texts = vec![text(Style::Head, Ink::Ink, Anchor::Start, 16.0, y + 13.0, layer), text(Style::Small, Ink::Muted, Anchor::Start, 16.0, y + 30.0, "What it asks")];
        s.ground.push(Ground::Band { rect: Rect { x: 0.0, y, w: 560.0, h: 160.0 }, layer: layer.into(), texts });
    }
    s.ground.push(Ground::Title { text: text(Style::Head, Ink::Ink, Anchor::Start, 220.0, 26.0, "Finance"), region: Some(1) });
    let r = 60.0;
    let side = r * 0.866;
    let mut coast = vec![];
    for (i, c) in [Point { x: 220.0, y: 130.0 }, Point { x: 220.0 + 2.0 * side, y: 130.0 }, Point { x: 220.0 + side, y: 220.0 }].into_iter().enumerate() {
        let mut b = card(&format!("h{i}"), c.x - side, c.y - r, "", paint(&Theme::default()));
        b.rect = Rect { x: c.x - side, y: c.y - r, w: 2.0 * side, h: 2.0 * r };
        (b.hex, b.region, b.icon) = (Some(r), Some(1), None);
        b.texts = vec![text(Style::Small, Ink::Ink, Anchor::Middle, c.x, c.y, ["Ledger & co", "Invoices", "Payroll"][i])];
        b.planned = i == 1;
        b.doubt = (i == 2).then_some(Point { x: c.x + 14.0, y: c.y + 14.0 });
        s.boxes.push(b);
        coast.push([Point { x: c.x - side, y: c.y - r / 2.0 }, Point { x: c.x - side, y: c.y + r / 2.0 }]);
    }
    s.ground.push(Ground::Region { index: 1, name: "Finance".into(), radius: r, cells: vec![], coast });
    s.routes.push(Route { curved: true, marks: vec![(Point { x: 272.0, y: 129.0 }, 0.0)], ..route(Line::Data, &[(228.0, 143.0), (272.0, 115.0), (316.0, 143.0)]) });
    s
}

fn board(_: &Theme) -> Scene {
    let mut s = scene(640.0, 300.0);
    s.ground.push(Ground::Band {
        rect: Rect { x: 0.0, y: 8.0, w: 640.0, h: 120.0 },
        layer: String::new(),
        texts: vec![text(Style::Head, Ink::Ink, Anchor::Start, 12.0, 26.0, "Panel")],
    });
    s.ground.push(Ground::Band {
        rect: Rect { x: 0.0, y: 140.0, w: 640.0, h: 120.0 },
        layer: "governance".into(),
        texts: vec![text(Style::Head, Ink::Ink, Anchor::Start, 12.0, 158.0, "Governance")],
    });
    s.ground.push(Ground::Title { text: text(Style::Small, Ink::Muted, Anchor::Middle, 300.0, 22.0, "Column"), region: None });
    s
}

fn run(text: &str) -> Run {
    Run { text: text.into(), ..Run::default() }
}

fn rich(t: &Theme) -> Scene {
    let mut s = scene(420.0, 200.0);
    let mut b = card("rich", 16.0, 16.0, "Title", paint(t));
    b.rect.w = 380.0;
    b.rect.h = 90.0;
    b.texts[0].runs = vec![run("Results in m"), Run { raise: 1, ..run("3") }, run(" and "), Run { italic: true, ..run("italic α") }];
    b.texts[1].runs = vec![
        Run { bold: true, ..run("bold") },
        run(" plain "),
        Run { code: true, ..run("store_id") },
        run(" y"),
        Run { raise: -1, ..run("t−1") },
        run(" & done"),
        Run { cite: Some("policy".into()), ..run("a") },
        Run { cite: Some("bad".into()), ..run("b") },
        run(" end"),
    ];
    s.boxes.push(b);
    let line = |y, a, b: &str| {
        vec![
            text(Style::Small, Ink::Ink, Anchor::Start, 4.0, y, a),
            text(Style::Small, Ink::Muted, Anchor::Start, 22.0, y, "Records policy, section 4"),
            text(Style::Small, Ink::Muted, Anchor::Start, 170.0, y, b),
        ]
    };
    s.sources = vec![
        Source { key: "policy".into(), link: "https://example.com/a?b=1&c=\"2\"".into(), texts: line(150.0, "a", "example.com/a") },
        Source { key: "bad".into(), link: "javascript:alert(1)".into(), texts: line(170.0, "b", "nowhere") },
    ];
    s
}

fn keep(name: &str, out: &str) {
    roxmltree::Document::parse(out).unwrap_or_else(|e| panic!("{name}: {e}"));
    #[cfg(feature = "pixels")]
    let (png, pdf) = (
        mermarch_render::pixels::png(out, &mermarch_render::pixels::Png { zoom: 2.0, ..Default::default() }).unwrap(),
        mermarch_render::pixels::pdf(out, &mermarch_render::pixels::Print { scale: 1.0, ..Default::default() }).unwrap(),
    );
    if let Some(d) = std::env::var_os("DRAW_TO").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{name}.svg")), out).unwrap();
        #[cfg(feature = "pixels")]
        {
            std::fs::write(d.join(format!("{name}.png")), png).unwrap();
            std::fs::write(d.join(format!("{name}.pdf")), pdf).unwrap();
        }
    }
}

fn drawn(s: &Scene, t: &Theme) -> String {
    let d = svg(s, &Setup::new(t, &Faces::new(t), &NoIcons));
    assert!(d.missing.is_empty(), "{:?}", d.missing);
    d.svg
}

#[test]
fn everything_draws_in_every_theme() {
    for (name, t) in themes() {
        for (what, make) in [("gallery", gallery as fn(&Theme) -> Scene), ("lines", lines), ("map", map), ("board", board), ("rich", rich)] {
            keep(&format!("{what}-{name}"), &drawn(&make(&t), &t));
        }
    }
}

#[test]
fn only_web_addresses_become_links() {
    let t = Theme::default();
    let out = drawn(&rich(&t), &t);
    assert_eq!(out.matches("<a ").count(), 2, "one over the letter and one in the list");
    assert!(!out.contains("javascript") && out.contains("&quot;2&quot;"));
    #[cfg(feature = "pixels")]
    {
        let pdf = mermarch_render::pixels::pdf(&out, &mermarch_render::pixels::Print { scale: 1.0, ..Default::default() }).unwrap();
        assert_eq!(pdf.windows(7).filter(|w| w == b"/URI(ht").count(), 2);
    }
}

#[test]
fn drawings_can_share_a_page() {
    let t = Theme::default();
    let f = Faces::new(&t);
    let s = lines(&t);
    let out = svg(&s, &Setup { prefix: "v1-", page: true, fonts: false, ..Setup::new(&t, &f, &NoIcons) });
    let doc = roxmltree::Document::parse(&out.svg).unwrap();
    assert!(doc.descendants().filter_map(|n| n.attribute("id")).all(|i| i.starts_with("v1-")));
    assert_eq!(out.svg.matches("url(#").count(), out.svg.matches("url(#v1-").count());
    assert!(!out.svg.contains("<style") && !out.svg.contains("Not confirmed"));
    assert!(out.svg.contains(r#"data-way="both""#));
    let hops = doc.descendants().find_map(|n| n.attribute("data-d")).unwrap();
    assert!(hops.contains("{Access,Data:L445 300A5") && hops.contains("{Data:L535 300A5"), "{hops}");
    // Without the marks it's the same line.
    let plain: String = hops.split('{').enumerate().map(|(i, p)| if i == 0 { p.into() } else { p.split_once(':').unwrap().1.replace('}', "") }).collect();
    assert!(out.svg.contains(&format!(r#" d="{plain}""#)));
    assert_eq!(out.height, 382.0);
}

struct Pack;
impl Icons for Pack {
    fn picture(&self, name: &str) -> Option<Picture> {
        let wide = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20" onload="x()"><defs><linearGradient id="a"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="60" height="20" fill="url(#a)"/><script>x()</script></svg>"##;
        let (media, data) = match name {
            "acme/wide" => ("image/svg+xml", wide.into()),
            "./dot.png" => ("image/png", png(30, 10)),
            "./huge.png" => ("image/png", png(9000, 9000)),
            "./cut.png" => ("image/png", png(30, 10)[..60].into()),
            _ => return None,
        };
        Some(Picture { media: media.into(), data })
    }
    fn has_pack(&self, pack: &str) -> bool {
        pack == "acme"
    }
}

/// 24 by 8 pixels.
const JPEG: &str = "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAYEBQYFBAYGBQYHBwYIChAKCgkJChQODwwQFxQYGBcUFhYaHSUfGhsjHBYWICwgIyYnKSopGR8tMC0oMCUoKSj/2wBDAQcHBwoIChMKChMoGhYaKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCj/wAARCAAIABgDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwDgKKKK+eP2EKKKKAP/2Q==";

/// A real one, or only its header when it's far too large.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let mut e = e.write_header().unwrap();
    if w * h < 1_000_000 {
        e.write_image_data(&vec![200; (w * h * 3) as usize]).unwrap();
    }
    e.finish().ok();
    out
}

#[test]
fn pictures_are_checked_and_shared() {
    let t = Theme::default();
    let mut s = scene(400.0, 300.0);
    for (i, vendor) in ["acme/wide", "acme/wide", "./dot.png", "./huge.png", "acme/none"].into_iter().enumerate() {
        let mut b = card(&format!("p{i}"), 16.0, 8.0 + i as f64 * 58.0, vendor, paint(&t));
        b.icon.as_mut().unwrap().vendor = vendor.into();
        s.boxes.push(b);
    }
    let d = svg(&s, &Setup::new(&t, &Faces::new(&t), &Pack));
    keep("pictures", &d.svg);
    assert_eq!((d.svg.matches("<image ").count(), d.svg.matches("<use ").count()), (2, 3));
    let said: Vec<String> = d.missing.iter().map(ToString::to_string).collect();
    assert!(said.len() == 2 && said[0].contains("./huge.png") && said[0].contains("9000 by 9000") && said[1].contains("acme/none"), "{said:?}");
}

#[test]
#[cfg(feature = "pixels")]
fn every_format_draws() {
    use base64::{Engine, prelude::BASE64_STANDARD};
    // Red, 24 by 8 pixels.
    let files = [
        ("image/png", "iVBORw0KGgoAAAANSUhEUgAAABgAAAAICAIAAABsw6g0AAAAGElEQVR4nGM8ISfHQA3ARBVTRg0aogYBAGRoARQ5Xy/yAAAAAElFTkSuQmCC"),
        ("image/jpeg", JPEG),
        ("image/webp", "UklGRh4AAABXRUJQVlA4TBEAAAAvF8ABAAdQjyLXo/+BiOh/AAA="),
    ];
    let t = Theme::default();
    for (media, data) in files {
        let find = |_: &str| Some(Picture { media: media.into(), data: BASE64_STANDARD.decode(data).unwrap() });
        let mut s = scene(200.0, 80.0);
        s.boxes.push(card("a", 16.0, 8.0, "Logo", paint(&t)));
        s.boxes[0].icon.as_mut().unwrap().vendor = "./logo".into();
        let d = svg(&s, &Setup::new(&t, &Faces::new(&t), &find));
        assert!(d.missing.is_empty());
        keep(&media.replace('/', "-"), &d.svg);
        let image =
            resvg::tiny_skia::Pixmap::decode_png(&mermarch_render::pixels::png(&d.svg, &mermarch_render::pixels::Png { zoom: 1.0, ..Default::default() }).unwrap()).unwrap();
        let red = |x, y| image.pixel(x, y).is_some_and(|p| p.red() > 180 && p.green() < 60);
        // It fills the 24 pixel slot across, and keeps its height at a third.
        assert!(red(30, 36) && red(50, 36) && !red(40, 28) && !red(40, 44), "{media}");
    }
}

#[test]
fn damage_shows_past_a_good_header() {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let hold = |media: &str, data: &[u8]| {
        let (media, data) = (media.to_string(), data.to_vec());
        let find = move |_: &str| Some(Picture { media: media.clone(), data: data.clone() });
        let c = compile("t.mermarch", "a = app \"A\" { icon \"acme/a\" }\n", &|_: &str| None);
        draw(&c, &Options::new(&Theme::default(), &find)).unwrap()
    };
    let good = png(300, 100);
    assert!(hold("image/png", &good).problems.is_empty());
    let mut bent = good.clone();
    let middle = bent.len() / 2;
    bent[middle] ^= 0x55;
    let jpeg =
        BASE64_STANDARD.decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAYEBQYFBAYGBQYHBwYIChAKCgkJChQODwwQFxQYGBcUFhYaHSUfGhsjHBYWICwgIyYnKSopGR8tMC0oMCUoKSj/wAALCAABAAEBAREA").unwrap();
    for (media, data) in [("image/png", &bent[..]), ("image/png", &good[..60]), ("image/jpeg", &jpeg), ("image/webp", b"RIFF\x1e\0\0\0WEBPVP8L\x11\0\0\0\x2f")] {
        let d = hold(media, data);
        assert!(d.problems.len() == 1 && d.problems[0].message.contains("it's damaged, so a neutral one"), "{media} {:?}", d.problems);
        assert!(!d.svg.contains("<image") && d.svg.contains("translate("));
    }
}

#[test]
fn no_picture_can_stop_a_drawing() {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let rounds: usize = std::env::var("ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(150);
    let webp = "UklGRh4AAABXRUJQVlA4TBEAAAAvF8ABAAdQjyLXo/+BiOh/AAA=";
    let files = [("image/png", png(24, 8)), ("image/jpeg", BASE64_STANDARD.decode(JPEG).unwrap()), ("image/webp", BASE64_STANDARD.decode(webp).unwrap())];
    let mut files: Vec<(String, Vec<u8>)> = files.into_iter().map(|(m, d)| (m.to_string(), d)).collect();
    // More of them, such as photographs, from a folder.
    for f in std::env::var("PHOTOS").ok().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let media = f.path().extension().map(|e| format!("image/{}", e.to_string_lossy().replace("jpg", "jpeg")));
        files.push((media.unwrap_or_default(), std::fs::read(f.path()).unwrap()));
    }
    let c = compile("t.mermarch", "a = app \"A\" { icon \"acme/a\" }\n", &|_: &str| None);
    let mut seed = 88_172_645_463_325_252u64;
    let mut below = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize % n
    };
    for (media, good) in files {
        for _ in 0..rounds {
            let mut data = good.clone();
            for _ in 0..1 + below(4) {
                let at = below(data.len());
                match below(3) {
                    0 => data[at] = below(256) as u8,
                    1 => data[at] = [0, 255, 127, 128][below(4)],
                    _ => data.truncate(at.max(1)),
                }
            }
            let find = |_: &str| Some(Picture { media: media.clone(), data: data.clone() });
            draw(&c, &Options::new(&Theme::default(), &find)).unwrap();
        }
    }
}

#[test]
fn pictures_need_words_and_a_place() {
    let said = |src: &str| compile("a/t.mermarch", src, &|_: &str| None).problems.iter().map(|p| (p.code, p.at.line)).collect::<Vec<_>>();
    assert_eq!(said("a = app \"A\" {\n  picture \"./a.png\"\n}\n"), [("W204", 2)]);
    assert_eq!(said("logo \"a.svg\"\na = app \"A\""), [("W204", 1)]);
    assert_eq!(said("a = app \"A\" { alt \"x\" }"), [("W204", 1)]);
    assert_eq!(said("a = app \"A\" { icon \"../../a.svg\" }"), [("W203", 1)]);
    assert_eq!(said("a = app \"A\" { logo \"a.svg\" }"), [("E213", 1)]);
    assert_eq!(said("a = app \"A\"\npicture \"a.svg\""), [("E213", 2)]);
    let c = compile("a/t.mermarch", "a = app \"A\" { picture \"../b/x.png\"; alt \"A\"; icon \"./i.svg\" }", &|_: &str| None);
    assert_eq!((c.model.elements[1].picture.as_ref().unwrap().0.as_str(), c.model.elements[1].icon.as_str()), ("./b/x.png", "./a/i.svg"));
}

/// A two part model with a logo, a wide icon and a picture.
const PICTURES: &str = "logo \"brand/wide.svg\"\nalt \"Acme\"\nr = app \"Rack\" { picture \"./dot.png\"; alt \"The front\" }\nk = app \"Kiosk\" { icon \"acme/wide\" }\np = app \"Plain\"\nr -> k\nk -> p { status planned }\n";

fn found(name: &str) -> Option<Picture> {
    Pack.picture(if name == "./brand/wide.svg" { "acme/wide" } else { name })
}

#[test]
fn pictures_get_room_and_keep_their_shape() {
    for view in ["flow", "layers", "board\ncolumns \"Now\", \"Next\""] {
        let c = compile("t.mermarch", &format!("{PICTURES}view {view}\n"), &|_: &str| None);
        let d = draw(&c, &Options::new(&Theme::default(), &found)).unwrap();
        keep(&format!("room-{}", &view[..4]), &d.svg);
        assert!(c.problems.is_empty() && d.problems.is_empty(), "{:?} {:?}", c.problems, d.problems);
        let logo = &d.scene.logo.as_ref().unwrap().rect;
        assert_eq!((logo.w, logo.h), (108.0, 36.0));
        assert!(d.scene.boxes.iter().all(|b| b.rect.y >= logo.bottom()));
        let of = |id: &str| d.scene.boxes.iter().find(|b| b.id == id).unwrap();
        let (rack, kiosk) = (of("r"), of("k"));
        let p = &rack.picture.as_ref().unwrap().rect;
        assert!((p.w / p.h - 3.0).abs() < 1e-9 && rack.rect.holds(p) && rack.texts.iter().all(|t| t.y > p.bottom() + 8.0));
        let i = kiosk.icon.as_ref().unwrap();
        assert!((i.wide / i.size - 3.0).abs() < 1e-9 && kiosk.texts[0].x > i.x + i.wide);
        assert!(d.svg.contains(r#"aria-label="The front""#) && d.scene.description.ends_with("Picture: Acme. Picture: The front"));
    }
}

#[test]
fn a_photo_is_shown_the_way_up_it_was_taken() {
    let e = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    use base64::{Engine, prelude::BASE64_STANDARD};
    let plain = BASE64_STANDARD.decode(JPEG).unwrap();
    let mut data = plain[..2].to_vec();
    data.extend([0xff, 0xe1]);
    data.extend((e.len() as u16 + 2).to_be_bytes());
    data.extend(e);
    data.extend(&plain[2..]);
    let c = compile("t.mermarch", "a = app \"A\" { picture \"./a.jpg\"; alt \"A\" }\n", &|_: &str| None);
    let find = |_: &str| Some(Picture { media: "image/jpeg".into(), data: data.clone() });
    let d = draw(&c, &Options::new(&Theme::default(), &find)).unwrap();
    assert!(d.problems.is_empty(), "{:?}", d.problems);
    let p = &d.scene.boxes[0].picture.as_ref().unwrap().rect;
    assert!((p.h / p.w - 3.0).abs() < 1e-9, "24 by 8 on its side is 8 by 24");
    assert!(d.svg.contains(r#"transform="matrix(0 1 -1 0 8 0)""#) && !d.svg.contains("RXhpZg"));
}

#[test]
fn planned_lines_are_two_thin_ones() {
    let c = compile("t.mermarch", "a = app \"A\"\nb = app \"B\"\nc = app \"C\"\na -> b\nb -[access]-> c { status planned }\n", &|_: &str| None);
    let d = draw(&c, &Options::new(&Theme::default(), &NoIcons)).unwrap();
    keep("planned", &d.svg);
    assert!(d.scene.samples.iter().any(|k| k.text.text == "Planned"));
    assert_eq!(d.svg.matches(r##"stroke="#FFFFFF" stroke-width="2""##).count(), 2, "the line and the legend");
}

#[test]
fn a_missing_picture_is_a_warning_with_a_place() {
    let c = compile("t.mermarch", "a = app \"A\"\nb = app \"B\" { icon \"acme/none\" }\nc = azure.key_vault \"C\"\n", &|_: &str| None);
    let d = draw(&c, &Options::new(&Theme::default(), &Pack)).unwrap();
    let said: Vec<String> = d.problems.iter().map(ToString::to_string).collect();
    assert_eq!(said, ["t.mermarch:2: warning: there's no picture `acme/none`, so a neutral one is used [W402]"]);
}

#[test]
fn a_theme_brings_its_own_fonts() {
    let file = |f: &[u8]| Some(std::sync::Arc::new(f.to_vec()));
    // The mono font stands in for a brand that has no Greek.
    let t = Theme { sans: "Acme Sans".into(), fonts: [file(mermarch_render::fonts::MONO), None, file(b"not a font")], ..Theme::default() };
    let f = Faces::new(&t);
    assert_eq!(f.problems.len(), 1);
    let plain = Faces::default();
    assert!((f.width(Style::Text, "Orders") - plain.width(Style::Mono, "Orders") * 1.2).abs() < 1e-9);
    assert_eq!(f.width(Style::Text, "Ω"), plain.width(Style::Text, "Ω"));
    let mut s = scene(300.0, 100.0);
    s.boxes.push(card("a", 16.0, 16.0, "Ωμέγα", paint(&t)));
    let out = drawn(&s, &t);
    keep("brand", &out);
    assert!(out.contains(r#"font-family:"Acme Sans";font-weight:400"#) && out.contains("'Acme Sans','Mermarch Sans',sans-serif"));
    s.boxes[0].texts[0].text = "日本 日".into();
    let d = svg(&s, &Setup::new(&t, &f, &NoIcons));
    assert_eq!(d.missing.len(), 1);
    assert!(d.missing[0].text.contains("`日`, `本`"), "{:?}", d.missing);
}

#[test]
fn unconfirmed_is_marked_in_any_view() {
    let mut c = compile("t.mermarch", "a = app \"A\"\nb = app \"B\"\nc = app \"C\"\na -> b \"asks\"\nb -[data]-> c\n", &|_: &str| None);
    let plain = draw(&c, &Options::new(&Theme::default(), &NoIcons)).unwrap();
    assert!(!plain.svg.contains("Not confirmed"));
    c.model.elements[2].status = Some(Status::Unconfirmed);
    c.model.edges[0].status = Some(Status::Unconfirmed);
    let d = draw(&c, &Options::new(&Theme::default(), &NoIcons)).unwrap();
    keep("unconfirmed", &d.svg);
    assert_eq!(d.svg.matches(">?<").count(), 3, "one card, one line and the legend");
    let (r, tag) = (d.scene.routes[0].doubt.unwrap(), d.scene.routes[0].tag.as_ref().unwrap().rect);
    assert!(r.x + 8.0 <= tag.x || r.x - 8.0 >= tag.right() || r.y + 8.0 <= tag.y || r.y - 8.0 >= tag.bottom());
    assert!(d.scene.samples.iter().any(|k| k.text.text == "Not confirmed"));
}

#[test]
fn mermaid_labels_stay_labels() {
    let src = "a = app \"%%{init: {}}%% <b> \\\"q\\\" #lt; #1\" \"1. first\"\ng = group \"G\" {\nb = database \"- `B`\"\nh = group \"H\" { c = person \"C\" }\n}\na -> g.b \"x|y\"\ng.b -[access]-> g.h.c\nrow a, g\n";
    let c = compile("t.mermarch", src, &|_: &str| None);
    assert!(!c.failed(), "{:?}", c.problems);
    let out = mermaid(&c.model, &Theme::default());
    let body = out.split_once('\n').unwrap().1;
    assert!(!body.contains("%%{") && !body.contains("<b>") && body.contains("#35;lt; #1") && body.contains("1#46; first"), "{out}");
    assert_eq!(body.matches("subgraph").count(), body.lines().filter(|l| l.trim() == "end").count());
    assert!(body.contains("  subgraph n2[\"G\"]\n    n3[(\"#45; ") && body.contains("n1 -->|\"x|y\"| n3") && body.contains("linkStyle 2 stroke:#8045A8"), "{out}");
}

/// The outline goes with what a kind is, whichever icon it has.
#[test]
fn mermaid_outlines_go_with_the_kind() {
    let src = "a = azure.sql_database \"A\"\nb = azure.recovery_vault \"B\"\nc = team \"C\"\nd = azure.mysql \"D\"\n";
    let out = mermaid(&compile("t.mermarch", src, &|_: &str| None).model, &Theme::default());
    for want in ["n1[(\"A\")]", "n2[(\"B\")]", "n3([\"C\"])", "n4[(\"D\")]"] {
        assert!(out.contains(want), "{want} in {out}");
    }
}

#[test]
fn an_icon_that_isnt_there_is_a_warning() {
    let says = |src: &str| {
        let c = mermarch_core::compile("t", src, &|_: &str| None);
        let t = mermarch_core::Theme::default();
        let d = mermarch_render::draw(&c, &mermarch_render::Options::new(&t, &mermarch_render::NoIcons)).unwrap();
        d.problems.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("\n")
    };
    assert!(says("a = app { icon sheild }").contains("no built-in icon called `sheild`, so none is drawn, did you mean `shield`?"));
    assert!(says("a = app { icon \"logo.svg\" }").contains("did you mean `./logo.svg`?"));
    assert!(says("a = app { icon \"./x.gif\" }").contains("`./x.gif` isn't an SVG, PNG, JPEG or WebP picture"));
    assert_eq!(says("a = app { icon shield }"), "");
}
