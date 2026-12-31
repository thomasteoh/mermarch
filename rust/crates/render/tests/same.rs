//! The same source gives the same bytes, in every format, on every thread and
//! however often it's drawn.
#![cfg(feature = "pixels")]

use mermarch_core::{Theme, compile, theme::choose};
use mermarch_render::html::{Page, html};
use mermarch_render::pixels::{Png, Print, pdf, png};
use mermarch_render::{NoIcons, Options, Picture, draw, mermaid};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../examples");

fn load(p: &str) -> Option<String> {
    std::fs::read_to_string(format!("{DIR}/{p}")).ok()
}

/// Every example as it is, and again in every view and in a dark theme.
fn sources() -> Vec<(String, String)> {
    let mut names: Vec<String> = std::fs::read_dir(DIR).unwrap().filter_map(|f| f.unwrap().file_name().into_string().ok()).filter(|n| n.ends_with(".mermarch")).collect();
    names.sort();
    assert!(names.len() >= 8);
    let mut out = Vec::new();
    for n in names {
        let src = load(&n).unwrap();
        out.push((n.clone(), src.clone()));
        for v in ["flow", "layers", "map", "board"] {
            let columns = if v == "board" && !src.contains("\ncolumns ") { "columns \"Now\", \"Next\"\n" } else { "" };
            out.push((format!("{n} as {v}"), format!("include \"{n}\"\n{columns}view {v}\n")));
        }
        out.push((format!("{n} in the dark"), format!("include \"{n}\"\ntheme dark\n")));
    }
    let shown = "logo \"./l.svg\"\na = app \"A\" { picture \"./l.svg\" }\nb = app \"B\" { icon \"./l.svg\" }\na -> b { status planned }\nb -> a { status unconfirmed }\n";
    out.push(("pictures".into(), shown.into()));
    out
}

fn picture(_: &str) -> Option<Picture> {
    Some(Picture { media: "image/svg+xml".into(), data: br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 10"><path d="M0 0h30v10Z" fill="red"/></svg>"##.into() })
}

/// The drawing in each format.
fn all(src: &str, page: bool) -> Vec<(&'static str, Vec<u8>)> {
    let c = compile("t.mermarch", src, &load);
    assert!(!c.failed(), "{:?}", c.problems);
    let t: Theme = choose(&c.model, None, None, &load).unwrap();
    let d = draw(&c, &Options::new(&t, &picture)).unwrap();
    let svg = d.svg;
    let mut out = vec![
        ("png", png(&svg, &Png { zoom: 1.0, ..Png::default() }).unwrap()),
        ("pdf", pdf(&svg, &Print { scale: 1.0, ..Print::default() }).unwrap()),
        ("svg", svg.into_bytes()),
        ("mermaid", mermaid(&c.model, &t).into_bytes()),
    ];
    if page {
        out.push(("html", html(&c, &Page { theme: &t, icons: &NoIcons, hops: 0, named: &[], opens: None }).unwrap().0.into_bytes()));
    }
    out
}

#[test]
fn every_format_repeats_on_every_thread() {
    let sources = sources();
    let run = |from: usize| -> Vec<_> {
        // Each thread starts somewhere else, so nothing depends on the order.
        let mut out: Vec<_> = (0..sources.len()).map(|i| (i + from) % sources.len()).map(|i| (i, all(&sources[i].1, sources[i].0.ends_with(".mermarch")))).collect();
        out.sort_by_key(|o| o.0);
        out
    };
    let first = run(0);
    std::thread::scope(|s| {
        let others: Vec<_> = (1..4)
            .map(|n| {
                s.spawn({
                    let run = &run;
                    move || run(n * 7)
                })
            })
            .collect();
        for o in others {
            for ((i, a), (_, b)) in first.iter().zip(&o.join().unwrap()) {
                for (a, b) in a.iter().zip(b) {
                    assert!(a == b, "{} as {} differs", sources[*i].0, a.0);
                }
            }
        }
    });
    let has = |d: &[u8], w: &[u8]| d.windows(w.len()).any(|x| x == w);
    for (i, f) in &first {
        let pdf = &f[1].1;
        for w in [&b"CreationDate"[..], b"ModDate", b"CreateDate", b"ModifyDate"] {
            assert!(!has(pdf, w), "{} has a date", sources[*i].0);
        }
        assert!(!has(&f[0].1, b"tIME"));
    }
}

/// Measured with curves and arcs drawn, which icons/build.py can't do.
#[test]
fn icons_keep_clear_of_the_edge() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../icons");
    let (mut seen, mut bad) = (0, vec![]);
    for f in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "svg")) {
        let tree = resvg::usvg::Tree::from_str(&std::fs::read_to_string(&f).unwrap(), &Default::default()).unwrap();
        let b = tree.root().abs_bounding_box();
        if b.left() < 1.45 || b.top() < 1.45 || b.right() > 22.55 || b.bottom() > 22.55 || b.width().max(b.height()) < 13.0 {
            bad.push(format!("{} {b:?}", f.file_stem().unwrap().display()));
        }
        seen += 1;
    }
    assert!(bad.is_empty(), "too close to the edge, or too small:\n{}", bad.join("\n"));
    assert_eq!(seen, mermarch_render::icon_names().count());
}
