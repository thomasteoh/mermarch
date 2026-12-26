//! Every example in `spec.md` has to work. Between them they use the whole
//! language.

mod common;
use common::*;
use mermarch_core::{CompileOptions, Compiled, compile_with};

/// The blocks of `spec.md` with the heading each sits under.
fn blocks() -> Vec<(String, String)> {
    let text = include_str!("spec.md");
    let (mut out, mut heading, mut open) = (Vec::new(), String::new(), None::<String>);
    for l in text.lines() {
        match (&mut open, l.starts_with("```")) {
            (Some(b), true) => {
                out.push((heading.clone(), std::mem::take(b)));
                open = None;
            }
            (Some(b), false) => *b += &format!("{l}\n"),
            (None, true) => open = Some(String::new()),
            (None, false) if l.starts_with('#') => heading = l.trim_start_matches('#').trim().into(),
            _ => {}
        }
    }
    out
}

/// What a block takes for granted, by words that appear in it.
const STUBS: &[(&str, &str)] = &[
    ("environment nprod", "core = storage\ndr_site = group { copy = storage }\n"),
    ("web = azure.app_service", "api = app\n"),
    ("nfr4 -[applies_to]-> orders", "orders = azure.sql_database\n"),
    (
        "adr7 = decision",
        "nfr4 = requirement\npattern geo_sql { for r in every requirement; make { spare[r] = app } }\npattern backup_restore { for r in every requirement; make { copy[r] = storage } }\n",
    ),
    ("rule pii_in_gold", "class pii\ngold = group { contacts = dataset { tone gold; email: string { class pii } } }\n"),
    ("control iso_a812", "vault = secret\nrule pii_in_gold { for c in every column }\n"),
    ("view network", "platform = group { a = app }\nhub = group { firewall = firewall }\ngold = group { revenue = dataset }\nenvironment prod { }\n"),
    ("tooltips full", "a = app\n"),
    ("trace daily", "shop -> raw -> model -> gold\n"),
];

fn compiled(block: &str) -> Compiled {
    let mut src = block.to_string();
    STUBS.iter().filter(|s| block.contains(s.0)).for_each(|s| src += s.1);
    // `class pii {}` needs a block, which a stub shouldn't have to know.
    let src = src.replace("class pii\ngold", "class pii \"Personal data\" { }\ngold");
    compile_with("spec", &src, &example, &CompileOptions::default())
}

#[test]
fn every_example_in_the_design_compiles() {
    let all = blocks();
    assert_eq!(all.len(), 17);
    for (heading, block) in &all {
        let c = compiled(block);
        assert!(!c.failed(), "{heading}\n{block}\n{}", say(&c.problems));
        // The pattern is shown before the decision that would choose it.
        let open: Vec<_> = c.problems.iter().filter(|p| p.severity == mermarch_core::Severity::Error).map(|p| p.code).collect();
        assert_eq!(open, if block.contains("pattern geo_sql") { vec!["E801"] } else { vec![] }, "{heading}");
    }
}

fn block(with: &str) -> Compiled {
    let all = blocks();
    compiled(&all.iter().find(|b| b.1.contains(with)).unwrap_or_else(|| panic!("no block with {with}")).1)
}

#[test]
fn the_examples_mean_what_the_design_says() {
    let m = block("kind acme.lake").model;
    let core = at(&m, "core");
    assert!(m.is(m.find("core").unwrap(), "storage"));
    assert_eq!((core.icon.as_str(), core.layer.as_str(), core.base, core.glyph()), ("azure/Storage-Accounts", "platform", "azure.storage_account", "storage"));
    assert!(core.props["public"].default && !core.props["replication"].default);

    let m = block("module medallion").model;
    assert_eq!(
        lines(&m),
        ["platform.load[invoices]>platform.bronze[invoices]", "platform.bronze[invoices]>core", "platform.load[orders]>platform.bronze[orders]", "platform.bronze[orders]>core"]
    );
    assert!(at(&m, "platform.bronze[orders]").origin.is_generated() && at(&m, "platform").origin.is_declared());
    assert_eq!(&*at(&m, "platform.bronze[orders]").label, "Bronze orders");
    assert_eq!(serde_json::to_value(&at(&m, "platform.load[orders]").props["retention"].value).unwrap(), "30d");

    let m = block("silver = dataset").model;
    let f = at(&m, "silver").field("customer_hash").unwrap();
    assert_eq!(
        (f.from[0].path.as_str(), f.from[0].column.as_deref(), f.how.as_str(), f.masks[0].as_str()),
        ("erp.invoices.customer_email", Some("customer_email"), "sha256", "pii")
    );
    assert!(at(&m, "erp.invoices").field("updated_at").unwrap().watermark);
    assert_eq!(at(&m, "erp.invoices").field("customer_email").unwrap().classes[0].class, "pii");

    let m = block("environment nprod").model;
    assert_eq!((m.env.as_deref(), m.environments.len()), (Some("prod"), 2));
    assert_eq!(serde_json::to_value(&at(&m, "core").props["replication"].value).unwrap(), "GRS");

    let m = block("adr7 = decision").model;
    let d = &m.decisions[0];
    assert_eq!((d.id.as_str(), d.addresses[0].path.as_str(), d.choose[0].as_str(), d.over[0].as_str()), ("adr7", "nfr4", "geo_sql", "backup_restore"));
    assert!(m.find("spare[nfr4]").is_some() && m.find("copy[nfr4]").is_none());

    let m = block("trace daily").model;
    let t: Vec<_> = m.traces[0].steps.iter().map(|s| format!("{} {} {}", s.from.path, s.to.path, s.label)).collect();
    assert_eq!(t, ["shop raw Opens at 6am. Pulled hourly", "raw model Cleaned and joined", "model gold "]);

    let m = block("waive pii_in_gold").model;
    assert_eq!((m.waivers[0].on.as_ref().map(|t| t.path.as_str()), m.waivers[0].until.as_str()), (Some("gold.contacts.email"), "2027-06-30"));
    assert_eq!(block("control iso_a812").model.controls[0].evidence.len(), 2);
}
