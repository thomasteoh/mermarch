//! Views, environments, layout, styles and themes do what they say, or say why not.

mod common;
use common::*;
use mermarch_core::kinds::*;
use mermarch_core::theme::{choose, dress};
use mermarch_core::{CompileOptions, Compiled, Model, ROOT, compile_with, parts, view};

const M: &str = "a = app \"A\"\nb = service \"B\"\na -> b\n";

fn options(env: Option<&str>, view: Option<&str>) -> CompileOptions {
    CompileOptions { env: env.map(Into::into), view: view.map(Into::into), ..Default::default() }
}
fn with(src: &str, env: Option<&str>, view: Option<&str>) -> Compiled {
    compile_with("test", src, &example, &options(env, view))
}
fn one(src: &str, view: &str) -> Model {
    let c = with(src, None, Some(view));
    assert!(!c.failed(), "{}\n{src}", say(&c.problems));
    c.model
}

/// What `check` finds beyond the file's own drawing.
fn others(src: &str) -> String {
    let c = read(src);
    assert!(!c.failed(), "{}\n{src}", say(&c.problems));
    let look = |m: &Model| match choose(m, None, None, &example) {
        Ok(t) => dress(&mut view::view(m, m.ask.depth), &t),
        Err(e) => e,
    };
    say(&parts("test", src, &example, &options(None, None), &c, &look))
}

#[test]
fn layout_in_a_view_stays_there() {
    let src = format!("{M}layout grid 3\nview v {{ layout grid 1 }}\nview w {{ only a }}\nview x {{ layout flow }}\n");
    let grid = |m: &Model| (m[ROOT].arrange, m[ROOT].cols);
    assert_eq!(grid(&model(&src)), (Some(Arrange::Grid), 3));
    assert_eq!(grid(&one(&src, "v")), (Some(Arrange::Grid), 1));
    assert_eq!(grid(&one(&src, "w")), (Some(Arrange::Grid), 3));
    assert_eq!(grid(&one(&src, "x")).0, Some(Arrange::Flow));
    // A grid without a number goes back to choosing its own.
}

#[test]
fn an_environment_can_leave_a_view_nothing() {
    let gone = "environment e { without b }\n";
    for (more, want) in [("only b", "the environment `e` leaves out everything `only` names"), ("focus b", "`b`"), ("trace b up", "`b`"), ("why b", "`b`")] {
        let c = with(&format!("{M}{gone}{more}\n"), Some("e"), None);
        assert!(c.failed(), "{more}");
        expect(&say(&c.problems), want, more);
        // The same in a named view leaves the rest alone.
        let src = format!("{M}{gone}view v {{ {more} }}\nview ok {{ only a }}\n");
        let c = with(&src, Some("e"), None);
        assert!(!c.failed(), "{more}: {}", say(&c.problems));
        assert!(!with(&src, Some("e"), Some("ok")).failed());
        let c = with(&src, Some("e"), Some("v"));
        assert!(c.failed(), "{more}");
        expect(&say(&c.problems), "the view `v` can't be drawn, because", more);
    }
    assert!(!with(&format!("{M}{gone}only a, b\n"), Some("e"), None).failed());
}

#[test]
fn check_reads_the_parts_not_drawn() {
    for (src, want) in [
        ("view v { theme nope }", "nope"),
        ("view v { style app { ink \"#EEEEEE\"; fill \"#FFFFFF\" } }", "E503"),
        ("environment e { extend a { ownr \"x\" } }", "in the environment `e`, did you mean `owner`?"),
        ("environment e { without qq }", "qq"),
        ("environment e { without b }\nview v { use e; focus b }", "the view `v` can't be drawn"),
        ("environment e { z = app \"Z\" }\nview v { use e; only z }", ""),
        ("environment e { without b }\nonly b", ""),
        ("view v { only a }\nview w { as layers }", ""),
    ] {
        let got = others(&format!("{M}{src}\n"));
        if want.is_empty() { assert_eq!(got, "", "{src}") } else { expect(&got, want, src) }
    }
    // Once is enough, however many places it's in.
    let got = others(&format!("{M}environment e {{ extend a {{ ownr \"x\" }} }}\nview v {{ use e }}\nview w {{ use e; only a }}\n"));
    assert_eq!(got.matches("ownr").count(), 1, "{got}");
}

#[test]
fn a_view_can_undo_what_the_file_asks() {
    let src = format!("{M}flow f \"F\" {{ a -> b \"x\" }}\nonly a\ndepth 1\nshow keys\nlines data\nview v {{ only all; depth all; show none; lines all }}\n");
    let src = src.replace("flow f \"F\" { a -> b \"x\" }\n", "");
    let m = one(&src, "v");
    let m0 = model(M);
    assert_eq!((m.ask.only.len(), m.ask.depth, m.ask.lines.len()), (m0.ask.only.len(), m0.ask.depth, m0.ask.lines.len()));
    assert_eq!(format!("{:?}", m.ask.show), format!("{:?}", m0.ask.show));
    assert_eq!(model(&src).ask.depth, 1);
    let m = model(&format!("{M}focus a\nview v {{ as flow }}\n"));
    assert_eq!(m.ask.focus, m.find("a"));
}

#[test]
fn a_view_with_a_theme_starts_clean() {
    let src = format!("{M}theme dark\ntheme {{ let accent = \"#123456\" }}\nview v {{ theme print }}\nview w {{ only a }}\n");
    let src = src.replace("let accent = \"#123456\"", "line data { color \"#E5B25A\" }");
    assert!(!read(&src).failed(), "{}", say(&read(&src).problems));
    let clean = one(&format!("{M}view v {{ theme print }}\n"), "v");
    let t = |m: &Model| format!("{:?}", choose(m, None, None, &example).unwrap());
    assert_eq!(t(&one(&src, "v")), t(&clean));
    assert_ne!(t(&one(&src, "w")), t(&one(&format!("{M}theme dark\nview w {{ only a }}\n"), "w")));
}

#[test]
fn a_view_goes_wrong_out_loud() {
    for (src, want) in [
        ("view v { as board }", "E214"),
        ("view v { as flow; as layers }", "`as` is already set at test:4"),
        ("view v { title \"x\"; title \"y\" }", "`title` is already set at test:4"),
        ("view v { use e; use f }\nenvironment e { without b }\nenvironment f { without a }", "`use` is already set at test:4"),
        ("environment e { without b }\nenvironment f { use e }\nuse f", "one environment can't bring in another"),
        ("view layers\nfocus a", "`focus` does nothing with `view layers`"),
        ("view v { as layers; focus a }", "`focus` does nothing with `as layers`"),
        ("focus a\nonly a", "`only` does nothing with `focus`"),
        ("focus a\ntrace b up", "W401"),
        ("focus a\nwhy b", "W401"),
        ("show none, keys", "`show none` lists nothing on the cards"),
        ("lines all, data", "`lines all` already shows every line"),
        ("view \"x\" { only a }", "the name of a view is one word without quotes"),
        ("extend a { layout grid 1 }", "`a` holds nothing"),
        ("d = decision \"D\" { addresses d; choose \"x\" }", "`d` can't address itself"),
    ] {
        let src = format!("{M}{src}\n");
        expect(&say(&read(&src).problems), want, &src);
    }
    // These go together.
    for ok in ["view flow\nfocus a", "g = group \"G\" { layout grid 1; x = app }", "only a\nonly b", "view v { only a; only b }"] {
        let c = read(&format!("{M}{ok}\n"));
        assert_eq!(say(&c.problems), "", "{ok}");
    }
    let m = model(&format!("{M}view flow\nfocus a\n"));
    assert_eq!((m.ask.view, m.ask.focus), (None, m.find("a")));
}

#[test]
fn nothing_left_to_draw_is_said() {
    for (src, blank) in [("only a\ndepth 1", false), ("only a", false), ("c = app\nonly c\ntrace b up", true)] {
        let m = model(&format!("{M}{src}\n"));
        assert_eq!(view::blank(&view::view(&m, m.ask.depth)).is_some(), blank, "{src}");
    }
}

#[test]
fn style_words_are_checked() {
    for (src, want) in [
        ("style status plannned { fill \"#112233\" }", "did you mean `planned`?"),
        ("style tone golden { fill \"#112233\" }", "golden"),
        ("style layer dat { fill \"#112233\" }", "did you mean `data`?"),
        ("style app { fill \"#112233\"; fill \"#445566\" }", "`fill` is already set at test:4"),
        ("theme { line data { color \"#58B0EE\"; color \"#112233\" } }", "`color` is already set at test:4"),
        ("interact { hover trace; hover trace }", "`hover` is already set at test:4"),
        ("style app, service { look bar }", "write `style app { ... }` and `style service { ... }`"),
        ("style kind app { look bar }", "write `style app { ... }`"),
    ] {
        let src = format!("{M}{src}\n");
        expect(&wrong(&src, "clean"), want, &src);
    }
    for ok in ["style status \"\" { look bar }", "style status live { look bar }", "style owner \"\" { look bar }", "style app { look bar }\nstyle app { look card }"] {
        assert_eq!(wrong(&format!("{M}{ok}\n"), "clean"), "", "{ok}");
    }
}

#[test]
fn an_unused_style_says_how_to_use_it() {
    let m = "a = app \"A\" { tag hot }\n";
    for (src, want) in [
        (
            "style storefront { look bar }",
            "nothing uses the style `storefront`. Write `style storefront` inside an element's braces to use it, or `style tag storefront { ... }` for a tag",
        ),
        ("style hot { look bar }", "It's a tag here, so write `style tag hot { ... }`"),
        ("style any { look bar }", "write `style all { ... }`"),
        ("style tag hoot { look bar }", "did you mean `hot`?"),
        ("style owner \"Ow\" { look bar }", "nothing has the owner `Ow`"),
    ] {
        let src = format!("{m}{src}\n");
        expect(&say(&read(&src).problems), want, &src);
    }
    let kit = Files::new(&[("kit.mermarch", "style loud { look bar }\nstyle tag zz { look bar }\n")]);
    for ok in [
        "extend a { style loud }\nstyle loud { look bar }",
        "style database { look bar }",
        "include \"kit.mermarch\"",
        "environment e { b = app { tag zz } }\nstyle tag zz { look bar }",
    ] {
        let c = mermarch_core::compile("test", &format!("{m}{ok}\n"), &kit);
        assert_eq!(say(&c.problems), "", "{ok}");
    }
    // A file of definitions is for others to include.
    assert!(!say(&read("style loud { look bar }\n").problems).contains("W501"));
}

#[test]
fn a_closed_container_takes_container_styles() {
    let src = "g = group \"G\" { x = app \"X\" }\nh = app \"H\"\nstyle containers { fill \"#FFEECC\" }\n";
    let (open, _) = dressed(src, "clean");
    let (shut, _) = dressed(&format!("{src}depth 1\n"), "clean");
    let fill = |m: &Model, p: &str| format!("{:?}", at(m, p).paint.fill);
    assert_eq!(fill(&open, "g"), fill(&shut, "g"));
    assert_ne!(fill(&shut, "g"), fill(&shut, "h"));
}

#[test]
fn a_style_icon_beats_the_kinds_own() {
    let src = "kind kk : app { icon \"server\" }\nk = kk \"K\"\no = kk \"O\" { icon \"lock\" }\nstyle kk { icon folder }\n";
    let (m, _) = dressed(src, "clean");
    assert_eq!((at(&m, "k").icon.as_str(), at(&m, "o").icon.as_str()), ("folder", "lock"));
}

#[test]
fn cards_of_entities_have_their_own_paint() {
    let src = "style dataset { fill \"#FFEECC\"; look bar }\nt = dataset \"T\" { cust_id: int key }\nentity cust \"Customer\" { key cust_id }\nview entities\n";
    let (m, _) = dressed(src, "clean");
    let card = m.cards.get("entity:cust").expect("a card");
    assert_ne!(format!("{:?}", card.fill), format!("{:?}", at(&m, "t").paint.fill));
    let (m, _) = dressed(&format!("{src}style entity {{ fill \"#DDEEFF\" }}\n"), "clean");
    assert_ne!(format!("{:?}", m.cards["entity:cust"].fill), format!("{:?}", card.fill));
}

#[test]
fn an_empty_owner_clears_the_one_handed_down() {
    let src = "g = group \"G\" { owner \"O\"; domain \"D\"; a = app \"A\" { owner \"\" }; b = app \"B\" { domain \"\" }; c = app \"C\" }\n";
    let m = model(src);
    let got = ["g.a", "g.b", "g.c"].map(|p| (at(&m, p).owner.as_str(), at(&m, p).domain.as_str()));
    assert_eq!(got, [("", "D"), ("O", ""), ("O", "D")]);
    // Rules see the same.
    let c = read(&format!("{src}rule r \"R\" {{\n  for e in every app\n  needs e.owner\n  says \"{{e}} has none\"\n}}\n"));
    assert_eq!(c.problems.len(), 1, "{}", say(&c.problems));
    expect(&say(&c.problems), "g.a has none", src);
}

#[test]
fn needed_text_cant_be_empty() {
    for (set, bad) in [("sku \"\"", true), ("sku \" \"", true), ("sku \"x\"", false)] {
        let c = read(&format!("kind k : app {{ sku: text {{ needed yes }} }}\nq = k {{ {set} }}\n"));
        assert_eq!(say(&c.problems).contains("E603"), bad, "{set}: {}", say(&c.problems));
    }
}

#[test]
fn a_kind_of_group_acts_like_one() {
    let with = |k: &str| {
        let src = format!("kind site : group {{ }}\ns = {k} \"S\" {{ x = app \"X\" }}\nd = dataset \"D\"\nr = requirement \"R\"\ns -> d\ns -[satisfies]-> r\n");
        let c = read(&src);
        (say(&c.problems), c.model.edges.iter().map(|e| e.relation.clone()).collect::<Vec<_>>())
    };
    assert_eq!(format!("{:?}", with("site")), format!("{:?}", with("group")));
}

#[test]
fn words_for_a_standalone_drawing_are_read_and_checked() {
    let src = format!("title \"T\"\ncaption \"C\"\nfooter \"One\" \"Two\"\nlegend right\nborder off\n{M}view v \"V\" {{ caption \"Mine\"; legend none; border on }}");
    let ask = with(&src, None, None).model.ask;
    assert_eq!((ask.caption.as_str(), &ask.footer[..], ask.legend, ask.border), ("C", &["One".to_string(), "Two".into()][..], Some(LegendAt::Right), Some(false)));
    let ask = one(&src, "v").ask;
    assert_eq!((ask.title.as_str(), ask.caption.as_str(), ask.footer.len(), ask.legend, ask.border), ("T", "Mine", 2, Some(LegendAt::None), Some(true)));
    // A word stays a word when something has the same name.
    let ask = with(&format!("let right = \"left\"\nlegend right\nborder on\n{M}"), None, None).model.ask;
    assert_eq!((ask.legend, ask.border), (Some(LegendAt::Right), Some(true)));
    for (line, want) in [
        ("legend rihgt", "bottom, top, left, right, none"),
        ("legend right\nlegend left", "already set"),
        ("caption How it works", "Text goes in double quotes"),
        ("caption", "needs a value"),
        ("border \"#0A6FB5\"", "theme clean { frame { border"),
        ("border yes", "on, off"),
        ("footer \"1\" \"2\" \"3\" \"4\" \"5\" \"6\" \"7\"", "6 texts"),
        ("theme { background \"#0A6FB5\" }", "write `paper"),
        ("theme { background clear }", "paper, none"),
        ("theme { frame { widht 2 } }", "width"),
        ("theme { frame { width 40 } }", "0.5 to 6"),
        ("theme { frame \"thick\" }", "write `frame {"),
        ("theme { frame { width 1; width 2 } }", "already set"),
        ("d = app \"D\" { legend right }", "top level"),
    ] {
        let c = read(&format!("{line}\n{M}"));
        let found = say(&c.problems);
        assert!(c.failed() && found.contains(want), "{line}: {found}");
    }
}

#[test]
fn a_theme_sets_the_frame_and_the_background() {
    let t = |src: &str, asked: Option<&str>| choose(&read(&format!("{src}\n{M}")).model, asked, None, &example).unwrap();
    let mine = "theme dark { background none; frame { border \"#0A6FB5\"; width 2; radius 8; margin 40 } }";
    let got = t(mine, None);
    assert_eq!((got.clear, got.frame.border.as_str(), got.frame.width, got.frame.radius, got.frame.margin), (true, "#0A6FB5", 2.0, 8.0, 40.0));
    let plain = t(mine, Some("print"));
    assert!(!plain.clear && plain.frame == Default::default(), "another theme replaces the drawing's own");
}
