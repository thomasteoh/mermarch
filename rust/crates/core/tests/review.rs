//! Answers that used to be wrong without saying so.

mod common;
use common::*;
use mermarch_core::compile;

fn run(src: &str) -> mermarch_core::Compiled {
    compile("t", src, &example)
}

/// The elements that break a rule with this test.
fn breaks(design: &str, needs: &str) -> Vec<String> {
    let c = run(&format!("{design}\nrule r {{ for d in every any; needs {needs} }}\n"));
    let odd: Vec<_> = c.problems.iter().filter(|p| p.code != "E810").map(|p| format!("{}: {}", p.code, p.message)).collect();
    assert!(odd.is_empty(), "{needs}: {odd:?}");
    let mut all: Vec<_> = c.model.findings.iter().map(|f| f.on.as_ref().unwrap().path.clone()).collect();
    all.sort();
    all
}

fn codes(src: &str) -> Vec<&'static str> {
    run(src).problems.iter().map(|p| p.code).collect()
}

#[test]
fn true_is_yes() {
    let d = "kind shop.box : app { public: yes_no }\na = shop.box { public yes }\nb = shop.box { public no }";
    assert_eq!(breaks(d, "d.public == true"), ["b"]);
    assert_eq!(breaks(d, "d.public != true"), ["a"]);
}

#[test]
fn a_setting_said_twice_is_an_error() {
    for body in ["owner x; owner y", "tone gold; tone bronze"] {
        assert_eq!(codes(&format!("a = dataset {{ {body} }}\n")), ["E206"], "{body}");
    }
    let c = run("class pii { }\nclass fin { }\nt = dataset { x: int { class pii; class fin } }\n");
    assert_eq!((c.problems.len(), c.model.elements.iter().find(|e| e.path == "t").unwrap().fields[0].classes.len()), (0, 2), "{}", say(&c.problems));
    assert_eq!(codes("t = dataset { x: int { unit a; unit b } }\n"), ["E206"]);
}

#[test]
fn an_element_is_live_when_nobody_says() {
    let d = "a = app\nb = app { status planned }";
    assert_eq!(breaks(d, "d.status == live"), ["b"]);
    assert_eq!(breaks(d, "d.status != live"), ["a"]);
    assert_eq!(breaks(d, "d.status"), ["a"]);
    assert_eq!(breaks(d, "d has status"), ["a"]);
}

#[test]
fn has_sees_ordinary_settings() {
    let d = "a = dataset { owner x; tone gold; email: string key }\nb = dataset";
    for t in ["d has owner", "d has tone", "d.columns has email", "d has email"] {
        assert_eq!(breaks(d, t), ["b"], "{t}");
    }
    let c = run(&format!("{d}\nrule r {{ for c in every column; needs c has unit }}\nrule k {{ for c in every column; needs c.key == yes }}\n"));
    assert_eq!(c.model.findings.len(), 1, "{}", say(&c.problems));
}

#[test]
fn a_line_to_a_container_reads_what_is_in_it() {
    let d = "g = group { t = dataset }\na = app\nb = app\na -[reads]-> g";
    assert_eq!(breaks(d, "d.kind != app or d reads dataset"), ["b"]);
}

#[test]
fn versions_and_signs_compare() {
    let d = "a = app { version \"1.10\" }\nb = app { version \"1.9\" }";
    assert_eq!(breaks(d, "d.version == \"1.1\""), ["a", "b"]);
    assert_eq!(breaks(d, "d.version >= \"1.10\""), ["b"]);
    let d = "kind shop.box : app { temp: number }\na = shop.box { temp \"-18\" }\nb = shop.box { temp 4 }";
    assert_eq!(breaks(d, "d.temp < 0"), ["b"]);
}

#[test]
fn a_word_that_can_never_match_is_an_error() {
    for t in ["d.tone == glod", "d.status == liv", "d.layer == nowhere"] {
        assert!(codes(&format!("a = app\nrule r {{ for d in every any; needs {t} }}\n")).contains(&"E227"), "{t}");
    }
}

#[test]
fn a_property_cannot_hide_a_fact() {
    for name in ["path", "name", "parent", "tags", "columns", "inside", "kind"] {
        assert!(codes(&format!("kind shop.box : app {{ {name}: text }}\n")).contains(&"E601"), "{name}");
    }
}

#[test]
fn diff_says_when_a_check_changes() {
    let base = "let most = 5\na = app\nrule r { for d in every app; needs d.owner; severity error }\nwaive r on a { because x; by y; until \"2030-01-01\" }\n";
    let diff = |new: &str| {
        let d = mermarch_core::diff::diff(&run(base).model, &run(new).model);
        d.changes.len()
    };
    assert_eq!(diff(base), 0);
    for (from, to) in [("severity error", "severity warning"), ("needs d.owner", "needs d.name"), ("2030", "2031"), ("every app;", "every app where d.name != a;")] {
        assert_eq!(diff(&base.replace(from, to)), 1, "{from}");
    }
}

#[test]
fn a_decision_about_something_else_settles_nothing() {
    let base = "db = database\nr = requirement \"Fast\" { rpo 1h }\nr -[applies_to]-> db\npattern copy { for r in every requirement where r.rpo <= 1h; for d in r.applies_to; make { spare[d] = database } }\n";
    let open = |more: &str| codes(&format!("{base}{more}\n")).contains(&"E801");
    assert!(open("x = decision { addresses db; choose \"Postgres\" }"));
    assert!(!open("x = decision { addresses r; choose \"Accept the risk\" }"));
    assert!(!open("x = decision { addresses db; choose copy }"));
}

#[test]
fn only_an_environment_changes_a_decision() {
    let base = "r = requirement\nd = decision { addresses r; choose \"Plan A\"; because \"x\" }\n";
    let shared = codes(&format!("{base}extend d {{ because \"y\" }}\n"));
    assert_eq!(shared, ["E206"]);
    let c = run(&format!("{base}environment e {{ extend d {{ choose \"Plan B\"; because \"y\" }} }}\nuse e\n"));
    let d = &c.model.decisions[0];
    assert_eq!((d.choose.as_slice(), d.because.as_str()), (&["Plan B".to_string()][..], "y"), "{}", say(&c.problems));
}

#[test]
fn a_lost_source_is_reported() {
    let base = "a = dataset { x: int }\nb = dataset { y: int { from a.x } }\n";
    assert!(codes(&format!("{base}environment e {{ without a }}\nuse e\n")).contains(&"W708"));
    assert!(!codes(&format!("{base}environment e {{ without a, b }}\nuse e\n")).contains(&"W708"));
}

#[test]
fn a_metric_may_name_its_only_source() {
    let m = model(
        "term t \"T\" { means \"T\"; owner \"X\" }\ns = dataset\na = metric { formula \"sum(s.x)\"; means t }\nb = metric { formula \"sum(x)\"; means t }\ns -[data]-> a\ns -[data]-> b\n",
    );
    let all: Vec<_> = mermarch_core::meaning::review(&m).iter().map(|d| d.message.clone()).collect();
    assert!(all.is_empty(), "{all:?}");
}
