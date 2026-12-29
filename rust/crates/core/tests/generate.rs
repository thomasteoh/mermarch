//! Patterns, decisions, `eject` and `explain`.

mod common;
use common::*;
use mermarch_core::eject::eject;
use mermarch_core::explain::explain;
use mermarch_core::{CompileOptions, Compiled, Origin, Severity, compile_with};
use serde_json::Value;

const DESIGN: &str = "nfr4 = requirement \"Recover quickly\" { rto 4h; rpo 1h }\n\
    nfr5 = requirement \"Keep going\" { rpo 1d }\n\
    data = group \"Data\" { owner ops; orders = azure.sql_database \"Orders\"; stock = azure.sql_database \"Stock\" }\n\
    nfr4 -[applies_to]-> data.orders\nnfr4 -[applies_to]-> data.stock\n";
const PATTERNS: &str = "pattern geo \"Geo-replicated SQL\" {\n  for r in every requirement where r.rpo <= 1h\n  for d in r.applies_to where d is azure.sql_database\n  cost high\n  downside \"Twice the cost\"\n\
      make {\n    failover[d] = azure.sql_database \"Failover for {d.label}\"\n    d -[data]-> failover[d]\n    failover[d] -[satisfies]-> r\n  }\n}\n\
    pattern backup \"Nightly backups\" {\n  for r in every requirement where r.rpo <= 1d\n  cost low\n  make { vault[r] = storage; vault[r] -[satisfies]-> r }\n}\n";

fn read_all(parts: &[&str]) -> Compiled {
    compile_with("t", &parts.concat(), &example, &CompileOptions::default())
}
/// The codes and words of every problem.
fn told(parts: &[&str]) -> String {
    say(&read_all(parts).problems)
}

#[test]
fn nothing_is_made_until_someone_chooses() {
    let c = read_all(&[DESIGN, PATTERNS]);
    assert!(!c.failed(), "it still draws");
    let codes: Vec<_> = c.problems.iter().map(|p| (p.code, p.severity, p.at.line)).collect();
    assert_eq!(codes, [("E801", Severity::Error, 1), ("E801", Severity::Error, 2)]);
    expect(
        &c.problems[0].message,
        "`nfr4` has no decision yet, and `geo` (cost high, downside: Twice the cost) and `backup` (cost low) fit. Add a `decision` with `addresses nfr4` and `choose geo`",
        "",
    );
    expect(&c.problems[1].message, "and `backup` (cost low) fits", "");
    let open = at(&c.model, "open_decision[nfr4]");
    assert_eq!(
        (open.kind.as_str(), &*open.label, &*open.detail, open.status.unwrap().word()),
        ("decision", "Decide: Recover quickly", "Geo-replicated SQL or Nightly backups", "planned")
    );
    assert!(matches!(&open.origin, Origin::Inferred { .. }));
    assert!(lines(&c.model).contains(&"open_decision[nfr4]>nfr4".to_string()));
    assert!(!c.model.elements.iter().any(|e| e.origin.is_generated()));
}

#[test]
fn a_decision_makes_what_it_chooses() {
    let c = read_all(&[
        DESIGN,
        PATTERNS,
        "adr1 = decision { addresses nfr4; choose geo; over backup; because \"Tests took 6 hours\" }\nadr2 = decision { addresses nfr5; choose \"Accept the risk\" }\n",
    ]);
    assert_eq!(say(&c.problems), "");
    let m = &c.model;
    let made = at(m, "failover[data.orders]");
    assert_eq!((&*made.label, made.origin.decision()), ("Failover for Orders", Some("adr1")));
    let Origin::Generated { from, at: span, .. } = &made.origin else { panic!() };
    assert_eq!((from.as_str(), span.line), ("geo", 22));
    assert!(m.find("vault[nfr4]").is_none() && m.find("vault[nfr5]").is_none() && m.find("open_decision[nfr5]").is_none());
    let e = explain(m, m.find("failover[data.orders]").unwrap(), &|f| format!("{f}.mermarch"));
    let chain: Vec<_> = e.chain.iter().map(|c| format!("{} {} {} {}", c.what, c.id, c.why, c.at)).collect();
    assert_eq!(
        chain,
        [
            "element failover[data.orders]  t.mermarch:12",
            "pattern geo cost high, downside: Twice the cost t.mermarch:6",
            "decision adr1 Tests took 6 hours t.mermarch:22",
            "requirement nfr4 rpo 1h, rto 4h t.mermarch:1",
        ]
    );
}

#[test]
fn faulty_decisions_are_named() {
    for (decision, want) in [
        ("adr = decision { addresses nfr4; choose geoo }", "the decision `adr` chooses `geoo`, and there's no pattern called that, did you mean `geo`? [E803]"),
        (
            "adr = decision { addresses nfr4; choose geo; over postgres }",
            "turns down `postgres`, and there's no pattern called that. An option that isn't a pattern goes in quotes",
        ),
        ("adr = decision { choose geo }", "so it needs `addresses` and the names of what it's for [E804]"),
        (
            "adr = decision { addresses nfr5; choose geo }",
            "the decision `adr` is out of date, because `geo` doesn't apply to `nfr5`. Choose again, or change what it addresses [E802]",
        ),
        ("adr = decision { addresses nfr4, nfr5; choose geo }", "out of date, because nothing it chooses applies to `nfr5` [E802]"),
        (
            "adr = decision { addresses nfr9; choose geo }",
            "the decision `adr` addresses something that isn't here, because nothing here is called `nfr9`, did you mean `nfr4`? [E802]",
        ),
        ("adr = decision { addresses nfr4; choose geo; over geo }", "`adr` chooses `geo`, and also turns it down"),
        ("adr = decision { addresses nfr4; choose geo }\nold = decision { addresses nfr4; choose backup; over geo }", "`adr` chooses `geo`, and `old` turns it down"),
        ("adr = decision \"Later\" { addresses nfr4 }", "the decision `adr` hasn't chosen anything for `nfr4` yet"),
    ] {
        let c = read_all(&[DESIGN, PATTERNS, decision]);
        expect(&say(&c.problems), want, decision);
        assert!(!c.failed(), "{decision}");
    }
    let m = read_all(&[DESIGN, PATTERNS, "adr = decision { addresses nfr4 }"]).model;
    assert!(at(&m, "adr").status.is_some() && m.find("open_decision[nfr4]").is_none());
    // Someone may have used the name.
    assert!(!told(&[DESIGN, PATTERNS, "open_decision[\"nfr4\"] = app"]).contains("E208"));
    // An environment without the requirement has nothing to decide.
    let c =
        read_all(&[DESIGN, PATTERNS, "adr = decision { addresses nfr4; choose geo }\nsome = decision { addresses nfr5; choose backup }\nenvironment e { without nfr4 }\nuse e\n"]);
    assert_eq!(say(&c.problems), "");
}

#[test]
fn clashing_names_say_what_to_do() {
    let one = "pattern p { for d in every database; make { spare = app } }\nx = decision { addresses data.orders, data.stock; choose p }\n";
    expect(&told(&[DESIGN, one]), "`p` makes `spare` more than once, so give it a key for each match, such as `spare[x]` [E806]", one);
    let two = "pattern p { for d in every database; make { data = app } }\nx = decision { addresses data.orders; choose p }\n";
    expect(&told(&[DESIGN, two]), "`data` is already declared", two);
    let three = "pattern p { for d in every database; make { spare[d] = app } }\npattern q { for d in every database; make { spare[d] = app } }\nx = decision { addresses data.orders; choose p, q }\n";
    expect(&told(&[DESIGN, three]), "`spare[data.orders]` is already declared", three);
}

#[test]
fn patterns_see_only_what_people_declared() {
    let src = "a = app\npattern p { for x in every app; make { b[x] = app } }\nd = decision { addresses a; choose p }\n";
    let m = model(src);
    assert!(m.find("b[a]").is_some() && m.elements.len() == 4);
    // A pattern with nothing to be about still waits for a decision.
    let names = "pattern p { for n in [\"x\", \"y\"]; make { made[n] = app } }\n";
    expect(&told(&["a = app\n", names]), "nobody has chosen the pattern `p` yet", names);
    assert!(model(&format!("a = app\n{names}d = decision {{ choose p }}\n")).find("made[y]").is_some());
}

/// The model without who made what, and in the order of the names.
fn bare(c: &Compiled) -> Value {
    fn clean(v: &mut Value) {
        match v {
            Value::Object(o) => {
                ["at", "origin", "letter"].iter().for_each(|k| drop(o.remove(*k)));
                o.values_mut().for_each(clean);
            }
            Value::Array(l) => l.iter_mut().for_each(clean),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(&c.model).unwrap();
    ["patterns", "decisions", "rules"].iter().for_each(|k| drop(v.as_object_mut().unwrap().remove(*k)));
    clean(&mut v);
    v["elements"].as_array_mut().unwrap().sort_by_key(|e| e["id"].to_string());
    v
}

#[test]
fn ejected_source_makes_the_same_model() {
    let setup = "columns \"One\", \"Two\"\nbands \"Top\", \"Low\"\nref book \"A \\{book}\" \"https://example.com\"\nterm money \"Money\" { means m }\nentity client \"Client\" { key id }\nclass pii \"P\" { }\n\
        lake = group \"Lake\" { \"odd name\" = dataset { \"a b\": string; id: int } }\nnfr = requirement\nstyle hot { look bar }\n\
        module box2 { given of: element; given n: number { default 2 }; inner = group { leaf = app \"L {n} of {of.label}\"; leaf -> of { weight 3 } }\n side = app; inner -[calls]-> side }\n";
    let pattern = "pattern everything \"All of it\" {\n for r in every requirement\n for d in every dataset\n make {\n\
        copy[d] = dataset \"**Copy** of `{d.label}` $x^2$[^book]\" \"plain \\*star\\* \\{brace} \\\"q\\\" back\\\\slash\" {\n\
          id: int key -> client { balance yes; from d.\"a b\", lake; how \"sum(\\{x})\"; masks pii }\n \"odd col\": decimal(18, 2) { unit \"$\"; means money; values \"a\", \"b, c\"; class pii; null \"none\"; watermark yes }\n\
          tip \"*tip*\"; meta \"$5 \\{m} $a{b}$\"; tone gold; status unconfirmed; owner me; domain \"D\"; layer platform; tag t1, \"t 2\"; class pii; grain id; look bar; shape cut; style hot; ref book; at \"Two\", \"Low\"; icon \"azure/x\"; retention 30d; picture \"./p.png\"; alt \"A p\" }\n\
        \"let\" = group \"Let\" { layout grid 2; \"a.b\"[\"k y\"] = app; sum = metric { formula \"SUM( x )\"; means money; unit AUD }; row \"a.b\"[\"k y\"], sum }\n\
        free = box { anything \"x {d.name}\"; many [\"a\", \"b\"]; one [\"z\"] }\n\
        mod = box2 { of d; n 5; label \"Mod\" }\nif 1 < 2 { for i in [\"p\", \"q\"] { each[i] = app { public_name \"x\" } } }\nstore = azure.storage_account { replication GRS }\n\
        copy[d] <-[writes]-> store \"~~both~~ *ways*\" { volume \"40 GB/day\"; tip t; status planned }\n\"let\".\"a.b\"[\"k y\"] -- free { head circle }\nd <- free { head none; tail bar; volume \"1.5 MB/day\" }\nfree <-> store\nbare_box -> store\n\
        term vip \"V \\{x}\" { means \"a \\\"b\\\"\"; owner me; also v, \"v i p\" }\nterm plain\nclass secret \"S\" { means \"Hush\"; owner me }\n\
        entity \"trade buyer\" : client \"Trade\" { means \"On account\"; domain Sales }\nentity visit \"Visit\" { key \"visit no\", day; owner me }\nentity stay : visit\n\
        client -[makes \"one to many\"]-> visit { means \"At the \\{gate}\" }\nvisit -> \"trade buyer\"\nstay <- client \"looks after\"\nvisit -[\"one to one\"]-> stay\n } }\n";
    let pattern = pattern.replace(" { public_name \"x\" }", "");
    let before = read_all(&[setup, &pattern, "adr = decision { addresses nfr; choose everything }\nafter = app\n"]);
    assert!(!before.failed(), "{}", say(&before.problems));
    assert!(before.problems.iter().all(|p| !p.code.starts_with('E')), "{}", say(&before.problems));
    let text = eject(&before.model, "everything").unwrap();
    assert!(text.starts_with("# From the pattern `everything`, which `adr` chose."), "{text}");
    let after = read_all(&[setup, "adr = decision { addresses nfr; choose \"All of it, written out\" }\nafter = app\n", &text]);
    assert!(!after.failed(), "{}\n{text}", say(&after.problems));
    let (a, b) = (bare(&before), bare(&after));
    for (x, y) in a["elements"].as_array().unwrap().iter().zip(b["elements"].as_array().unwrap()) {
        assert_eq!(x, y, "\n{text}");
    }
    assert_eq!(a, b, "\n{text}");
    // What the page draws is styled the same too.
    for e in &before.model.elements {
        if e.origin.is_generated() {
            let other = at(&after.model, &e.path);
            assert_eq!((&e.label, &e.detail, &e.tip, &e.style), (&other.label, &other.detail, &other.tip, &other.style));
        }
    }
    assert_eq!(before.model.rules.len(), after.model.rules.len());
    assert!(eject(&before.model, "everythin").unwrap_err().contains("did you mean `everything`?"));
    let open = read_all(&[setup, &pattern]);
    assert!(eject(&open.model, "everything").unwrap_err().contains("hasn't made anything"));
    // A module inside a pattern keeps the whole chain.
    let e = explain(&before.model, before.model.find("mod.inner.leaf").unwrap(), &|f| f.into());
    assert_eq!(e.chain.iter().map(|c| c.what).collect::<Vec<_>>(), ["element", "module", "pattern", "decision", "requirement"]);
}
