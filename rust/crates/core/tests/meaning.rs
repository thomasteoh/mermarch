//! Terms, columns, metrics and volumes.

mod common;
use common::*;
use mermarch_core::eval::say_amount;
use mermarch_core::{Severity, meaning};

const SALES: &str = r#"term revenue "Revenue" { means "Sales"; owner "Finance"; also "net sales" }
term energy "Energy" { means "Energy delivered"; owner "Ops" }
term stock "Stock" { means "Units held"; owner "Ops" }
entity site "Site" { key site_id }
sales = dataset "Sales" { meta "main.gold.fct_sales"; grain site, day
  site_id: string -> site
  day: date
  aud: decimal(18, 2) { unit AUD; means revenue }
  usd: decimal(18, 2) { unit USD }
  kwh: double { unit kWh }
  held: int { balance yes }
}
sites = dataset "Sites" { meta "main.gold.dim_site"; grain site_id, valid_from
  site_id: string key
  valid_from: date
}
"#;

fn judge(metrics: &str) -> String {
    let list = meaning::review(&model(&format!("{SALES}{metrics}")));
    let say = |d: &mermarch_core::Diagnostic| format!("{}{d}", if d.severity == Severity::Error { "FAIL " } else { "" });
    list.iter().map(say).collect::<Vec<_>>().join("\n")
}

#[test]
fn metric_checks() {
    let m = |name: &str, term: &str, formula: &str| format!("{name} = metric {{ formula \"{formula}\"; means {term} }}\nsales -[data]-> {name}\n");
    for (src, want) in [
        (m("a", "revenue", "SUM(aud)") + &m("b", "revenue", "sum( sales.AUD )"), ""),
        (m("a", "revenue", "SUM(aud)") + &m("b", "revenue", "SUM(usd)"), "`a` and `b` both mean `revenue` but use different formulas"),
        (m("a", "revenue", "SUM(aud) + SUM(usd)"), "`a` adds AUD to USD"),
        (m("a", "revenue", "SUM(aud + kwh)"), "adds AUD to kWh"),
        (m("a", "revenue", "SUM(aud) / SUM(kwh)"), ""),
        (m("a", "revenue", "SUM(aud) FILTER (WHERE day > '2026-01-01') + sum(usd)"), ""),
        (m("a", "stock", "SUM(held)"), "`a` sums `sales.held`"),
        (m("a", "stock", "AVG(held)"), ""),
        (m("a", "revenue", "SUM(audd)"), "test:17: warning: `a` uses `audd`, which nothing feeding it has"),
        ("a = metric { formula \"sum(anything)\"; means revenue }".into(), ""),
        ("a = metric { formula \"sum(aud)\" }\nsales -> a".into(), "test:17: warning: the metric `a` has no term"),
        ("a = metric { formula \"sum(aud)\"; means revenue; unit USD }\nsales -> a".into(), "`a` is in USD, but its formula gives AUD"),
        (
            "a = metric { formula \"sum(aud)\"; means revenue; unit AUD }\nb = metric { formula \"sum(kwh)\"; means energy; unit kWh }\n\
             c = metric { formula \"a + b\"; means stock }\nsales -> a\nsales -> b\na -> c\nb -> c"
                .into(),
            "`c` adds AUD to kWh",
        ),
    ] {
        let got = judge(&src);
        assert!(want.is_empty() == got.is_empty() && got.contains(want), "{src}\nwant {want:?}\ngot  {got:?}");
    }
}

#[test]
fn metrics_see_into_containers() {
    let set = "gold = group { s = dataset { x: int { unit AUD }; id: int }; t = dataset { y: int { unit USD }; id: int } }\n";
    let metric = |f: &str| format!("{set}m = group {{ a = metric {{ formula \"{f}\"; means revenue; unit AUD }} }}\ngold -> m\n");
    assert_eq!(judge(&metric("sum(x)")), "");
    expect(&judge(&metric("sum(x) + sum(y)")), "adds AUD to USD", "");
    expect(&judge(&metric("sum(t.x)")), "uses `t.x`", "");
    // Two datasets have it, so it has to say which.
    expect(&judge(&metric("count(id)")), "could be `gold.s.id` or `gold.t.id`. Write which", "");
    assert_eq!(judge(&metric("count(s.id)")), "");
    assert_eq!(judge(&metric("count(gold.s.id)")), "");
    // The table names the container that feeds the metric, once.
    let t = mermarch_core::register::table(&model(&format!("{SALES}{}", metric("sum(x)"))), "metrics").unwrap();
    expect(&t, "| AUD | gold |", "");
}

#[test]
fn meaning_errors() {
    for (src, want) in [
        ("a = metric { formula \"1\"; means revnue }\nterm revenue \"R\" {}", "did you mean `revenue`"),
        ("formula \"1\"\na = app", "belongs inside an element"),
        ("term a \"A\" {}\nx = dataset { n: int { means b } }", "there's no term called `b`"),
        ("x = dataset { n: int -> custmer }\nentity customer \"C\" {}", "did you mean `customer`"),
        ("x = dataset { grain dy; day: date }", "no column or entity called `dy`"),
        ("x = dataset { n: int; N: int }", "already has a column"),
        ("n: int\nx = app", "needs to be inside a dataset"),
        ("a -> b { volume \"lots\" }", "needs an amount"),
        ("a -> b { volume \"4 GB\" }\nb -> c { volume \"4 rows\" }", "can't be compared"),
        ("a -> b { weight 9 }", "from 1 to 5"),
        ("a -> b { colour red }", "a connection can only set"),
        ("show column\na = app", "columns, keys, formulas"),
        ("show columns, keys\na = app", "already includes the keys"),
        ("term a \"A\" {}\nterm a \"B\" {}\nx = app", "already defined at test:1"),
    ] {
        expect(&say(&read(src).problems), want, src);
    }
}

#[test]
fn volumes_add_up() {
    let m = shown("g = group { a = app; b = app }\nc = app\ng.a -[data]-> c { volume \"900 MB/day\" }\ng.b -[data]-> c { volume \"1.1 GB / day\" }\ndepth 1");
    assert_eq!(m.edges.len(), 1);
    assert_eq!(say_amount(m.edges[0].volume, &m.edges[0].unit), "2 GB/day");
}
