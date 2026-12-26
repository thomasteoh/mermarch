//! Checks on data designs. For each one there's a design that's wrong, and
//! more that leave out a fact it needs, where it has to say nothing.

mod common;
use common::*;
use mermarch_core::checks::review;

fn judge(src: &str) -> String {
    say(&review(&model(src)))
}
fn silent(list: &[&str]) {
    list.iter().for_each(|s| assert_eq!(judge(s), "", "{s}"));
}

#[test]
fn a_column_that_is_gone() {
    let c = read("a = dataset { id: int; mail: int }\nb = dataset { x: int { from a.mial }; y: int { from a.id, a.nope } }");
    let got = say(&c.problems);
    expect(&got, "test:2: `b.x` comes from a column that isn't there, because `a` has no column called `mial`, did you mean `mail`? [E701]", "");
    expect(&got, "`b.y` comes from a column", "");
    // The good source next to a bad one still counts.
    assert_eq!(at(&c.model, "b").field("y").unwrap().from.len(), 1);
}

#[test]
fn incremental_needs_a_watermark() {
    let with = |source: &str, mode: &str| format!("s = {source}\np = pipeline {{ {mode} }}\ns -[data]-> p");
    let got = judge(&with("dataset { id: int }", "mode incremental"));
    expect(&got, "test:2: warning: `p` is incremental, but `s` has no column with `watermark yes`", "");
    silent(&[
        &with("dataset { id: int { watermark yes } }", "mode incremental"),
        &with("dataset", "mode incremental"),
        &with("dataset { id: int }", "mode full"),
        &with("dataset { id: int }", ""),
        &with("source { capture \"Change feed\"; id: int }", "mode incremental"),
        &with("source { a = dataset { id: int }; b = dataset }", "mode incremental"),
        &with("source { a = dataset { id: int }; b = dataset { id: int { watermark yes } } }", "mode incremental"),
        "p = pipeline { mode incremental }\nd = dataset { id: int }\np -[writes]-> d",
    ]);
    expect(&judge(&with("source { a = dataset { id: int } }", "mode incremental")), "but `s` has no column", "");
}

#[test]
fn promises_the_schedule_breaks() {
    let run = |runs: &str, line: &str| judge(&format!("{runs}\nr = report {{ ready_by \"07:00\" }}\n{line}"));
    let one = |settings: &str| run(&format!("p = pipeline {{ {settings} }}"), "p -[serves]-> r");
    assert_eq!(one("starts \"05:00\"; takes 3h"), "test:2: `r` is due by 07:00, but `p` starts at 05:00 and takes 3h, so the earliest is 08:00 [E704]");
    expect(&one("starts \"23:30\"; takes 8h"), "the earliest is 07:30", "");
    expect(&one("starts \"05:00\"; takes 3h; schedule daily"), "the earliest is 08:00", "");
    for fine in [
        "starts \"05:00\"; takes 2h",
        "starts \"22:00\"; takes 3h",
        "starts \"08:00\"; takes 3h",
        "starts \"05:00\"",
        "takes 9h",
        "starts \"05:00\"; takes 3h; schedule hourly",
        "starts \"05:00\"; takes 3h; mode streaming",
        "starts \"07:00\"; takes 1h",
    ] {
        assert_eq!(one(fine), "", "{fine}");
    }
    let chain = "s -[data]-> a -[writes]-> d -[data]-> b -[data]-> r";
    let of = |a: &str, b: &str| run(&format!("s = source\nd = dataset\na = pipeline {{ {a} }}\nb = pipeline {{ {b} }}"), chain);
    expect(&of("starts \"05:00\"; takes 90m", "takes 45m"), "`a` starts at 05:00 and takes 90m, and `b` can only finish after it, so the earliest is 07:15", "");
    // The second begins while the first is still running.
    expect(&of("starts \"05:00\"; takes 2h", "starts \"06:00\"; takes 5m"), "the earliest is 07:05", "");
    // It ran last night, on data from the morning before.
    assert_eq!(of("starts \"05:00\"; takes 1h", "starts \"22:00\"; takes 3h"), "");
    assert_eq!(of("starts \"05:00\"; takes 1h", "starts \"06:00\"; takes 30m"), "");
    // A loop has no first run, and a container doesn't say what waits.
    silent(&[
        "a = pipeline { takes 1h; ready_by \"07:00\" }\nb = pipeline { takes 1h }\na -[data]-> b -[data]-> a",
        "g = group { p = pipeline { starts \"05:00\"; takes 3h } }\nr = report { ready_by \"07:00\" }\ng -[serves]-> r",
    ]);
    expect(
        &judge("p = pipeline { starts \"05:00\"; takes 30h; ready_by \"07:00\" }"),
        "`p` is due by 07:00, but it starts at 05:00 and takes 30h, so the earliest is 11:00 the next day",
        "",
    );
}

#[test]
fn a_contract_that_breaks_its_readers() {
    let k = |data: &str, contract: &str, rest: &str| format!("d = dataset {{ {data} }}\nk = contract {{ {contract} }}\nd -[data]-> k\ncrm = system\nbi = report\n{rest}");
    let got = judge(&k("id: int", "id: int; email: string", "k -[data]-> crm\nk -[serves]-> bi"));
    assert_eq!(got, "test:2: `k` promises `email`, which `d` doesn't have, so this breaks `crm` and `bi` [E705]");
    expect(&judge(&k("id: string", "id: int", "bi -[reads]-> k")), "`k` promises `id` as `int`, but `d.id` is `string`, so this breaks `bi`", "");
    expect(&judge(&k("key: string", "id: int { from d.key }", "bi -[reads]-> k")), "but `d.key` is `string`", "");
    // Only readers of that column are named.
    let two = "a = dataset { x: int { from k.id } }\nb = dataset { x: string { from k.email } }\nk -[data]-> a\nk -[data]-> b";
    expect(&judge(&k("id: int", "id: int; email: string", two)), "so this breaks `b` [E705]", "");
    silent(&[
        &k("id: int", "id: integer", "bi -[reads]-> k"),
        &k("id: int", "id: int; email: string", ""),
        &k("id: string", "id: int { from d.id; how \"cast\" }", "bi -[reads]-> k"),
        &k("", "id: int", "bi -[reads]-> k"),
        "k = contract { id: int }\nbi = report\nbi -[reads]-> k",
        "g = group { a = dataset { x: int } }\nk = contract { id: int }\ng -[data]-> k\nbi = report\nbi -[reads]-> k",
    ]);
}

#[test]
fn a_source_out_of_reach() {
    let net = |rest: &str| judge(&format!("s = source\np = pipeline\ns -[data]-> p\nx = compute\ny = compute\nhub = network\nz = network\n{rest}"));
    let on = "s -[runs_on]-> x\np -[runs_on]-> y\n";
    assert_eq!(
        net(&format!("{on}y -[connects_to]-> hub")),
        "test:3: warning: `p` reads `s`, but nothing joins `y` to `x`. Add a `connects_to` line if there's a network path [W706]"
    );
    expect(&net(&format!("{on}y -[connects_to]-> hub\nx -[connects_to]-> z")), "nothing joins `y` to `x`", "");
    for fine in [
        on.to_string(),
        format!("{on}x -[connects_to]-> hub\ny -[connects_to]-> hub"),
        format!("{on}hub -[connects_to]-> z"),
        "p -[runs_on]-> y\ny -[connects_to]-> hub".into(),
        "s -[runs_on]-> y\np -[runs_on]-> y\nx -[connects_to]-> hub".into(),
    ] {
        assert_eq!(net(&fine), "", "{fine}");
    }
    // Being in a network joins it, and what's inside a platform is on it.
    silent(&["v = network { a = compute { p = pipeline }; b = database { d = dataset } }\nw = network\nv -[connects_to]-> w\nv.b.d -[data]-> v.a.p"]);
    expect(
        &judge("v = network { a = compute { p = pipeline } }\nb = storage { d = dataset }\nw = network\nv -[connects_to]-> w\nb.d -[data]-> v.a.p"),
        "nothing joins `v.a` to `b`",
        "",
    );
}

#[test]
fn the_examples_are_sound() {
    for f in ["board", "company", "meaning", "network", "platform", "request", "rich", "styles"] {
        assert_eq!(judge(&example(&format!("{f}.mermarch")).unwrap()), "", "{f}");
    }
}
