//! The key explains what's in the drawing and nothing else, and what a view
//! or a format can't show is a warning.

use mermarch_core::{compile, theme::choose};
use mermarch_layout::Part;
use mermarch_render::{Drawing, Icons, NoIcons, Options, Picture, draw};

fn drawn(src: &str, icons: &dyn Icons) -> Drawing {
    let c = compile("t.mermarch", src, &|_: &str| None);
    assert!(!c.failed(), "{:?}\n{src}", c.problems);
    let theme = choose(&c.model, None, None, &|_: &str| None).unwrap();
    draw(&c, &Options { theme: &theme, icons }).unwrap()
}

/// Every entry in the key.
fn key(src: &str) -> Vec<String> {
    let s = drawn(src, &NoIcons).scene;
    s.swatches.iter().map(|k| &k.text).chain(s.samples.iter().map(|k| &k.text)).map(|t| t.text.clone()).collect()
}

fn part(src: &str, label: &str) -> Option<Part> {
    drawn(src, &NoIcons).scene.samples.iter().find(|k| k.text.text == label).map(|k| k.part)
}

const STYLES: &str = r##"
g = group "G" { style zone
  a = dataset "A" { style old
    id: string key
  }
  b = dataset "B" {
    id: string key
  }
}
bi = report "Bi" { style draft }
a -[data]-> b
b -> bi
style draft { fill "#DCE8F2"; key "Redesigned" }
style old { fill "#EEEEEE"; key "Going away" }
style zone { fill "#F4F4F4"; key "Shared zone" }
"##;

#[test]
fn styles_are_explained_only_where_they_show() {
    let has = |head: &str| {
        let k = key(&format!("{head}\n{STYLES}"));
        ["Redesigned", "Going away", "Shared zone"].map(|l| k.iter().any(|t| t == l))
    };
    assert_eq!(has("view flow"), [true; 3]);
    assert_eq!(has("view entities"), [false, true, false], "only tables are here");
    assert_eq!(has("view flow\ndepth 1"), [true, false, true], "the tables are folded away");
    for view in ["map", "matrix", "transit"] {
        assert_eq!(has(&format!("view {view}")), [false; 3], "`view {view}` doesn't show styles");
    }
    for view in ["layers", "board\ncolumns \"Now\""] {
        let zone = drawn(&format!("view {view}\n{STYLES}"), &NoIcons).scene.boxes.iter().any(|b| b.id == "g");
        assert_eq!(has(&format!("view {view}")), [true, true, zone], "{view}");
    }
}

#[test]
fn a_planned_card_has_an_entry() {
    let of = |view: &str, line: &str| format!("view {view}\na = app \"A\"\nb = app \"B\" {{ status planned }}\na -> b{line}\n");
    for (view, part_) in [("flow", Part::Card), ("layers", Part::Card), ("board\ncolumns \"Now\"", Part::Card), ("map", Part::Place)] {
        assert_eq!(part(&of(view, ""), "Planned"), Some(part_), "{view}");
        assert_eq!(part(&of(view, ""), "Planned line"), None, "{view}");
        assert_eq!(part(&of(view, " { status planned }"), "Planned line"), Some(Part::Whole), "{view}");
        assert_eq!(part("view flow\na = app \"A\"\nb = app \"B\"\na -> b\n", "Planned"), None);
    }
    // A matrix has no edge to dash.
    assert_eq!(part(&of("matrix", ""), "Planned"), None);
    // A line alone keeps the plain word, and a folded container has an edge.
    assert_eq!(part("a = app \"A\"\nb = app \"B\"\na -> b { status planned }\n", "Planned"), Some(Part::Whole));
    assert_eq!(part("g = group \"G\" { status planned\n a = app \"A\"\n}\n", "Planned"), Some(Part::Card));
    // A style that says so already is enough.
    let styled = "a = app \"A\" { status planned; style p }\nstyle p { fill \"#EEEEEE\"; key \"Planned\" }\n";
    assert_eq!(key(styled), ["Planned"]);
}

#[test]
fn traces_that_are_not_drawn_have_no_entry() {
    let src = "view transit\na = app \"A\"\nb = app \"B\" { status planned }\nc = app \"C\"\na -[data]-> b\nb -[data]-> c\ntrace used \"Used\" {\na -> b\nb -> c\n}\ntrace idle \"Idle\" {\nc -> a\n}\n";
    let k = key(src);
    assert!(k.iter().any(|t| t == "Used") && !k.iter().any(|t| t == "Idle"), "{k:?}");
    assert_eq!(part(src, "Planned"), Some(Part::Stop));
}

/// A wide mark, a picture with words and one with none.
struct Pack;
impl Icons for Pack {
    fn picture(&self, name: &str) -> Option<Picture> {
        let inside = match name {
            "./words.svg" => "<g><text x=\"2\" y=\"12\"><tspan>Hello</tspan></text></g>",
            "./blank.svg" => "<text> </text><rect width=\"9\" height=\"9\"/>",
            "./plain.svg" => "<rect width=\"9\" height=\"9\"/>",
            _ => return None,
        };
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"48\" height=\"16\">{inside}</svg>");
        Some(Picture { media: "image/svg+xml".into(), data: svg.into_bytes() })
    }
}

fn said(src: &str) -> Vec<(&'static str, u32, String)> {
    drawn(src, &Pack).problems.iter().map(|p| (p.code, p.at.line, p.message.clone())).collect()
}

#[test]
fn words_in_a_picture_are_a_warning() {
    let text = |n: &str| format!("words in the picture `{n}` are missing from PNG and PDF, and SVG shows them in each reader's own fonts, so convert its text to outlines");
    let w = "./words.svg";
    assert_eq!(said("a = app \"A\" {\n  picture \"words.svg\"\n  alt \"Hello\"\n}\n"), [("W408", 2, text(w))]);
    assert_eq!(said("logo \"words.svg\"\nalt \"Hello\"\na = app \"A\"\n"), [("W408", 1, text(w))]);
    assert_eq!(said("a = app \"A\"\nb = app \"B\" { icon \"./words.svg\" }\n"), [("W408", 2, text(w))]);
    for n in ["plain", "blank"] {
        assert_eq!(said(&format!("a = app \"A\" {{ picture \"{n}.svg\"; alt \"A\" }}\n")), []);
    }
}

#[test]
fn a_map_has_icons_and_says_which_pictures_it_leaves_out() {
    let src = "view map\na = app \"A\" { icon \"./plain.svg\" }\nb = app \"B\"\nc = app \"C\" {\n  picture \"plain.svg\"\n  alt \"C\"\n}\nd = app \"D\" { picture \"plain.svg\"; alt \"D\" }\na -> b\n";
    let d = drawn(src, &Pack);
    for b in &d.scene.boxes {
        let i = b.icon.as_ref().unwrap();
        let (top, dot) = (b.texts[0].y - 11.0, b.rect.y + b.rect.h / 2.0 + 14.0);
        assert!(i.y > b.rect.y && i.y + i.size <= top && top < dot, "{}: the icon sits above the name", b.id);
        assert!(i.wide <= 28.0 && (i.x + i.wide / 2.0 - b.rect.x - b.rect.w / 2.0).abs() < 0.01);
    }
    let a = d.scene.boxes.iter().find(|b| b.id == "a").unwrap().icon.as_ref().unwrap();
    assert!((a.wide / a.size - 3.0).abs() < 0.01, "a wide mark keeps its shape");
    let all: Vec<_> = said(src).into_iter().filter(|w| w.1 > 0).collect(); // not the one about regions
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((all[0].1, all[0].2.as_str()), (5, "`view map` has no room for pictures, so it leaves out those on `c` and 1 other element"));
    assert_eq!(said(&src.replace("view map", "view flow")), []);
}
