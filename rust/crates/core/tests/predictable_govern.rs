//! Roles inside roles, what a waiver covers, rules with nothing to check, and
//! which `only` counts.

mod common;
use common::*;
use mermarch_core::theme::Theme;
use mermarch_core::{CompileOptions, compile, compile_with};

fn told(src: &str) -> String {
    say(&read(src).problems)
}

const ROLES: &str = "gold = dataset \"Gold\"\nanalysts = role\ntemps = role\nsam = person\nkim = person\ncrew = team { lee = person }\n\
    temps -[member_of]-> analysts\nsam -[member_of]-> temps\nkim -[member_of]-> analysts\ncrew -[member_of]-> temps\nanalysts -[grants]-> gold\n";

/// The paths a rule finds, in order.
fn found(lines: &str) -> Vec<String> {
    let c = read(&format!("{ROLES}rule r {{\n{lines}\nsays \"{{x.path}}\"\n}}"));
    let mut out: Vec<String> = c.model.findings.iter().map(|f| f.says.clone()).collect();
    assert!(!out.is_empty() || c.problems.is_empty(), "{lines}: {}", say(&c.problems));
    out.sort();
    out
}

#[test]
fn rules_see_roles_inside_roles() {
    assert_eq!(found("for x in analysts.members"), ["crew", "crew.lee", "kim", "sam", "temps"]);
    assert_eq!(found("for x in crew.members"), ["crew.lee"]);
    assert_eq!(found("for x in sam.member_of"), ["analysts", "temps"]);
    assert_eq!(found("for x in crew.lee.member_of"), ["analysts", "crew", "temps"]);
    // The inner role has what the outer one has, and people aren't listed.
    assert_eq!(found("for x in gold.granted_to"), ["analysts", "temps"]);
    assert_eq!(found("for x in temps.grants"), ["gold"]);
    assert!(found("for x in sam.grants").is_empty());
    assert_eq!(found("for x in every person where x member_of analysts"), ["crew.lee", "kim", "sam"]);
}

#[test]
fn roles_in_a_circle_end() {
    let c = "a = role\nb = role\nd = dataset\na -[member_of]-> b\nb -[member_of]-> a\nb -[grants]-> d\n";
    let c = read(&format!("{c}rule r {{ for x in d.granted_to where count(x.members) == 1 and count(x.grants) == 1; says \"{{x.path}}\" }}"));
    let mut all: Vec<_> = c.model.findings.iter().map(|f| f.says.as_str()).collect();
    all.sort_unstable();
    assert_eq!(all, ["a", "b"]);
}

const PAIR: &str = "lake = group { t = dataset; c = dataset { x: int } }\npeople = group { r = role }\npeople.r -[grants]-> lake.t\n\
    rule open { for d in every dataset; for r in d.granted_to }\n";

#[test]
fn a_waiver_on_a_container_is_for_what_the_problem_is_about() {
    let waive = |on: &str| told(&format!("{PAIR}waive open on {on} {{ because \"x\"; by \"y\"; until \"2030-01-01\" }}"));
    assert_eq!(waive("lake"), "");
    assert_eq!(waive("lake.t"), "");
    // Naming the other thing itself says which one is meant.
    assert_eq!(waive("people.r"), "");
    let other = waive("people");
    assert!(other.contains("breaks the rule `open`") && other.contains("this waiver allows nothing"), "{other}");
    let near = told("d = dataset { x: int }\nrule r { for k in every column; needs k.unit }\nwaive r on d { because \"x\"; by \"y\"; until \"2030-01-01\" }");
    assert_eq!(near, "");
}

#[test]
fn a_rule_with_nothing_to_check_says_so() {
    let nothing = "the rule `r` checks nothing, because its first `for` line matches nothing here [W814]";
    for (src, warns) in [
        ("a = app\nrule r { for d in every database; needs d.owner }", true),
        ("a = app\nrule r { for d in every database where d.owner }", true),
        ("a = app\nrule r { for x in every app where x.owner; needs x.detail }", true),
        // The `where` is the test, and nothing failing it is good news.
        ("a = app\nrule r { for x in every app where x.owner }", false),
        // The second line is often what a rule hopes not to find.
        ("a = person\nrule r { for p in every person; for d in p.grants; needs d.owner }", false),
        // An environment may add one, and a library has no elements.
        ("a = app\nenvironment e { b = database }\nrule r { for d in every database; needs d.owner }", false),
        ("rule r { for d in every database; needs d.owner }", false),
    ] {
        assert_eq!(told(src).contains(nothing), warns, "{src}: {}", told(src));
    }
    let shared = |p: &str| (p == "rules.mermarch").then(|| "rule r { for d in every database; needs d.owner }".to_string());
    assert!(compile("test", "include \"rules.mermarch\"\na = app", &shared).problems.is_empty());
}

#[test]
fn live_is_the_status_of_a_card_without_one() {
    let mut m = read("a = app\nb = app { status planned }\nc = group { d = app }\ne = group { status live; f = app }\nstyle status live { fill \"#112233\" }").model;
    let t = Theme { rules: m.ask.styles.to_vec(), ..Theme::default() };
    mermarch_core::theme::dress(&mut m, &t);
    let filled: Vec<&str> = m.elements[1..].iter().filter(|e| e.paint.fill.to_string().to_uppercase().contains("112233")).map(|e| e.path.as_str()).collect();
    assert_eq!(filled, ["a", "c.d", "e", "e.f"]);
}

#[test]
fn the_nearest_only_counts() {
    let base = "a = app\nb = app\nc = app\nonly a\nonly b\nenvironment e { only c }\nview v { use e }\nview w { use e; only a }";
    let shared = |p: &str| (p == "base.mermarch").then(|| base.to_string());
    let names = |src: &str, env: Option<&str>, view: Option<&str>| {
        let o = CompileOptions { env: env.map(Into::into), view: view.map(Into::into), ..Default::default() };
        let c = compile_with("test", src, &shared, &o);
        assert_eq!(say(&c.problems), "");
        c.model.ask.only.iter().map(|i| c.model[*i].path.clone()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(names(base, None, None), "a b");
    assert_eq!(names(base, Some("e"), None), "c");
    assert_eq!(names(base, None, Some("v")), "c");
    assert_eq!(names(base, None, Some("w")), "a");
    let main = "include \"base.mermarch\"\n";
    assert_eq!(names(main, None, None), "a b");
    assert_eq!(names(&format!("only c\n{main}"), None, None), "c");
    assert_eq!(names(&format!("{main}only all\n"), None, None), "");
}
