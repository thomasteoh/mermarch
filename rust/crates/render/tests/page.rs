//! The interactive page: small, safe, whole and the same every time.

use mermarch_core::{CompileOptions, compile_with};
use mermarch_core::{Theme, compile};
use mermarch_render::NoIcons;
use mermarch_render::html::{Named, Page, html};
use std::fmt::Write;

fn load(p: &str) -> Option<String> {
    std::fs::read_to_string(format!("{}/../../../examples/{p}", env!("CARGO_MANIFEST_DIR"))).ok()
}

fn page(src: &str) -> String {
    let c = compile("t.mermarch", src, &load);
    assert!(!c.failed(), "{:?}", c.problems);
    html(&c, &Page { theme: &Theme::default(), icons: &NoIcons, hops: 0, named: &[], opens: None }).unwrap().0
}

fn data(page: &str) -> serde_json::Value {
    let from = page.find("id=\"data\">").unwrap() + 10;
    let to = from + page[from..].find("</script>").unwrap();
    serde_json::from_str(&page[from..to]).unwrap()
}

/// Reads a packed list as the page does, straight into rows.
fn rows(s: &serde_json::Value, row: usize) -> Vec<Vec<i64>> {
    let (mut out, mut v, mut k) = (Vec::<i64>::new(), 0, 1);
    for c in s.as_str().unwrap_or("").bytes().map(i64::from) {
        let d = c - 35 - i64::from(c > 92) - i64::from(c > 60);
        v += d % 45 * k;
        k *= 45;
        if d < 45 {
            let n = if v % 2 == 1 { -(v + 1) / 2 } else { v / 2 };
            out.push(n + if row > 0 && out.len() >= row { out[out.len() - row] } else { 0 });
            (v, k) = (0, 1);
        }
    }
    out.chunks(row.max(1)).map(<[_]>::to_vec).collect()
}

/// Every part, put back together.
fn parts(d: &serde_json::Value) -> Vec<String> {
    let join = |p: &str| rows(&p.into(), 0).iter().map(|s| d["strings"][s[0] as usize].as_str().unwrap()).collect();
    d["parts"].as_str().unwrap().split(' ').map(join).collect()
}

/// Groups of ten connected services.
fn typical(groups: usize) -> String {
    let mut s = String::new();
    for g in 0..groups {
        let _ = writeln!(s, "g{g} = group \"Group {g}\" {{");
        for i in 0..10 {
            let _ = writeln!(s, "n{i} = service \"Service {g}-{i}\" \"Handles item {i}\"");
            if i > 0 {
                let _ = writeln!(s, "n{} -> n{i}", (g + i) % i);
            }
        }
        s.push_str("}\n");
        if g > 0 {
            let _ = writeln!(s, "g{}.n9 -[data]-> g{g}.n0", (g * 7) % g);
        }
    }
    s
}

#[test]
fn a_page_of_240_elements_is_under_500_kb() {
    let p = page(&typical(22));
    println!("{} KB", p.len() / 1024);
    assert!(p.len() < 500 * 1024, "{} KB", p.len() / 1024);
    let d = data(&p);
    let focus = d["views"].as_array().unwrap().iter().filter(|v| v["k"] == "focus").count();
    assert_eq!((focus, d["worlds"][0]["elements"].as_array().unwrap().len()), (242, 242));
}

/// A dense page: 240 elements with 285 labelled connections.
#[test]
fn a_dense_page_is_under_500_kb() {
    let mut s = typical(22);
    for i in 0..76 {
        let _ = writeln!(s, "g{}.n{} -[access]-> g{}.n{} \"Sends {}\"", i % 22, i % 10, (i * 7 + 3) % 22, (i * 3 + 1) % 10, i % 40);
    }
    let p = page(&s);
    println!("dense: {} KB", p.len() / 1000);
    assert!(p.len() < 500_000, "{} KB", p.len() / 1000);
}

#[test]
fn output_repeats() {
    let src = load("company.mermarch").unwrap();
    let first = page(&src);
    assert!((0..5).all(|_| page(&src) == first));
}

#[test]
fn every_view_has_every_element_once() {
    let d = data(&page(&load("company.mermarch").unwrap()));
    let parts = parts(&d);
    let all = d["worlds"][0]["elements"].as_array().unwrap().len();
    for v in d["views"].as_array().unwrap() {
        let list = |k: &str| rows(&v[k], 4);
        let mut seen: Vec<i64> = list("o").iter().map(|c| c[0]).collect();
        for c in ["o", "u", "m", "t"].into_iter().flat_map(list) {
            let svg = &parts[c[1] as usize];
            assert!(svg.starts_with("<g class=") && svg.trim_end().ends_with("</g>"), "{svg}");
        }
        let lines = v["p"].as_str().map_or(vec![], |p| p.split(' ').collect());
        assert_eq!(lines.len(), rows(&v["l"], 3).len());
        let marks = v["k"] == "matrix"; // which has marks in place of lines
        assert!(lines.iter().all(|l| if marks { l.is_empty() } else { l.starts_with('m') }), "a path wasn't understood: {lines:?}");
        seen.sort_unstable();
        assert!(seen.windows(2).all(|w| w[0] < w[1]), "an element is drawn twice in {}", v["k"]);
        if v["k"] == "flow" && v["d"].is_null() {
            assert_eq!(seen.len(), all);
        }
    }
}

#[test]
fn labels_cannot_break_out() {
    let bad = "</script><script>alert(1)</script><!-- %DATA% %TITLE% & 'x' \u{2028} ]]>";
    let p = page(&format!("title \"{bad}\"\na = app \"{bad}\" \"{bad}\" {{ tip \"{bad}\"; owner \"{bad}\"; meta \"{bad}\" }}\nb = app \"B\"\na -> b \"{bad}\"\n"));
    assert!(!p.contains("<script>alert"));
    assert_eq!((p.matches("<script").count(), p.matches("</script").count(), p.matches("<!--").count()), (2, 2, 0));
    let d = data(&p);
    assert_eq!(d["worlds"][0]["elements"][0]["owner"], bad);
}

#[test]
fn the_page_loads_nothing() {
    let p = page(&load("network.mermarch").unwrap());
    let shell = p.replace("http://www.w3.org/2000/svg", "");
    assert!(!shell.contains("http:") && !shell.contains("https:") && !shell.contains("@import") && !shell.contains("<link"));
    assert!(p.contains("default-src 'none'"));
}

const STORY: &str = "title \"T\"\nlogo \"./logo.svg\"\nshop = group \"Shop\" { web = app \"Web\" }\nraw = dataset \"Raw\" { id: string key; who: string -> customer }\ngold = dataset \"Gold\" { status unconfirmed; owner \"A\" }\n\
    dr = app \"Copy\"\nentity customer \"Customer\" { key who }\nshop.web -[data]-> raw\nraw -[data]-> gold { status planned }\nraw -[data]-> dr\n\
    environment test \"Test\" { without dr\nextend gold { owner \"B\" } }\ntrace daily \"Daily\" { shop.web -> raw \"*Hourly*\" -> gold }\ntrace copy { raw -> dr }\n\
    view one \"One\" { only shop }\nview two \"Two\" { use test; as transit; follow daily }\nview er \"Tables\" { as entities }\n";

fn story(opens: Option<&str>) -> String {
    let c = compile("t.mermarch", STORY, &load);
    assert!(!c.failed(), "{:?}", c.problems);
    let named: Vec<Named> = c
        .model
        .views
        .iter()
        .map(|v| {
            let m = compile_with("t.mermarch", STORY, &load, &CompileOptions { view: Some(v.name.clone()), ..Default::default() });
            assert!(!m.failed(), "{:?}", m.problems);
            Named { name: v.name.clone(), label: v.label.clone(), model: m.model }
        })
        .collect();
    html(&c, &Page { theme: &Theme::default(), icons: &NoIcons, hops: 0, named: &named, opens }).unwrap().0
}

#[test]
fn named_views_have_the_facts_of_their_environment() {
    let page = story(Some("two"));
    let d = data(&page);
    assert_eq!((d["start"].as_str(), d["name"].as_str(), d["named"][1]["walk"].as_str()), (Some("named"), Some("two"), Some("daily")));
    let views: Vec<_> = d["views"].as_array().unwrap().iter().filter(|v| v["k"] == "named").collect();
    let world = |i: usize| views[i]["e"].as_u64().unwrap_or(0) as usize;
    assert_eq!((world(0), views[1]["v"].as_str(), views[2]["v"].as_str()), (0, Some("transit"), Some("entities")));
    let owner = |w: usize| d["worlds"][w]["elements"].as_array().unwrap().iter().find(|e| e["id"] == "gold").unwrap()["owner"].clone();
    assert_eq!((owner(0), owner(world(1))), ("A".into(), "B".into()));
    assert_eq!(d["worlds"][world(1)]["elements"].as_array().unwrap().len(), d["worlds"][0]["elements"].as_array().unwrap().len() - 1);
    assert_eq!(page, story(Some("two")));
    assert_eq!(data(&story(Some("nothing")))["start"], "flow");
}

#[test]
fn traces_and_marks_are_explained() {
    let page = story(None);
    let d = data(&page);
    let at = |id: &str| d["worlds"][0]["elements"].as_array().unwrap().iter().position(|e| e["id"] == id).unwrap() as u64;
    let step = &d["walks"][0]["steps"][0];
    assert_eq!((step["from"].as_u64(), step["to"].as_u64(), &step["says"]), (Some(at("shop.web")), Some(at("raw")), &serde_json::json!([["Hourly", "i"]])));
    assert!(page.contains("</svg>Planned</span>") && page.contains("</svg>Not confirmed</span>"));
    // Each trace has its own colour, and the page knows which is which.
    assert_eq!(d["walks"][1]["track"], 1);
    assert!(d["strings"].as_array().unwrap().iter().any(|s| s.as_str().unwrap().contains("data-track='1'")));
}

/// Tables point to entities, which aren't elements.
#[test]
fn tables_have_entities_and_relationships() {
    let d = data(&story(None));
    let v = d["views"].as_array().unwrap().iter().find(|v| v["k"] == "entities").unwrap();
    let w = &d["worlds"][v["e"].as_u64().unwrap() as usize];
    let base = d["worlds"][w["base"].as_u64().unwrap() as usize]["elements"].as_array().unwrap().len();
    assert_eq!((w["elements"][0]["id"].as_str(), w["links"][0]["label"].as_str()), (Some("entity:customer"), Some("who, many to one")));
    assert_eq!(w["links"][0]["to"].as_u64(), Some(base as u64));
    assert!(rows(&v["o"], 4).iter().any(|r| r[0] == base as i64));
}

#[test]
fn views_with_nothing_to_show_are_left_out() {
    let kinds = |src: &str| data(&page(src))["views"].as_array().unwrap().iter().map(|v| v["k"].as_str().unwrap().to_string()).filter(|k| k != "focus").collect::<Vec<_>>();
    assert_eq!(kinds("a = app\nb = app\n"), ["flow", "layers", "map"]);
    assert_eq!(kinds("a = app\nb = app\na -> b\n"), ["flow", "layers", "map", "matrix"]);
    assert_eq!(kinds("a = app\nb = app\na -[data]-> b\nview entities\n"), ["flow", "layers", "map", "entities", "matrix", "transit"]);
    // Ideas alone have nothing for the views of a system.
    let ideas = "entity a \"A\" { domain \"D\" }\nentity b \"B\"\na -[has]-> b\n";
    assert_eq!(kinds(ideas), ["entities", "concepts"]);
    assert_eq!(kinds(&format!("{ideas}view map\n")), ["map", "entities", "concepts"]);
    assert_eq!(kinds(&format!("{ideas}c = app\n")), ["flow", "layers", "map", "entities", "concepts"]);
}

#[test]
fn an_entity_is_inside_its_domain() {
    let d = data(&page("x = app\nterm t \"T\"\nentity a \"A\" { domain \"D\" }\nentity b \"B\" { domain \"E\" }\nentity c \"C\"\na -[has]-> b\n"));
    let v = d["views"].as_array().unwrap().iter().find(|v| v["k"] == "concepts").unwrap();
    let w = &d["worlds"][v["e"].as_u64().unwrap() as usize];
    let base = d["worlds"][w["base"].as_u64().unwrap() as usize]["elements"].as_array().unwrap().len();
    let all = w["elements"].as_array().unwrap();
    let up = |i: usize| all[i]["parent"].as_u64().map(|p| all[p as usize - base]["id"].as_str().unwrap());
    assert_eq!([up(0), up(1), up(2)], [Some("domain:D"), Some("domain:E"), None]);
}

#[test]
fn closed_levels_and_the_whole_are_there() {
    let d = data(&page("a = group \"A\" { b = group \"B\" { c = app \"C\" }\n d = app \"D\" }\ne = app \"E\"\na.b.c -> e\nview layers\n"));
    let flows: Vec<_> = d["views"].as_array().unwrap().iter().filter(|v| v["k"] == "flow").map(|v| v["d"].as_u64().unwrap_or(0)).collect();
    assert_eq!(flows, [1, 2, 0]);
}

/// Parts are drawn alone, but the colour behind a label depends on what's
/// around it.
#[test]
fn labels_match_the_container_behind_them() {
    let src = "style soft { fill \"#CFE3F3\"; opacity 0.5 }\nstyle deep { fill \"#D1568A\"; opacity 0.4 }\na = group \"Outer\" {\nstyle soft\nb = group \"Inner\" {\nstyle deep\nx = app \"X\"\ny = app \"Y\" { status unconfirmed }\nx -> y \"words\"\n}\n}\n";
    let c = compile("t.mermarch", src, &|_: &str| None);
    let still = mermarch_render::draw(&c, &mermarch_render::Options { theme: &Theme::default(), icons: &NoIcons }).unwrap().svg;
    let tag = &still[still.find("class=\"ln tag\"").unwrap()..];
    let fill = &tag[tag.find("fill=\"").unwrap() + 6..][..7];
    let d = data(&page(src));
    let flow = d["views"].as_array().unwrap().iter().rfind(|v| v["k"] == "flow").unwrap();
    let parts = parts(&d);
    let label = &parts[rows(&flow["t"], 4)[0][1] as usize];
    assert!(label.contains(&format!("fill='{fill}'")) && label.contains("words"), "{fill} {label}");
    assert!(parts.iter().any(|p| p.contains(">?</text>")));
}

#[test]
fn the_footer_explains_what_is_planned() {
    let src = "a = app \"A\" { status unconfirmed }\nb = app \"B\" { status planned }\nc = app \"C\"\na -> b\nb -> c";
    let of = |src: &str| {
        let p = page(src);
        let words = ["Planned", "Planned line", "Not confirmed"].map(|w| p.contains(&format!("</svg>{w}</span>")));
        // Nothing a view draws says it again.
        assert!(!parts(&data(&p)).iter().any(|x| x.contains(">Planned") || x.contains(">Not confirmed")));
        words
    };
    assert_eq!(of(src), [true, false, true]);
    assert_eq!(of(&format!("{src} {{ status planned }}\n")), [true, true, true]);
    assert!(page(src).contains(">Animate <select"));
}
