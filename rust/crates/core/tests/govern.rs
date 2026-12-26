//! Rules, waivers, controls and access.

mod common;
use common::*;
use mermarch_core::access::readers;
use mermarch_core::register::table;
use mermarch_core::{CompileOptions, Compiled, Date, Severity, compile_with};

fn on(src: &str, today: Option<&str>) -> Compiled {
    let options = CompileOptions { today: today.map(|d| Date::read(d).unwrap()), ..Default::default() };
    compile_with("t", src, &example, &options)
}

const GOLD: &str = "class pii \"P\" { }\ngold = group { contacts = dataset \"Contacts\" { tone gold; email: string { class pii }; id: int }\n fine = dataset { tone gold; mail: string { class pii } } }\n\
    pol = policy\ngold.fine -[governed_by]-> pol\n\
    rule pii_in_gold \"Personal data in gold needs a policy\" {\n for c in every column where c has pii and c.dataset.tone == gold\n needs c.dataset governed_by policy\n says \"{c} holds personal data in gold with no policy.\"\n}\n";

#[test]
fn rules_find_what_breaks_them() {
    let c = on(GOLD, None);
    assert!(!c.failed());
    assert_eq!(say(&c.problems), "t:2: gold.contacts.email holds personal data in gold with no policy, which breaks the rule `pii_in_gold` [E810]");
    assert_eq!(c.model.findings[0].on.as_ref().unwrap().path, "gold.contacts.email");
    let c = on(
        "a = app\nb = app { owner x }\nrule owned \"Everything has an owner\" { for a in every app; needs a.owner != \"\"; severity warning }\nrule none { for a in every app where a.name == b }\n",
        None,
    );
    let got: Vec<_> = c.problems.iter().map(|p| (p.code, p.severity, p.message.as_str())).collect();
    assert_eq!(got.last(), Some(&("E810", Severity::Error, "`b` breaks the rule `none`")));
    // A fault in a rule is said once, and isn't a finding.
    let c = on("a = app\nb = app\nrule r { for a in every app; needs a.nope == 1 }\nwaive r on a { because x; by y; until \"2030-01-01\" }\n", None);
    assert_eq!((c.problems.len(), c.model.findings.len()), (1, 0), "{}", say(&c.problems));
}

#[test]
fn waivers_run_out() {
    let waive = |on: &str, body: &str| format!("{GOLD}waive pii_in_gold on {on} {{ {body} }}\n");
    let whole = "because \"Consented\"; by \"Privacy officer\"; until \"2027-06-30\"";
    for target in ["gold.contacts.email", "gold.contacts.EMAIL", "gold.contacts", "gold"] {
        let c = on(&waive(target, whole), Some("2027-06-30"));
        assert_eq!(say(&c.problems), "", "{target}");
        assert_eq!(c.model.findings[0].waiver, Some(0));
    }
    let late = say(&on(&waive("gold", whole), Some("2027-07-01")).problems);
    expect(&late, "[E810]", "");
    expect(&late, "the waiver of `pii_in_gold` on `gold` ended on 2027-06-30. Fix what it allowed, or agree a new date [E812]", "");
    assert_eq!(say(&on(&waive("gold", whole), None).problems), "", "without a date, none has ended");
    for (target, body, want) in [
        ("gold", "by x; until \"2027-06-30\"", "needs `because`, a reason [E811]"),
        ("gold", "because x", "needs `by`, who approved it and `until`, an end date [E811]"),
        ("gold.contacts.id", whole, "nothing on `gold.contacts.id` breaks the rule `pii_in_gold`, so take this waiver out [W813]"),
        ("gold.fine", whole, "nothing on `gold.fine` breaks the rule"),
        ("gold.old.email", whole, "nothing on `gold.old.email` breaks the rule"),
    ] {
        expect(&say(&on(&waive(target, body), Some("2027-01-01")).problems), want, body);
    }
    // An environment that leaves the target out leaves the waiver nothing to do.
    let gone = waive("gold.contacts", whole) + "environment e { without gold.contacts }\nuse e\n";
    assert_eq!(say(&on(&gone, None).problems), "");
}

#[test]
fn controls_list_their_gaps() {
    let src = format!(
        "{GOLD}vault = secret \"Vault\" {{ status planned }}\nrule fine {{ for a in every person }}\nwaive pii_in_gold on gold.contacts {{ because a; by b; until \"2027-06-30\" }}\n\
        control a \"Data masking\" {{ framework \"ISO 27001\"; clause \"A.8.11\"; owner \"CISO\"; evidence pii_in_gold, vault, fine }}\ncontrol b \"Empty\" {{ }}\n"
    );
    let c = on(&src, None);
    expect(&say(&c.problems), "the control `b` has no evidence. Name a rule or an element with `evidence` [W820]", "");
    let t = table(&c.model, "controls").unwrap();
    expect(&t, "| ISO 27001 | A.8.11 | Data masking | CISO | rule `` pii_in_gold ``, ".replace("`` pii_in_gold ``", "`pii_in_gold`").as_str(), "");
    expect(&t, "`pii_in_gold` is waived on `gold.contacts` until 2027-06-30, `vault` is planned |", "");
    expect(&t, "| Empty | - | - | No evidence |", "");
    let t = table(&on(&src.replace("waive pii", "# "), None).model, "controls").unwrap();
    expect(&t, "`pii_in_gold` is broken in 1 place", "");
}

#[test]
fn requirements_list_their_gaps() {
    let m = model(
        "r1 = requirement \"Fast\" { rpo 1h }\nr2 = goal \"Cheap\"\na = app \"A\"\nb = app \"B\"\nr1 -[applies_to]-> a\nb -[satisfies]-> r1\nd = decision \"Use B\" { addresses r1; choose \"Use B\" }\n",
    );
    let t = table(&m, "requirements").unwrap();
    expect(&t, "| Fast | rpo 1h | A | Use B | B | - |", "");
    expect(&t, "| Cheap | - | - | - | - | Nothing meets it, Applies to nothing |", "");
}

const PEOPLE: &str = "alice = person\nbob = person\nops = team { carol = person }\nreaders = role\nanalysts = role\nempty = role\n\
    alice -[member_of]-> analysts\nanalysts -[member_of]-> readers\nreaders -[member_of]-> analysts\nops -[member_of]-> readers\n\
    lake = group { raw = dataset { tone bronze }; sales = dataset \"Sales\" { tone gold } }\n";

#[test]
fn access_goes_through_roles_and_containers() {
    let c = on(&format!("{PEOPLE}readers -[grants]-> lake.sales \"read only\"\nempty -[grants]-> lake\nbob -[grants]-> lake.sales\n"), None);
    let m = &c.model;
    let who = |path: &str| {
        let mut all: Vec<String> = readers(m, m.find(path).unwrap())
            .unwrap()
            .iter()
            .map(|r| {
                let through: Vec<_> = r.through.iter().map(|i| m[*i].path.as_str()).collect();
                format!("{} [{}] {} {}", m[r.who].path, through.join(" "), m[r.on].path, r.label)
            })
            .collect();
        all.sort();
        all
    };
    assert_eq!(
        who("lake.sales"),
        ["alice [analysts readers] lake.sales read only", "bob [] lake.sales ", "empty [] lake ", "ops [readers] lake.sales read only", "ops.carol [readers] lake.sales read only"]
    );
    assert_eq!(who("lake.raw"), ["empty [] lake "]);
    assert_eq!(who("lake").len(), 5, "parts count, and say which part");
    let told = say(&c.problems);
    expect(&told, "`lake.sales` is granted straight to `bob`. Grant it to a role, and let them join with `bob -[member_of]-> role` [W830]", "");
    expect(&told, "`empty` is granted `lake`, which holds the bronze dataset `lake.raw`. Bronze data is raw, so grant silver or gold instead [W831]", "");
    assert_eq!(c.problems.len(), 2, "{told}");
    let t = table(m, "access").unwrap();
    expect(&t, "| lake and everything in it | empty | - | Nobody yet |", "");
    expect(&t, "| Sales | readers | read only | ", "");
    let none = on(PEOPLE, None);
    assert!(readers(&none.model, none.model.find("lake").unwrap()).unwrap().is_empty() && none.problems.is_empty(), "{}", say(&none.problems));
}

#[test]
fn a_bare_setting_means_it_is_set() {
    let kinds = "kind t : dataset { steward: text; open: yes_no; size: number }\n";
    let hits = |set: &str, test: &str| {
        let c = on(&format!("{kinds}p = policy\nd = t {{ {set} }}\ne = t\nd -[governed_by]-> p\nrule r {{ for x in every t; needs {test} }}\n"), None);
        assert!(!c.failed(), "{}", say(&c.problems));
        !c.model.findings.iter().any(|f| f.on.as_ref().unwrap().path == "d")
    };
    for (set, test, want) in [
        ("owner \"Data team\"", "x.owner", true),
        ("", "x.owner", false),
        ("steward no", "x.steward", true),
        ("size 0", "x.size", true),
        ("tag a", "x.tags", true),
        ("", "x.tags", false),
        ("open yes", "x.open", true),
        ("open no", "x.open", false),
        ("", "x.open", false),
        ("", "x.governed_by", true),
        ("", "x.parent", false),
        ("", "x", true),
        ("owner a", "x.owner and not x.steward", true),
    ] {
        assert_eq!(hits(set, test), want, "{set:?} {test}");
    }
    // A word that names nothing is usually a typo.
    let c = on("d = dataset\nrule r { for x in every dataset; needs owner }\n", None);
    assert!(say(&c.problems).contains("`owner` isn't yes or no") && say(&c.problems).contains("E227"), "{}", say(&c.problems));
}

#[test]
fn a_decision_is_joined_to_what_it_is_for() {
    let c = on(
        "r = requirement\nd = dataset { x: int; y: int }\nadr = decision { addresses r, d.x, d.y; choose \"Accept it\" }\nrule settled { for q in every requirement; needs q addressed_by decision }\n",
        None,
    );
    assert_eq!(say(&c.problems), "");
    assert_eq!(lines(&c.model), ["adr>r", "adr>d"]);
    assert!(c.model.edges.iter().all(|e| e.relation == "addresses" && e.line == mermarch_core::kinds::Line::Operations));
    assert!(say(&on("r = requirement\nadr = decision\nadr -[addresses]-> r\n", None).problems).contains("`adr1 = decision { addresses nfr4 }`"));
}
