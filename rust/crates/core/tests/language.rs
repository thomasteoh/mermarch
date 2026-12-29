//! Statements, names, escapes, references, boards and views.

mod common;
use common::*;
use mermarch_core::kinds::*;
use mermarch_core::{ROOT, compile, focus, register, theme, view};

#[test]
fn errors_name_the_problem() {
    for (src, want) in [
        ("a = databse \"x\"", "test:1: there's no kind called `databse`, did you mean `database`?"),
        ("\na = box\na = box", "test:3: `a` is already declared at test:2"),
        ("a = box {\n b = box", "never closed"),
        ("a = box { b = box }\na -> a.b", "one is inside the other"),
        ("a -[wrties]-> b", "did you mean `writes`?"),
        ("a = box \"{nope}\"", "`nope` isn't defined here"),
        ("include \"../../../go.mod\"\na -> b", "outside the project folder"),
        ("direction sideways\na -> b", "can be right, down"),
        ("a -> b\nrow a, a\n", "twice"),
        ("a -> b\nrow a, b\ncolumn b, a\n", "already has a place"),
        ("g = group \"G\" { a = app \"A\" }\nb -> g\nrow g.a, b\n", "different containers"),
        ("view board\na -> b", "needs `columns`"),
        ("columns \"One\", \"Two\"\na = box { at \"Tow\" }", "did you mean `Two`?"),
        ("columns \"One\", \"Two\"\na = box { at \"One\", \"Two\" }", "one column and one band"),
        ("columns \"One\"\nbands \"One\"\na = box", "both a column and a band"),
        ("columns \"One\", \"One\"\na = box", "listed twice"),
        ("at \"x\"\na -> b", "belongs inside an element"),
        ("lines wires\na -> b", "can be requests, data"),
        ("a = app { view flow }", "belongs at the top level"),
        ("a = app { focus a }", "belongs at the top level"),
        ("a = app { interact { flow hover } }", "belongs at the top level"),
        ("view focus\na = app", "needs `focus`"),
        ("focus nope\na = app", "nothing here is called `nope`"),
        ("hops 0\na = app", "1 or more"),
        ("min_text small\na = app", "size in points"),
        ("theme dark, print\na = app", "takes one name"),
        ("theme { let x = 1 }\na = app", "outside the theme block"),
        ("a = app { style quiet { look bar } }", "belongs at the top level"),
        ("a = app { look shiny }", "can be card, bar"),
    ] {
        expect(&say(&read(src).problems), want, src);
    }
}

#[test]
fn view_words_reach_the_model() {
    let m = model("view layers\nfocus g.a\nhops 2\nlines data, request\nmin_text 5.5\ntheme \"dark\"\ng = group { a = app { look bar; shape cut; style quiet, loud } }\n");
    assert_eq!(m.ask.view, Some(View::Layers));
    assert_eq!(m.ask.focus.map(|f| m[f].path.as_str()), Some("g.a"));
    assert_eq!((m.ask.hops, m.ask.min_text), (2, Some(5.5)));
    assert_eq!(m.ask.lines, [Line::Request, Line::Data]);
    assert_eq!(m.ask.theme.as_ref().map(|t| t.0.as_str()), Some("dark"));
    let s = &at(&m, "g.a").style;
    assert_eq!((s.look, s.shape, s.names.join(" ")), (Some(Look::Bar), Some(Shape::Cut), "quiet loud".into()));
}

#[test]
fn boards_seat_everything() {
    let m = model(&example("board.mermarch").unwrap());
    let seat = |p: &str| (at(&m, p).column, at(&m, p).band);
    assert_eq!([seat("src.shop"), seat("raw"), seat("found.vault")], [(Some(0), Some(0)), (Some(1), Some(0)), (None, Some(1))]);
    let c = read("columns \"A\", \"B\"\nbands \"X\"\na = app { at \"A\" }\nb = app { at \"X\" }\n");
    assert_eq!(at(&c.model, "a").band, Some(1));
    assert_eq!(c.model.ask.bands, ["X", "Other"]);
    expect(&say(&c.problems), "1 element has no band", "");
}

#[test]
fn quoted_names_work_everywhere() {
    let src = "\"rg-prod/web\" = group \"Web\" { \"a.b\" = app; c = app }\nd = app { \"x y\" = app }\n\"rg-prod/web\".\"a.b\" -> d.\"x y\"\n\
               for e in [\"dev\", \"prod\"] { \"site {e}\" = app; \"kv\"[e] = secret }\nrow \"site dev\", \"site prod\"\nonly \"rg-prod/web\", d.\"x y\", kv[dev]\nfocus \"rg-prod/web\".c\n";
    let m = model(src);
    assert_eq!(lines(&m), ["\"rg-prod/web\".\"a.b\">d.\"x y\""]);
    assert_eq!(at(&m, "\"rg-prod/web\".\"a.b\"").name, "a.b");
    assert_eq!(&*at(&m, "\"site prod\"").label, "site prod");
    assert!(m.find("kv[dev]").is_some());
    assert_eq!((m.ask.only.len(), m.rules.len()), (3, 1));
    // A quoted word is a name, even when it's one of the language's own.
    assert!(model("\"title\" -> \"row\"\n\"let\" = app").find("title").is_some());
    let m = model("t = dataset { \"Customer ID\": string key; grain \"customer id\" }");
    assert_eq!(at(&m, "t").fields[0].name, "Customer ID");
    expect(&say(&read("\"\" = app").problems), "a name needs some text", "");
    expect(&say(&read("\"rg-prod/wbe\" = app\n\"rg-prod/web\".x -> a").problems), "did you mean `rg-prod/wbe`", "");
}

#[test]
fn escapes_in_text() {
    let m = model("let n = \"5\"\na = app \"\\{n} is {n}\" \"One\\nTwo \\u{2192} \\\\ \\\"x\\\" {not a name}\" { meta \"a\\nb \\d\" }");
    let a = at(&m, "a");
    assert_eq!((&*a.label, &*a.detail, a.meta.as_str()), ("{n} is 5", "One\nTwo → \\ \"x\" {not a name}", "a b \\d"));
    // Inside a formula, `\n` starts a LaTeX word.
    let m = model("let x = \"9\"\na = app \"$\\nu \\ne x_{x}$ {x}\"");
    assert_eq!(&*at(&m, "a").label, "ν ≠ x_x 9");
    for bad in ["\\u{}", "\\u{7}", "\\u{D800}", "\\u{zz}", "\\u{110000}", "\\u{41"] {
        expect(&say(&read(&format!("\na = app \"{bad}\"")).problems), "test:2: `\\u{", bad);
    }
}

#[test]
fn control_characters_are_refused_with_a_line() {
    for src in ["a = app\nb = app \"x\u{7}y\"", "a = app\n# note \u{0}\n", "a = app\n\u{1b}b = app", "a = app\nb = app \"\u{FFFF}\""] {
        let c = read(src);
        assert!(c.failed());
        expect(&say(&c.problems), "test:2: this line has a control character", src);
        assert!(c.model.elements.iter().all(|e| !e.label.contains(char::is_control)));
    }
    assert!(!read("\u{FEFF}a = app \"tab\there\"\r\nb = app\r\n").failed());
}

#[test]
fn references() {
    let src = "ref policy \"Records policy, section 4\" \"https://example.com/policy\"\nref book \"[@smith2024, p. 4]\"\nref spare \"Not used\"\n\
               a = app \"Payments\" \"Kept 7 years [^policy]\" { ref book, policy }\nb = app \"Orders\"\na -> b \"Hourly [^book]\"\n";
    let m = model(src);
    let got: Vec<_> = m.cited().iter().map(|r| (r.letter.as_str(), &*r.label, r.link.as_str(), r.raw.as_str())).collect();
    assert_eq!(got, [("a", "smith2024, p. 4", "", "[@smith2024, p. 4]"), ("b", "Records policy, section 4", "https://example.com/policy", "Records policy, section 4")]);
    let a = at(&m, "a");
    let marks: String = a.label.runs.iter().filter(|r| r.cite.is_some()).map(|r| r.text.as_str()).collect();
    assert_eq!((&*a.label, marks.as_str(), &*a.detail), ("Payments", "ab", "Kept 7 years"));
    // Letters stay the same when a drawing shows less.
    let v = shown(&format!("{src}c = app \"C\" {{ ref policy }}\nonly c"));
    assert_eq!(v.cited().iter().map(|r| r.letter.as_str()).collect::<Vec<_>>(), ["b"]);
    for (bad, want) in [
        ("a = app \"A [^polcy]\"", "did you mean `policy`"),
        ("a = app \"A [^zebra]\"", "Add `ref zebra"),
        ("ref policy \"Again\"\na = app", "already defined"),
        ("ref x \"X\" \"javascript:alert(1)\"", "isn't a web address"),
        ("ref x \"X\" \"https:///nohost\"", "isn't a web address"),
        ("a = app { ref \"https://a.b/c\" }", "define the source once"),
    ] {
        expect(&say(&read(&format!("ref policy \"P\"\n{bad}")).problems), want, bad);
    }
}

#[test]
fn lines_filter() {
    let m = shown("include \"board.mermarch\"\nlines access\n");
    let names: Vec<_> = m.leaves(ROOT).into_iter().map(|i| m[i].name.as_str()).collect();
    assert_eq!((names.join(" ").as_str(), m.edges.len(), m.notes.len()), ("raw jobs bi vault ids net", 3, 1));
    assert_eq!(shown("a -> b\nc = box\nlines requests\n")[ROOT].children.len(), 3, "an element that never had a line stays");
}

#[test]
fn closed_groups_merge_lines() {
    let m = shown("g = group { a = app; b = app }\nh = group { c = app; d = app }\ng.a -> h.c \"One\"\ng.b -> h.d \"Two\"\ng.a -[data]-> h.d \"Rows\"\ndepth 1\n");
    let labels: Vec<_> = m.edges.iter().map(|e| &*e.label).collect();
    assert_eq!(labels, ["2 connections", "Rows"]);
    assert_eq!(shown("include \"platform.mermarch\"\ndepth 1\n").edges.len(), 3);
}

#[test]
fn arrows_and_their_settings() {
    let m = model("a <- b\nc <-[data]-> d\ne -- f\ng -> h { head diamond; tail many; status unconfirmed }\n");
    let got: Vec<_> = m.edges.iter().map(|e| format!("{}>{} {} {} {}", m[e.from].name, m[e.to].name, e.tail.word(), e.head.word(), e.both)).collect();
    assert_eq!(got, ["b>a none arrow false", "c>d arrow arrow true", "e>f none none true", "g>h many diamond false"]);
    assert_eq!(m.edges[3].status, Some(Status::Unconfirmed));
}

#[test]
fn rows_reorder_the_model() {
    let m = model("a = app\nb = app\nc = app\nd = app\ne = app\nrow d, b\ncolumn e, a");
    let names: String = m[ROOT].children.iter().map(|&i| m[i].name.as_str()).collect();
    assert_eq!(names, "eadbc");
}

#[test]
fn focus_keeps_what_leads_in_and_out() {
    let m = shown("include \"company.mermarch\"\nfocus finance.revenue\nhops 1\n");
    assert_eq!(m[ROOT].children.len(), 6);
    assert!(at(&m, "finance.revenue").root);
    assert_eq!(m.ask.direction, Some(Direction::Right));
    expect(&at(&m, "bookings.orders").detail, "+1 further on", "");
}

/// One line between two groups of 20 once became 400.
#[test]
fn a_line_between_containers_is_drawn_once() {
    let mut src = String::from("g = group \"G\" {\n");
    (0..20).for_each(|i| src += &format!(" a{i} = app\n"));
    src += "}\nh = group \"H\" {\n";
    (0..20).for_each(|i| src += &format!(" b{i} = app\n"));
    src += "}\nz = app\ng -> h \"One fact\"\nh.b3 -> z\n";
    let m = model(&src);
    let look = |p: &str, hops| focus::focus(&m, m.find(p).unwrap(), hops);

    let v = look("g", 1);
    assert_eq!(lines(&v), ["g>h"]);
    assert_eq!((v.walk(ROOT).len(), &*at(&v, "g").detail, &*at(&v, "h").detail), (2, "20 elements inside", "+1 further on"));
    // The next step leaves from one item, so that shows inside its container.
    let v = look("g", 2);
    assert_eq!(lines(&v), ["g>h", "h.b3>z"]);
    assert_eq!(v[v.find("h").unwrap()].children.len(), 1);
    // From an item, the line still ends at the containers it was written for.
    let v = look("g.a7", 3);
    assert_eq!(lines(&v), ["g>h", "h.b3>z"]);
    assert_eq!(v.walk(ROOT).iter().map(|&i| v[i].path.as_str()).collect::<Vec<_>>(), ["g", "g.a7", "h", "h.b3", "z"]);
    let v = look("z", 3);
    assert_eq!(lines(&v), ["g>h", "h.b3>z"]);
}

#[test]
fn focus_on_a_container_joins_its_lines() {
    let v = shown("g = group { a = app; b = app }\ng.a -> c \"One\"\ng.b -> c \"Two\"\ng.a -> g.b\nfocus g");
    assert_eq!((lines(&v), v.edges[0].count, &*v.edges[0].label), (vec!["g>c".to_string()], 2, "2 connections"));
}

#[test]
fn tables_match_the_go_version() {
    let m = model(&example("meaning.mermarch").unwrap());
    // Tables that came later have their own tests.
    for t in register::TABLES.iter().filter(|t| !["requirements", "controls", "access", "relationships"].contains(t)) {
        let want = std::fs::read_to_string(format!("{}/tests/tables/{t}.md", env!("CARGO_MANIFEST_DIR"))).unwrap();
        assert_eq!(register::table(&m, t).unwrap(), want, "{t}");
    }
    expect(&register::table(&m, "tables").unwrap_err(), "glossary, entities", "");
}

#[test]
fn tables_list_what_is_there() {
    let m = model(
        "a = app \"A\" { owner x; status unconfirmed }\nd = dataset \"D\" { meta \"m.d\"; id: int; h: string { from e.s; how \"sha256\"; masks pii } }\n\
                   e = dataset \"E\" { s: string { class pii } }\nclass pii \"P\" { }\na -[writes]-> d \"Now\" { status unconfirmed; volume \"4 GB/day\" }\na -> e",
    );
    let table = |t: &str| register::table(&m, t).unwrap();
    expect(&table("elements"), "| D | `d` | `dataset` | data | - | - | `m.d` | - |", "");
    expect(&table("elements"), "| A | `a` | `app` | application | - | x | - | unconfirmed |", "");
    expect(&table("connections"), "| `a` | `d` | writes | Now | 4 GB/day | unconfirmed |\n| `a` | `e` | - | - | - | - |", "");
    expect(&table("unconfirmed"), "| `a` | A | x | `test:1` |\n| `a` to `d` | Now | x | `test:5` |", "");
    assert_eq!(table("unconfirmed").lines().count(), 4);
    expect(&table("columns"), "| D | `h` | `string` | - | - | `e.s` | sha256; masks pii |", "");
}

#[test]
fn table_cells_are_escaped() {
    let m = model("t = dataset \"A | b <c> *d* e_f [g] $5 @h\" { \"x`y|z\": string }");
    let got = register::table(&m, "columns").unwrap();
    expect(&got, "| A \\| b \\<c> d e\\_f \\[g] \\$5 \\@h | `` x`y\\|z `` |", "");
}

#[test]
fn every_example_reads() {
    for f in ["board", "company", "meaning", "network", "platform", "request", "rich", "styles"] {
        let src = example(&format!("{f}.mermarch")).unwrap();
        let c = compile(f, &src, &example);
        assert!(c.problems.is_empty(), "{}", say(&c.problems));
        let mut v = view::view(&c.model, 0);
        let t = theme::choose(&c.model, None, None, &example).unwrap();
        assert_eq!(say(&theme::dress(&mut v, &t)), "", "{f}");
    }
}

#[test]
fn json_holds_what_a_reader_needs() {
    let src =
        format!("{}\nraw2 = storage {{ at \"Landing\"; look bar; ref p }}\nref p \"P\"\nraw -> raw2 {{ tip \"See [^p]\"; status planned }}\n", example("board.mermarch").unwrap());
    let v = serde_json::to_value(model(&src)).unwrap();
    let e = v["elements"].as_array().unwrap().iter().find(|e| e["id"] == "raw2").unwrap();
    assert_eq!((&e["board"]["column"], &e["look"], &e["refs"][0]), (&"Landing".into(), &"bar".into(), &"p".into()));
    assert_eq!((&v["refs"][0]["letter"], &v["board"]["bands"][1]), (&"a".into(), &"Foundation".into()));
    let c = v["connections"].as_array().unwrap().last().unwrap();
    assert_eq!((&c["status"], &c["refs"][0]), (&"planned".into(), &"p".into()));
    assert!(e.get("origin").is_none());
}

#[test]
fn an_arrow_can_touch_a_key() {
    let m = model("for i in [\"x\", \"y\"] { a[i] = app\n b[i] = app\n a[i]->b[i]-[calls]->c }\nc = app\na[x]--c\na[y]<->b[x]\n");
    assert_eq!(lines(&m), ["a[x]>b[x]", "b[x]>c", "a[y]>b[y]", "b[y]>c", "a[x]>c", "a[y]>b[x]"]);
}
