use mermarch_core::diff::{Diff, How, diff};
use mermarch_core::{CompileOptions, Model, compile, compile_with};

fn model(src: &str) -> Model {
    compile("t", src, &|_: &str| None).model
}
fn told(a: &str, b: &str) -> Diff {
    diff(&model(a), &model(b))
}
fn text(a: &str, b: &str) -> String {
    told(a, b).to_string()
}

const BASE: &str = "term rev \"Revenue\" { means \"Money\"; owner \"Fin\" }
erp = source \"ERP\" { inv = dataset \"Invoices\" { id: string key; amount: decimal(18, 2) { unit AUD }; email: string } }
gold = dataset \"Gold\" { total: decimal(18, 2) { from erp.inv.amount; unit AUD }; hash: string { from erp.inv.email } }
erp.inv -[data]-> gold \"Nightly\"
sum = metric \"Sum\" { formula \"sum(total)\"; means rev; unit AUD }
gold -[data]-> sum
";

#[test]
fn order_is_not_a_change() {
    assert_eq!(told(BASE, BASE), Diff::default());
    let mut l: Vec<&str> = BASE.lines().collect();
    l.reverse();
    assert_eq!(text(BASE, &l.join("\n")), "Nothing changed\n");
    let swapped = BASE.replace("id: string key; amount: decimal(18, 2) { unit AUD }; email: string", "email: string; amount: decimal(18, 2) { unit AUD }; id: string key");
    assert_ne!(swapped, BASE);
    assert_eq!(told(BASE, &swapped), Diff::default());
    // Letters are given out in order, so a new reference shifts the others.
    let cited = "ref b \"B\"\nx = app \"X\" { ref b }\n";
    assert_eq!(text(cited, &format!("ref a \"A\"\n{cited}")), "Nothing changed\n");
}

#[test]
fn every_kind_of_change() {
    let new = BASE
        .replace("\"Money\"", "\"Cash\"")
        .replace("\"Nightly\"", "\"Hourly\"")
        .replace("gold = dataset \"Gold\" {", "gold = dataset \"Gold\" { owner \"Data team\"; when: date;")
        + "kiosk = app \"Kiosk\"\nkiosk -[writes]-> gold\n";
    assert_eq!(
        text(BASE, &new),
        "~ element gold: owner set to \"Data team\"\n+ column gold.when\n+ element kiosk \"Kiosk\"\n~ connection erp.inv -[data]-> gold: label from Nightly to Hourly\n+ connection kiosk -[writes]-> gold\n~ term rev: means from Money to Cash\n\n3 added, 0 removed, 0 renamed, 3 changed, 0 broken\n"
    );
    let d = told(&new, BASE);
    assert_eq!(d.changes.iter().filter(|c| c.how == How::Removed).count(), 3);
    assert!(d.breaks.is_empty());
}

#[test]
fn a_move_is_a_rename() {
    let new = BASE.replace("erp = source \"ERP\"", "sap = source \"ERP\"").replace("erp.", "sap.") + "moved erp to sap\n";
    let d = told(BASE, &new);
    assert_eq!(d.to_string(), "> element erp is now sap\n\n0 added, 0 removed, 1 renamed, 0 changed, 0 broken\n");
    assert_eq!((d.changes[0].id.as_str(), d.changes[0].was.as_deref()), ("sap", Some("erp")));
    // Without it, everything inside is new.
    let d = told(BASE, &new.replace("moved erp to sap\n", ""));
    assert_eq!(d.changes.iter().filter(|c| c.how == How::Added).count(), 3);
    // One that moved again, and into something else.
    let d = text("a = app \"A\"\n", "g = group \"G\" { c = app \"A\" }\nmoved a to g.c\n");
    assert!(d.contains("> element a is now g.c") && d.contains("+ element g"), "{d}");
}

#[test]
fn what_breaks() {
    let why = |new: &str| told(BASE, new).breaks.into_iter().map(|b| b.why).collect::<Vec<_>>();
    assert_eq!(why(&BASE.replace("; email: string }", " }")), ["`gold.hash` still comes from `erp.inv.email`, which is gone"]);
    // Taken out on both sides, it breaks nothing.
    assert!(why(&BASE.replace("; email: string }", " }").replace(" { from erp.inv.email }", "")).is_empty());
    assert_eq!(
        why(&BASE.replace("amount: decimal(18, 2)", "amount: decimal(10, 2)")),
        ["`gold.total` comes from `erp.inv.amount`, whose type went from `decimal(18, 2)` to `decimal(10, 2)`"]
    );
    assert!(why(&BASE.replace("amount: decimal(18, 2)", "amount: decimal(20, 2)")).is_empty());
    assert!(why(&BASE.replace("decimal(18, 2)", "decimal(10, 2)")).is_empty(), "both changed");
    assert_eq!(why(&BASE.replace("amount: decimal(18, 2) { unit AUD }", "amount: decimal(18, 2) { unit USD }")).len(), 1);
    assert_eq!(
        why(&BASE.replace("total: decimal(18, 2) { from erp.inv.amount; unit AUD }", "net: decimal(18, 2)")),
        ["the formula of `sum` still uses `total`, which nothing feeding it has now"]
    );
    let d = told("a = app \"A\"\nb = database \"B\"\na -> b\n", "a = app \"A\"\na -> b\n");
    assert_eq!(d.breaks.len(), 1, "{d}");
}

#[test]
fn environments() {
    let src = "core = azure.storage_account \"Core\" { replication LRS }\nold = dataset \"Old\" { id: string }\nnew = dataset \"New\" { id: string { from old.id } }\nenvironment nprod { without old }\nenvironment prod { extend core { replication GRS } }\n";
    let at = |e: &str| compile_with("t", src, &|_: &str| None, &CompileOptions { env: Some(e.into()), ..Default::default() }).model;
    let d = diff(&at("prod"), &at("nprod")).to_string();
    assert!(d.contains("~ element core: replication from GRS to LRS") && d.contains("- element old") && d.contains("! `new.id` still comes from `old.id`, which is gone"), "{d}");
}

/// Many twins between two elements, and long chains of moves.
#[test]
fn stays_quick() {
    let many = |n: usize| (0..n).map(|i| format!("a -> b \"{i}\"\n")).collect::<String>();
    let from = std::time::Instant::now();
    assert_eq!(told(&many(1500), &many(1501)).changes.len(), 1);
    let big = |s: &str| (0..1500).map(|i| format!("{s}{i} = app \"A\"\n")).collect::<String>();
    let moves: String = (0..1500).map(|i| format!("moved a{i} to b{i}\n")).collect();
    let d = told(&big("a"), &(big("b") + &moves));
    assert!(d.changes.iter().all(|c| c.how == How::Renamed) && d.changes.len() == 1500, "{}", d.changes.len());
    assert!(from.elapsed().as_secs() < 10);
}

#[test]
fn a_class_reaches_new_places() {
    let old = "class pii \"Personal data\" { }\na = dataset \"A\" { mail: string { class pii } }\nb = dataset \"B\" { mail: string }\n";
    let new = old.replace("b = dataset \"B\" { mail: string }", "b = dataset \"B\" { mail: string { from a.mail } }");
    let d = text(old, &new);
    assert_eq!(d, "~ column b.mail: class set to pii; comes from a.mail\n* personal data now reaches `b`\n\n0 added, 0 removed, 0 renamed, 1 changed, 0 broken\n");
    assert!(text(&new, old).contains("* personal data no longer reaches `b`\n"));
    let masked = new.replace("from a.mail", "from a.mail; masks pii");
    assert!(told(&new, &masked).reaches.iter().any(|r| r.id == "b" && !r.now));
    // A class nobody took away hasn't gone anywhere.
    assert!(told(&new, &new.replace("\"B\"", "\"Bee\"")).reaches.is_empty());
}

#[test]
fn a_mapping_says_from_once() {
    let base = "a = dataset \"A\" { b: int; c: int }\nd = dataset \"D\" { x: int { from a.b } }\n";
    assert!(text(base, &base.replace("from a.b", "from a.c")).starts_with("~ column d.x: comes from a.b, now a.c\n"));
    assert!(text(base, &base.replace(" { from a.b }", "")).starts_with("~ column d.x: no longer comes from a.b\n"));
}
