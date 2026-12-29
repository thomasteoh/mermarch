//! Entities, what they have to do with each other, and whether the tables
//! agree.

mod common;
use common::*;
use mermarch_core::kinds::{End, Ratio, View};
use mermarch_core::{Model, ROOT, compile, diff::diff, meaning, register, theme, view};

const SHOP: &str = r#"entity party "Party" { means "Anyone we deal with"; owner "Data office" }
entity customer : party "Customer" { means "Someone who has bought"; key customer_id; domain "Sales" }
entity wholesale : customer "Wholesale buyer" { means "Buys on account" }
entity order "Order" { means "One purchase"; key order_id; domain "Sales" }
"#;

fn codes(src: &str) -> String {
    let c = read(src);
    let mut all: Vec<String> = c.problems.iter().map(|p| p.code.to_string()).collect();
    if !c.failed() {
        all.extend(meaning::review(&c.model).iter().map(|p| p.code.to_string()));
    }
    all.join(" ")
}

fn said(m: &Model) -> Vec<String> {
    m.relationships.iter().map(|r| format!("{} {} {} {}", r.from, r.verb, r.to, r.ratio.map_or("", Ratio::word)).trim().into()).collect()
}

#[test]
fn arrows_between_entities() {
    for (line, want) in [
        ("customer -[places \"one to many\"]-> order", "customer places order one to many"),
        ("customer -[places]-> order", "customer places order"),
        ("customer -[looks_after]-> order", "customer looks after order"),
        ("customer -[\"is billed for\" \"many to many\"]-> order", "customer is billed for order many to many"),
        ("customer -> order \"places\"", "customer places order"),
        ("order <- customer \"places\"", "customer places order"),
        // A relation between systems is only a verb here.
        ("customer -[reads]-> order", "customer reads order"),
        ("for v in [\"places\", \"cancels\"] { customer -[\"{v}\"]-> order }", "customer places order|customer cancels order"),
        ("customer -[places]-> order -[follows]-> order", "customer places order|order follows order"),
    ] {
        // Nothing depends on which comes first.
        for src in [format!("{SHOP}{line}\n"), format!("{line}\n{SHOP}")] {
            let m = model(&src);
            assert_eq!(said(&m).join("|"), want, "{src}");
            assert!(m.edges.is_empty() && m[ROOT].is_leaf(), "{src}");
        }
    }
}

#[test]
fn an_element_of_the_same_name_comes_first() {
    let drawn = format!("{SHOP}customer = dataset\norder = dataset\n");
    // Both are drawn, and data moving between them is what this has always meant.
    let m = model(&format!("{drawn}customer -> order\n"));
    assert_eq!((m.edges.len(), m.relationships.len()), (1, 0));
    let m = model(&format!("{drawn}customer -[data]-> order\n"));
    assert_eq!((m.edges.len(), m.relationships.len()), (1, 0));
    // Only entities can place each other.
    let m = model(&format!("{drawn}customer -[places]-> order\n"));
    assert_eq!((m.edges.len(), m.relationships.len()), (0, 1));
    let m = model(&format!("{drawn}customer -[data \"one to many\"]-> order\n"));
    assert_eq!((m.edges.len(), m.relationships.len()), (0, 1));
}

#[test]
fn what_is_wrong_with_entities() {
    for (line, want) in [
        ("customer -> till\n", "E222"),
        ("till = app\ncustomer -> till\n", "E229"),
        ("custmer -[places]-> order\n", "E222"),
        ("customer <-> order\n", "E229"),
        ("customer -- order\n", "E229"),
        ("customer -[places \"one to lots\"]-> order\n", "E205"),
        ("customer -[places]-> order \"buys\"\n", "E214"),
        ("customer -[places]-> order { weight 3 }\n", "E216"),
        ("customer -[places]-> order\ncustomer -[places \"one to many\"]-> order\n", "E208"),
        ("a = app\nb = app\na -[\"writes\"]-> b\n", "E219"),
        ("a = app\nb = app\na -[writes \"one to many\"]-> b\n", "E219"),
        ("a = app\nb = app\na -> b\ntrace t { a -[x \"one to many\"]-> b }\n", "E214"),
        ("entity lost : nobody \"Lost\" { key lost_id }\n", "E222"),
        ("entity me : me \"Me\"\n", "E229"),
        ("entity one : two\nentity two : three\nentity three : one\n", "E229"),
        ("entity a : party : c\n", "E103"),
        ("term x : y { means \"z\" }\n", "E103"),
        ("customer -> order\n", "W305"),
    ] {
        let got = codes(&format!("{SHOP}{line}"));
        assert_eq!(got, want, "{line}{:?}", read(&format!("{SHOP}{line}")).problems.iter().map(ToString::to_string).collect::<Vec<_>>());
    }
}

#[test]
fn kinds_of_entity_are_handed_what_they_dont_say() {
    // However they're ordered.
    let lines: Vec<&str> = SHOP.lines().collect();
    for order in [[0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1]] {
        let m = model(&order.map(|i| lines[i]).join("\n"));
        let e = m.entity("wholesale").unwrap();
        assert_eq!((e.owner.as_str(), e.domain.as_str(), e.key.join(",").as_str(), e.own_key), ("Data office", "Sales", "customer_id", false));
        let e = m.entity("customer").unwrap();
        assert_eq!((e.owner.as_str(), e.own_key), ("Data office", true));
        assert_eq!(m.entity("party").unwrap().domain, "");
    }
}

#[test]
fn tables_and_ideas_have_to_agree() {
    let orders = "orders = dataset { order_id: string key\ncustomer_id: string -> customer\n}\n";
    for (more, want) in [
        // One customer on each order.
        (format!("{orders}customer -[places \"one to many\"]-> order\n"), ""),
        (format!("{orders}order -[\"belongs to\" \"many to one\"]-> customer\n"), ""),
        (format!("{orders}customer -[places \"one to one\"]-> order\n"), ""),
        (format!("{orders}customer -[places \"many to many\"]-> order\n"), "W307"),
        (format!("{orders}order -[\"is for\" \"one to many\"]-> customer\n"), "W307"),
        // The column could be the other relationship's.
        (format!("{orders}customer -[places \"one to many\"]-> order\ncustomer -[watches \"many to many\"]-> order\n"), ""),
        // Nobody said how many.
        (format!("{orders}customer -[places]-> order\n"), ""),
        // Two columns are two roles.
        ("orders = dataset { order_id: string key\na: string -> customer\nb: string -> customer\n}\ncustomer -[places \"many to many\"]-> order\n".into(), ""),
        // One row for each pair is how many to many is kept.
        ("both = dataset { grain order_id, customer_id\norder_id: string\ncustomer_id: string\n}\ncustomer -[shares \"many to many\"]-> order\n".into(), ""),
        // No table holds an order, so its card is only an idea.
        ("people = dataset { customer_id: string key }\n".into(), "W306"),
        // Nothing is held, so the file is only about ideas.
        ("people = dataset { name: string }\n".into(), ""),
    ] {
        assert_eq!(codes(&format!("{SHOP}{more}")), want, "{more}");
    }
}

#[test]
fn the_view_has_a_card_for_each() {
    let m = model(&format!("{SHOP}customer -[places \"one to many\"]-> order {{ means \"At the till or online\" }}\norder -[replaces]-> order\n"));
    // A file of ideas is drawn as ideas.
    assert_eq!(m.ask.view, Some(View::Concepts));
    let v = view::view(&m, 0);
    let paths: Vec<&str> = v.walk(ROOT).into_iter().map(|i| v[i].path.as_str()).collect();
    assert_eq!(paths, ["entity:party", "domain:Sales", "entity:customer", "entity:wholesale", "entity:order"]);
    let lines: Vec<String> = v.edges.iter().map(|e| format!("{} {} {} | {} {:?}", v[e.from].name, e.label.plain, v[e.to].name, e.tip.plain, e.tail)).collect();
    let want = [
        "customer is a kind of party | is a kind of None",
        "wholesale is a kind of customer | is a kind of None",
        "customer places many order | places, one to many. At the till or online Bar",
    ];
    assert_eq!(lines, want);
    assert_eq!(v.edges[0].head, End::Hollow);
    assert!(v[v.find("entity:order").unwrap()].detail.contains("Order replaces Order"));
    // Folding works as it does anywhere.
    let v = view::view(&m, 1);
    assert_eq!(v.walk(ROOT).len(), 2);
    assert_eq!(v.ask.view, Some(View::Concepts));
}

#[test]
fn only_keeps_what_its_tables_hold() {
    let m = model(&format!("{SHOP}view concepts\nonly people\npeople = dataset {{ customer_id: string key }}\norders = dataset {{ order_id: string key }}\n"));
    let v = view::view(&m, 0);
    let names: Vec<&str> = v.walk(ROOT).into_iter().map(|i| v[i].name.as_str()).collect();
    assert_eq!(names, ["party", "Sales", "customer"]);
}

#[test]
fn rules_read_entities() {
    let tables = "orders = dataset { order_id: string key\ncustomer_id: string }\nraw = dataset { stuff: string }\n";
    let run = |rule: &str| {
        let m = model(&format!("{SHOP}{tables}customer -[places]-> order\n{rule}"));
        m.findings.iter().map(|f| format!("{} {}", f.on.as_ref().map_or("", |t| &t.path), f.waiver.is_some())).collect::<Vec<_>>().join("|")
    };
    let warn = |body: &str| run(&format!("rule r \"R\" {{ severity warning\n{body}\n}}\n"));
    assert_eq!(warn("for e in every entity\nneeds e.owner"), "entity:order false");
    assert_eq!(warn("for e in every entity where e.domain == \"Sales\"\nneeds e.owner"), "entity:order false");
    assert_eq!(warn("for e in every entity\nneeds e has key"), "entity:party false");
    assert_eq!(warn("for e in every entity\nneeds e.tables"), "entity:party false|entity:wholesale false");
    assert_eq!(warn("for e in every entity where not e.related\nneeds e.parent"), "entity:party false");
    assert_eq!(warn("for e in every entity where e.parent == customer\nneeds e.owner == \"x\""), "entity:wholesale false");
    assert_eq!(warn("for d in every dataset\nneeds d.entities"), "raw false");
    assert_eq!(warn("for d in every dataset where d.entities has customer\nneeds d.owner"), "orders false");
    assert_eq!(warn("for e in every entity\nfor t in e.tables\nneeds t.owner"), "entity:customer false|entity:order false");
    let waived = "rule r { for e in every entity\nneeds e.owner }\nwaive r on order { because \"New\"; by \"Sam\"; until \"2030-01-01\" }\n";
    assert_eq!(run(waived), "entity:order true");
    let c = compile("test", &format!("{SHOP}{tables}rule r {{ for e in every entity\nneeds e.ownr }}\n"), &example);
    assert!(say(&c.problems).contains("an entity has no setting called `ownr`, did you mean `owner`?"), "{}", say(&c.problems));
}

#[test]
fn a_kind_called_entity_still_wins() {
    let m = model("kind entity : dataset\nx = entity\nentity y \"Y\"\nrule r { severity warning\nfor e in every entity\nneeds e.owner }\n");
    assert_eq!(m.findings.len(), 1);
    assert_eq!(m.findings[0].on.as_ref().unwrap().path, "x");
}

#[test]
fn a_diff_says_what_changed() {
    let old = model(&format!("{SHOP}customer -[places \"one to many\"]-> order\norder -[follows]-> order\n"));
    let new = model(&format!(
        "{}customer -[places \"many to many\"]-> order\norder -[replaces]-> order\n",
        SHOP.replace("entity wholesale : customer", "entity wholesale : party").replace("; domain \"Sales\" }\nentity w", " }\nentity w")
    ));
    let text = diff(&old, &new).to_string();
    for want in [
        "~ relationship customer places order",
        "how many",
        "+ relationship order replaces order",
        "- relationship order follows order",
        "~ entity wholesale",
        "kind of",
        "~ entity customer",
        "domain",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
    assert!(diff(&old, &old).to_string().contains("Nothing changed"));
}

#[test]
fn tables_for_a_document() {
    let m = model(&format!("{SHOP}orders = dataset {{ order_id: string key }}\ncustomer -[places \"one to many\"]-> order {{ means \"At the till\" }}\n"));
    let t = register::table(&m, "entities").unwrap();
    assert!(t.contains("| Wholesale buyer | Customer | Sales | Buys on account | `customer_id` | Data office | - |"), "{t}");
    assert!(t.contains("| Order | - | Sales | One purchase | `order_id` | - | `orders` |"), "{t}");
    let t = register::table(&m, "relationships").unwrap();
    assert!(t.contains("| Customer | places | Order | one to many | At the till |"), "{t}");
}

#[test]
fn long_chains_and_wide_files_are_quick() {
    let start = std::time::Instant::now();
    let mut src = String::from("entity e0 \"E\" { key k; owner \"O\"; domain \"D\" }\n");
    (1..5000).for_each(|i| src += &format!("entity e{i} : e{} \"E\"\ne{i} -[has \"one to many\"]-> e0\n", i - 1));
    src += "t = dataset { k: string key }\nrule r { severity warning\nfor e in every entity\nneeds e.key }\n";
    let m = model(&src);
    assert_eq!(m.entities[4999].owner, "O");
    assert!(meaning::review(&m).is_empty());
    view::view(&m, 0);
    // A ring as long as the file is one mistake.
    let ring: String = (0..5000).map(|i| format!("entity e{i} : e{}\n", (i + 1) % 5000)).collect();
    assert_eq!(read(&ring).problems.len(), 1);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn a_style_can_name_every_entity() {
    let src = format!("{SHOP}app1 = app\nstyle entity {{ fill \"#ABCDEF\" }}\nview concepts\n");
    let c = read(&src);
    let t = theme::choose(&c.model, None, None, &example).unwrap();
    let mut m = view::view(&c.model, 0);
    assert!(theme::dress(&mut m, &t).is_empty());
    let fills = |m: &Model| m.walk(ROOT).into_iter().filter(|&i| m[i].is_leaf()).map(|i| format!("{:?}", m[i].paint).contains("ABCDEF")).collect::<Vec<_>>();
    assert_eq!(fills(&m), [true; 4]);
    // Nothing is wrong with it in a view that has no entities, or changes there.
    let mut flow = c.model.clone();
    flow.ask.view = Some(View::Flow);
    let mut flow = view::view(&flow, 0);
    assert!(theme::dress(&mut flow, &t).is_empty());
    assert_eq!(fills(&flow), [false]);
}
