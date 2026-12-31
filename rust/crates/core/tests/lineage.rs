//! Where data goes, what a class reaches, and why something is there.

mod common;
use common::*;
use mermarch_core::lineage::{Found, impact, trace, why};
use mermarch_core::{CompileOptions, Id, Model, Origin, Target, compile, compile_with, theme, view};
use std::time::Instant;

fn target(m: &Model, path: &str) -> Target {
    if let Some(element) = m.find(path) {
        return Target { element, column: None, path: path.into() };
    }
    let (e, c) = path.rsplit_once('.').unwrap();
    Target { element: m.find(e).unwrap_or_else(|| panic!("no {path}")), column: Some(c.into()), path: path.into() }
}

/// `silver(a,b)1` for each thing found, with `~` when it's coarse.
fn told(m: &Model, list: &[Found]) -> String {
    let one = |f: &Found| {
        let columns = if f.columns.is_empty() { String::new() } else { format!("({})", f.columns.join(",")) };
        format!("{}{}{columns}{}", if f.coarse { "~" } else { "" }, m[f.element].path, f.steps)
    };
    list.iter().map(one).collect::<Vec<_>>().join(" ")
}
fn up(m: &Model, path: &str) -> String {
    told(m, &trace(m, &target(m, path), true).found)
}
fn down(m: &Model, path: &str) -> String {
    told(m, &trace(m, &target(m, path), false).found)
}

/// Everything a class was worked out to reach.
fn marks(m: &Model) -> Vec<String> {
    let mut out = Vec::new();
    for i in m.walk(mermarch_core::ROOT) {
        let new = |l: &[mermarch_core::Mark]| l.iter().filter(|c| matches!(c.origin, Origin::Inferred { .. })).map(|c| c.class.clone()).collect::<Vec<_>>();
        out.extend(new(&m[i].classes).into_iter().map(|c| format!("{} {c}", m[i].path)));
        m[i].fields.iter().for_each(|f| out.extend(new(&f.classes).into_iter().map(|c| format!("{}.{} {c}", m[i].path, f.name))));
    }
    out
}
fn reason(m: &Model, path: &str) -> String {
    let t = target(m, path);
    let e = &m[t.element];
    let list = t.column.as_ref().map_or(&e.classes, |c| &e.field(c).unwrap().classes);
    match &list[0].origin {
        Origin::Inferred { why } => why.clone(),
        o => panic!("{o:?}"),
    }
}

const PII: &str = "class pii \"Personal data\" { }\nclass pay \"Card data\" { }\n";

const CHAIN: &str = "erp = source { orders = dataset { id: int; email: string { class pii }; total: int } }\n\
    load = pipeline\n\
    silver = dataset { id: int { from erp.orders.id }; mail: string { from erp.orders.email }; hash: string { from erp.orders.email; masks pii } }\n\
    gold = dataset { who: string { from silver.mail }; key: string { from silver.hash } }\n\
    bi = report\n\
    erp.orders -[data]-> load -[writes]-> silver -[derives]-> gold\nbi -[reads]-> gold\n";

#[test]
fn columns_are_followed_exactly_and_lines_coarsely() {
    let m = model(&format!("{PII}{CHAIN}"));
    assert_eq!(up(&m, "gold.key"), "silver(hash)1 erp.orders(email)2");
    assert_eq!(down(&m, "erp.orders.id"), "silver(id)1 ~load1");
    assert_eq!(down(&m, "erp.orders.total"), "~load1");
    assert_eq!(down(&m, "erp.orders.email"), "silver(mail,hash)1 ~load1 gold(who,key)2 ~bi3");
    // About a whole dataset, the lines count as well.
    assert_eq!(up(&m, "bi"), "~gold1 ~silver2 ~load3 ~erp.orders3");
    assert_eq!(up(&m, "silver"), "erp.orders(id,email)1 ~load1");
    let t = trace(&m, &target(&m, "gold.key"), true);
    assert_eq!((t.through, t.lines), (vec![m.find("load").unwrap()], vec![0, 1, 2]));
    let f = &trace(&m, &target(&m, "bi"), true).found[0];
    assert_eq!((f.by, f.next_to.path.as_str()), ("reads", "bi"));
}

#[test]
fn relations_decide_whether_data_moves() {
    let m =
        model("a = dataset\nb = service\nc = dataset\nd = dataset\np = policy\nb -[reads]-> a\nb -[writes]-> c\nc -> b\nc -[governed_by]-> p\nd -- a\nc <-[data]-> d\nz -> a\n");
    assert_eq!(down(&m, "a"), "~b1 ~c2 ~d3");
    assert_eq!(up(&m, "c"), "~b1 ~d1 ~a2");
    assert_eq!(up(&m, "p") + &up(&m, "a"), "");
}

#[test]
fn a_whole_dataset_can_be_named() {
    let m = model(&format!("{PII}a = dataset {{ x: int {{ class pii }}; y: int }}\nb = dataset {{ s: int {{ from a }}; t: int {{ from a.y }} }}"));
    assert_eq!((up(&m, "b.s"), up(&m, "b.t"), down(&m, "a.y")), ("~a1".into(), "a(y)1".into(), "b(t)1".into()));
    assert_eq!(down(&m, "a.x"), "~b(s)1");
    assert_eq!(marks(&m), ["a pii", "b pii", "b.s pii"]);
    assert_eq!(reason(&m, "b.s"), "from `a.x`, known only by dataset");
}

#[test]
fn containers_hold_what_a_line_says_about_them() {
    let m = model(
        "g = group { a = dataset; b = dataset; s = group { c = dataset } }\nx = dataset\ny = dataset\nx -[data]-> g\ng -[data]-> y\nz = dataset\nz -[data]-> g.a\nq = dataset\ng.s.c -[data]-> q",
    );
    // One thing in a group doesn't feed another.
    assert_eq!(down(&m, "z"), "~g.a1 ~y2");
    assert_eq!(down(&m, "x"), "~g1 ~g.a1 ~g.b1 ~g.s1 ~g.s.c1 ~y2 ~q2");
    assert_eq!(up(&m, "q"), "~g.s.c1 ~x2");
    assert_eq!(up(&m, "y"), "~g1 ~g.a1 ~g.b1 ~g.s1 ~g.s.c1 ~x2 ~z2");
    assert_eq!(down(&m, "g"), "~y1 ~q1");
}

#[test]
fn classes_travel_and_masks_stop_only_their_own() {
    let m = model(&format!("{PII}{CHAIN}"));
    assert_eq!(marks(&m), ["erp.orders pii", "load pii", "silver pii", "silver.mail pii", "gold pii", "gold.who pii", "bi pii"]);
    assert_eq!(reason(&m, "gold.who"), "from `erp.orders.email` through `silver.mail`");
    assert_eq!(reason(&m, "bi"), "from `erp.orders.email` through `silver.mail`, `gold.who`, known only by dataset");
    assert_eq!(reason(&m, "gold"), "its column `who` has it");
    let m = model(&format!("{PII}a = dataset {{ x: int {{ class pii, pay }} }}\nb = dataset {{ x: int {{ from a.x; masks pii }} }}"));
    assert_eq!(marks(&m), ["a pay", "a pii", "b pay", "b.x pay"]);
}

#[test]
fn coarse_lineage_claims_too_much_and_from_fixes_it() {
    let m = model(&format!(
        "{PII}a = dataset {{ e: int {{ class pii }}; n: int }}\np = pipeline\nb = dataset {{ e: int; n: int {{ from a.n }}; h: int {{ masks pii }} }}\nc = dataset\na -[data]-> p -[writes]-> b\np -[writes]-> c"
    ));
    assert_eq!(marks(&m), ["a pii", "p pii", "b pii", "b.e pii", "c pii"]);
    assert_eq!(reason(&m, "b.e"), "from `a.e` through `p`, known only by dataset");
    let m = model(&format!("{PII}a = dataset {{ e: int {{ class pii }}; n: int }}\np = pipeline\nb = dataset {{ n: int {{ from a.n }} }}\na -[data]-> p -[writes]-> b"));
    assert_eq!(marks(&m), ["a pii", "p pii"]);
}

#[test]
fn a_class_on_an_element_covers_what_is_in_it() {
    let m = model(&format!(
        "{PII}s = source {{ class pii; d = dataset {{ x: int; y: int {{ masks pii }} }}; n = person }}\nout = dataset {{ a: int {{ from s.d.x }}; b: int {{ from s.d.y }} }}\n\
        t = dataset {{ class pay; card: int {{ class pay }}; other: int }}"
    ));
    assert_eq!(marks(&m), ["s.d pii", "s.d.x pii", "out pii", "out.a pii", "t.other pay"]);
    assert_eq!((reason(&m, "s.d"), reason(&m, "out.a")), ("everything in `s` has it".into(), "from `s.d.x`".into()));
}

#[test]
fn a_long_path_is_cut_short() {
    let chain: String = (0..9).map(|i| format!("d{} = dataset {{ x: int {{ from d{i}.x }} }}\n", i + 1)).collect();
    let m = model(&format!("{PII}d0 = dataset {{ x: int {{ class pii }} }}\n{chain}"));
    assert_eq!(reason(&m, "d9.x"), "from `d0.x` through 3 others, then `d4.x`, `d5.x`, `d6.x`, `d7.x`, `d8.x`");
    assert_eq!(reason(&m, "d6.x"), "from `d0.x` through `d1.x`, `d2.x`, `d3.x`, `d4.x`, `d5.x`");
}

#[test]
fn an_unknown_class_is_one_problem() {
    let c = read("a = dataset { x: int { class pii } }\nb = dataset { x: int { from a.x } }");
    assert_eq!(c.problems.len(), 1, "{}", say(&c.problems));
}

#[test]
fn loops_end() {
    let m = model(&format!(
        "{PII}a = dataset {{ x: int {{ from b.x, a.x; class pii }} }}\nb = dataset {{ x: int {{ from a.x }} }}\np = pipeline\nq = pipeline\np -[data]-> q -[data]-> p\nq -[writes]-> a\na -[data]-> p"
    ));
    assert_eq!((up(&m, "a.x"), down(&m, "a.x")), ("b(x)1".into(), "b(x)1 ~p1 ~q2".into()));
    assert_eq!(up(&m, "a"), "b(x)1 ~q1 ~p2");
    assert_eq!(marks(&m), ["a pii", "b pii", "b.x pii", "p pii", "q pii"]);
}

const DESIGN: &str = "need = requirement \"Four hours\"\ngoal1 = goal\nneed -[satisfies]-> goal1\ncap = capability\n\
    hub = group { fw = firewall; dbx = compute }\nlake = storage\napp1 = app { owner \"Digital\" }\nd = dataset { owner \"Finance\" }\nbi = report { owner \"Sales\" }\n\
    app1 -[realises]-> cap\napp1 -[runs_on]-> hub.dbx\nd -[stored_in]-> lake\nneed -[applies_to]-> d\napp1 -[writes]-> d -[serves]-> bi\n\
    adr = decision { addresses hub.fw, goal1; because \"Audit\" }\n";

#[test]
fn reasons_are_a_different_walk() {
    let m = model(DESIGN);
    let because = |p: &str| told(&m, &why(&m, m.find(p).unwrap()).found);
    assert_eq!(because("hub.dbx"), "app11 cap2");
    assert_eq!(because("lake"), "d1 need2 goal13 adr4");
    assert_eq!(because("hub.fw"), "adr1 goal12");
    // A container is there for everything in it.
    assert_eq!(because("hub"), "app11 adr1 goal12 cap2");
    assert_eq!(because("bi"), "");
}

#[test]
fn a_decision_is_behind_what_its_pattern_made() {
    let src = "n = requirement { rpo 1h }\ndb = database\npattern copy \"Copy\" { for r in every requirement; cost low; downside x; make { spare = database } }\n\
               adr = decision { addresses n; choose copy; because \"Tested\" }\n";
    let mut m = model(src);
    let i = m.find("db").unwrap();
    m[i].origin = Origin::Generated { from: "copy".into(), at: Default::default(), decision: None };
    let r = why(&m, i);
    assert_eq!(told(&m, &r.found), "adr1 n2");
    assert_eq!((r.found[0].by, r.found[0].next_to.path.as_str()), ("chooses", "db"));
}

#[test]
fn impact_joins_both_walks() {
    let m = model(DESIGN);
    let i = impact(&m, &target(&m, "hub.dbx"));
    assert_eq!((told(&m, &i.rests), told(&m, &i.found)), ("app11".into(), "~d1 ~bi2".into()));
    assert_eq!(i.owners.iter().map(|(o, l)| format!("{o} {}", l.len())).collect::<Vec<_>>(), ["Digital 1", "Finance 1", "Sales 1"]);
}

fn seen(src: &str) -> (Vec<String>, Vec<String>) {
    let v = shown(src);
    (v.walk(mermarch_core::ROOT).iter().map(|&i| v[i].path.clone()).collect(), lines(&v))
}

#[test]
fn a_view_shows_only_the_trace() {
    let src = format!("{PII}{CHAIN}user = person\nuser -> bi\nother = dataset\nother -[data]-> load\n");
    let (e, l) = seen(&format!("{src}trace gold.who up"));
    assert_eq!((e.join(" "), l.join(" ")), ("erp erp.orders load silver gold".into(), "erp.orders>load load>silver silver>gold".into()));
    let (e, _) = seen(&format!("{src}trace load up"));
    assert_eq!(e.join(" "), "erp erp.orders load other");
    let (e, l) = seen(&format!("{src}trace load down\nonly silver, other"));
    assert_eq!((e.join(" "), l.len()), ("silver".into(), 0));
    let (e, l) = seen(&format!("{src}trace bi up\ndepth 1\nlines data"));
    assert_eq!((e.join(" "), l.join(" ")), ("erp load silver gold bi other".into(), "erp>load load>silver silver>gold bi>gold other>load".into()));
}

#[test]
fn a_view_shows_only_the_reasons() {
    let (e, l) = seen(&format!("{DESIGN}why lake"));
    assert_eq!((e.join(" "), l.join(" ")), ("need goal1 lake d adr".into(), "need>goal1 d>lake need>d adr>goal1".into()));
    // A container is drawn with what's in it.
    let (e, _) = seen(&format!("{DESIGN}why hub"));
    assert_eq!(e.join(" "), "goal1 cap hub hub.fw hub.dbx app1 adr");
    let (e, _) = seen(&format!("{DESIGN}why hub.fw\ntrace bi up"));
    assert_eq!(e.join(" "), "goal1 hub hub.fw app1 d bi adr");
}

#[test]
fn a_named_view_brings_its_own_trace() {
    let m = model(&format!("{DESIGN}focus d\nview a {{ trace d up }}\nview b {{ why lake }}\nview c {{ focus bi }}\ntrace bi up"));
    let ask = |n: &str| m.named_view(n).unwrap().ask;
    assert!(ask("a").focus.is_none() && ask("a").why.is_none() && ask("a").trace.is_some_and(|t| t.of.path == "d"));
    assert!(ask("b").trace.is_none() && ask("b").why.is_some() && ask("c").focus == m.find("bi"));
}

#[test]
fn environments_leave_things_out() {
    let src = format!("{PII}{CHAIN}environment dev {{ without silver }}\n");
    let c = compile_with("t", &src, &example, &CompileOptions { env: Some("dev".into()), ..Default::default() });
    assert_eq!(up(&c.model, "gold.who"), "");
    assert_eq!(down(&c.model, "erp.orders"), "~load1");
}

/// A dataset with a class at one end of every shape that could go wrong.
fn quick(what: &str, src: &str) {
    let start = Instant::now();
    let c = compile("t", src, &example);
    let m = &c.model;
    mermarch_core::meaning::review(m);
    let all = m.walk(mermarch_core::ROOT);
    for &i in all.iter().take(1).chain(all.last()) {
        let of = Target { element: i, column: m[i].fields.first().map(|f| f.name.clone()), path: m[i].path.clone() };
        let whole = Target { column: None, ..of.clone() };
        for of in [of, whole] {
            for up in [true, false] {
                trace(m, &of, up);
                let mut m = m.clone();
                m.ask.trace = Some(mermarch_core::Along { of: of.clone(), up });
                m.ask.why = Some(of.clone());
                theme::dress(&mut view::view(&m, 1), &Default::default());
            }
            impact(m, &of);
        }
        why(m, i);
    }
    mermarch_core::register::table(m, "columns").unwrap();
    let took = start.elapsed().as_secs_f64();
    println!("{what}: {took:.2} s, {} elements, {:?}", all.len(), c.problems.first().map(ToString::to_string));
    assert!(took < 10.0, "{what} took {took:.1} s");
}

#[test]
fn hostile_shapes() {
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    let one = "class pii \"P\" { }\n";
    quick("long chain", &(format!("{one}d0 = dataset {{ class pii }}\n") + &list(19_998, &|i| format!("d{} = dataset\nd{i} -[data]-> d{}\n", i + 1, i + 1))));
    quick(
        "long chain of columns",
        &(format!("{one}d0 = dataset {{ x: int {{ class pii }} }}\n") + &list(19_998, &|i| format!("d{} = dataset {{ x: int {{ from d{i}.x }} }}\n", i + 1))),
    );
    quick(
        "chain of schedules",
        &(String::from("d0 = pipeline { starts \"05:00\"; takes \"1m\" }\n")
            + &list(9998, &|i| format!("d{} = pipeline {{ takes 1m; ready_by \"07:00\" }}\nd{i} -[data]-> d{}\n", i + 1, i + 1))),
    );
    quick(
        "every minute due",
        &(String::from("d0 = pipeline { starts \"05:00\"; takes \"1m\" }\n")
            + &list(9998, &|i| format!("d{0} = pipeline {{ takes 1m; ready_by \"{1:02}:{2:02}\" }}\nd{i} -[data]-> d{0}\n", i + 1, i / 60 % 24, i % 60))),
    );
    let nums = format!("let l = [{}]\n", list(240, &|i| format!("{i}, ")));
    quick(
        "dense loops",
        &format!("{one}{nums}for a in l {{ d[a] = dataset {{ class pii; ready_by \"07:00\" }} }}\nfor a in l {{ for b in l {{ if a != b {{ d[a] -[data]-> d[b] }} }} }}"),
    );
    quick(
        "dense runs",
        &format!(
            "{nums}for a in range(0, 9) {{ s[a] = pipeline {{ starts \"05:0{{a}}\"; takes 1h }} }}\nfor a in l {{ d[a] = pipeline {{ starts \"05:30\"; takes 1h; ready_by \"07:00\"; mode incremental }} }}\nfor a in l {{ for b in l {{ if a != b {{ d[a] -[data]-> d[b] }} }} }}"
        ),
    );
    quick("wide fan-in", &(format!("{one}all = dataset {{ x: int }}\n") + &list(19_990, &|i| format!("d{i} = dataset {{ y: int {{ class pii }} }}\nd{i} -[data]-> all\n"))));
    quick(
        "wide column fan-in",
        &format!(
            "{one}{}all = dataset {{ x: int {{ from {} }} }}",
            list(9000, &|i| format!("d{i} = dataset {{ y: int {{ class pii }} }}\n")),
            list(9000, &|i| format!("d{i}.y{}", if i < 8999 { ", " } else { "" }))
        ),
    );
    let classes = list(2000, &|i| format!("class c{i} \"C\" {{ }}\n"));
    quick(
        "many classes",
        &(format!("{classes}d0 = dataset {{ {} }}\n", list(2000, &|i| format!("class c{i}\n"))) + &list(9000, &|i| format!("d{} = dataset\nd{i} -[data]-> d{}\n", i + 1, i + 1))),
    );
    quick(
        "groups to groups",
        &format!(
            "{one}g = group {{ class pii\n{0}}}\nh = group {{\n{0}}}\n{1}",
            list(9000, &|i| format!("p{i} = pipeline {{ mode incremental }}\n")),
            "g -[data]-> h\nh -[data]-> g\n".repeat(500)
        ),
    );
    quick(
        "a contract with many columns",
        &format!(
            "k = contract {{\n{0}}}\nd = dataset {{ z: int }}\nd -[data]-> k\n{1}",
            list(9000, &|i| format!("c{i}: int\n")),
            list(9000, &|i| format!("r{i} = report\nk -[serves]-> r{i}\n"))
        ),
    );
    quick(
        "many platforms",
        &format!(
            "s = source\np = pipeline\ns -[data]-> p\n{}",
            list(9000, &|i| format!("a{i} = compute\np -[runs_on]-> a{i}\nb{i} = compute\ns -[runs_on]-> b{i}\nb{i} -[connects_to]-> b{}\n", (i + 1) % 9000))
        ),
    );
    quick(
        "many reasons",
        &format!(
            "pattern p \"P\" {{ for r in every requirement; make {{ }} }}\nd = dataset\n{}",
            list(9000, &|i| format!("r{i} = requirement\nx{i} = decision {{ addresses d, r{i}; choose p }}\n"))
        ),
    );
    quick(
        "long names",
        &format!(
            "{one}\"{0}\" = dataset {{ class pii }}\n{1}",
            "n".repeat(100_000),
            list(3000, &|i| format!("d{i} = dataset\n\"{}\" -[data]-> d{i}\n", "n".repeat(if i == 0 { 100_000 } else { 1 })))
        ),
    );
}

#[test]
fn lineage_takes_milliseconds() {
    let mut src = String::from("class pii \"P\" { }\n");
    for i in 0..1000 {
        src += &format!("d{i} = dataset {{\n");
        (0..10)
            .for_each(|c| src += &if i < 10 { format!("c{c}: int {{ class pii }}\n") } else { format!("c{c}: int {{ from d{}.c{c}, d{}.c{} }}\n", i - 10, i - 7, (c + 1) % 10) });
        src += "}\n";
        if i >= 10 {
            src += &format!("d{} -[data]-> d{i}\n", i - 10);
        }
    }
    let m = compile("t", &src, &example).model;
    let last = target(&m, "d999.c3");
    let time = |what: &str, f: &mut dyn FnMut()| {
        let best = (0..5)
            .map(|_| {
                let s = Instant::now();
                f();
                s.elapsed().as_secs_f64() * 1000.0
            })
            .fold(f64::MAX, f64::min);
        println!("{what}: {best:.1} ms");
        assert!(best < 500.0, "{what} took {best:.0} ms");
    };
    assert_eq!(marks(&m).len(), 1000 + 9900);
    let plain = src.replace("class pii }", "unit a }");
    time("compile without classes", &mut || drop(compile("t", &plain, &example)));
    time("compile, classes included", &mut || drop(compile("t", &src, &example)));
    time("trace a column", &mut || drop(trace(&m, &last, true)));
    time("trace a dataset", &mut || drop(trace(&m, &target(&m, "d0"), false)));
    time("impact", &mut || drop(impact(&m, &target(&m, "d0"))));
    time("why", &mut || drop(why(&m, Id(1))));
    time("checks", &mut || drop(mermarch_core::checks::review(&m)));
}

/// Up and down are one relation read from each end, and a class goes exactly
/// where a trace down from its column goes. Random designs, groups and loops
/// included, have to agree.
#[test]
fn every_walk_tells_the_same_story() {
    let mut seed = 7u64;
    let mut roll = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    for _ in 0..150 {
        let names: Vec<String> = (0..9).map(|i| if i < 6 { format!("g{}.d{i}", i / 2) } else { format!("d{i}") }).collect();
        let mut body = vec![String::new(); 9];
        for (i, b) in body.iter_mut().enumerate().filter(|b| b.0 != 8) {
            for c in 0..2 {
                let from = match roll(4) {
                    0 => format!(" {{ from {}.c{} }}", names[roll(8)], roll(2)),
                    1 => format!(" {{ from {} }}", names[roll(9)]),
                    _ => String::new(),
                };
                // A column can't come from only itself.
                let from = if from.contains(&format!("{}.c{c} ", names[i])) { String::new() } else { from };
                let from = if i == 0 && c == 0 { " { class pii }" } else { &from };
                *b += &format!("c{c}: int{from}\n");
            }
        }
        let mut src = String::from("class pii \"P\" { }\n");
        (0..3).for_each(|g| src += &format!("g{g} = group {{\nd{} = dataset {{\n{}}}\nd{} = dataset {{\n{}}}\n}}\n", g * 2, body[g * 2], g * 2 + 1, body[g * 2 + 1]));
        (6..9).for_each(|i| src += &format!("d{i} = dataset {{\n{}}}\n", body[i]));
        for _ in 0..roll(8) {
            let any = |k: usize| if k < 9 { names[k].clone() } else { format!("g{}", k - 9) };
            let (a, b) = (any(roll(12)), any(roll(12)));
            if !a.starts_with(&b) && !b.starts_with(&a) {
                src += &format!("{a} -[data]-> {b}\n");
            }
        }
        let m = model(&src);
        let all: Vec<Id> = m.walk(mermarch_core::ROOT);
        let of = |i: Id, k: Option<usize>| target(&m, &k.map_or(m[i].path.clone(), |k| format!("{}.c{k}", m[i].path)));
        let has = |t: &Target, up: bool, want: Id| trace(&m, t, up).found.iter().any(|f| f.element == want);
        // A group is only named when a line ends at it, so this is about datasets.
        let sets: Vec<Id> = all.iter().copied().filter(|&i| m[i].is_leaf()).collect();
        for &a in &sets {
            for &b in &sets {
                if a != b {
                    assert_eq!(has(&of(a, None), false, b), has(&of(b, None), true, a), "{} {}\n{src}", m[a].path, m[b].path);
                }
            }
        }
        // Columns by name when some are listed, and all of them otherwise.
        let first = m.find("g0.d0").unwrap();
        let reached = trace(&m, &of(first, Some(0)), false).found;
        for &i in all.iter().filter(|&&i| i != first && !m[i].path.ends_with("g0")) {
            let marked = |l: &[mermarch_core::Mark]| !l.is_empty();
            assert_eq!(marked(&m[i].classes), reached.iter().any(|f| f.element == i), "{}\n{src}", m[i].path);
            for (k, f) in m[i].fields.iter().enumerate() {
                let back = has(&of(i, Some(k)), true, first);
                assert!(!marked(&f.classes) || back, "{} {k}\n{src}", m[i].path);
            }
        }
    }
}

/// The lines nobody wrote.
fn joined(m: &Model) -> Vec<String> {
    m.edges.iter().zip(lines(m)).filter(|(e, _)| e.origin.is_inferred()).map(|(e, l)| format!("{l} {}", e.relation)).collect()
}

#[test]
fn mapped_datasets_get_a_line() {
    let src = "a = dataset { x: int; y: int }\nb = dataset { x: int { from a.x }; y: int { from a.y, a.x } }\nc = dataset { x: int { from b.x, a.y } }\n";
    let m = model(src);
    assert_eq!(joined(&m), ["a>b data", "a>c data", "b>c data"]);
    assert!(matches!(&m.edges[0].origin, Origin::Inferred { why } if why == "`b.x` comes from `a.x`"));
    assert_eq!(seen(&format!("{src}trace c.x up")).1, ["a>b", "a>c", "b>c"]);
    // A line drawn for `a.x` alone doesn't show what only `a.y` leads to.
    assert_eq!(seen(&format!("{src}trace a.x down")).1, ["a>b", "b>c"]);
    // The answers come from the columns, as they did before.
    let f = trace(&m, &target(&m, "c"), true).found;
    assert!(f.iter().all(|f| f.by == "from"));
    let two = "a = dataset { x: int }\nb = dataset { x: int { from a.x } }\n";
    for (way, want) in [
        ("a -[data]-> b", &[][..]),
        ("b -[reads]-> a", &[]),
        ("p = pipeline\nq = pipeline\na -[data]-> p -[data]-> q -[writes]-> b", &[]),
        ("g = group { p = pipeline }\na -[data]-> g\ng -[writes]-> b", &[]),
        ("a -> b", &["a>b data"]),
        ("b -[data]-> a", &["a>b data"]),
        ("mid = dataset\na -[data]-> mid -[data]-> b", &["a>b data"]),
        ("p = pipeline\na -[data]-> p", &["a>b data"]),
    ] {
        assert_eq!(joined(&model(&format!("{two}{way}\n"))), want, "{way}");
    }
    // An environment without the source has nothing to join.
    let c = compile_with("t", &format!("{two}environment e {{ without a }}\n"), &example, &CompileOptions { env: Some("e".into()), ..Default::default() });
    assert!(joined(&c.model).is_empty());
}

#[test]
fn a_formula_names_its_columns() {
    let src = "a = dataset { total: int; other: int }\nb = dataset { other: int }\ns = metric { formula \"sum(total) / count(other)\" }\na -> s\nb -> s\n";
    let m = model(src);
    assert_eq!((down(&m, "a.total"), down(&m, "a.other"), up(&m, "s")), ("s1".into(), "".into(), "a(total)1".into()));
    assert_eq!(told(&m, &impact(&m, &target(&m, "a.total")).found), "s1");
    let f = &trace(&m, &target(&m, "a.total"), false).found[0];
    assert_eq!((f.by, f.next_to.path.as_str()), ("formula", "a.total"));
    assert_eq!(down(&model(&src.replace("count(other)", "count(a.other)")), "a.other"), "s1");
}

#[test]
fn hostile_mappings() {
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    // Every source reaches every target through one pipeline, or through none.
    let sets = |line: &str| {
        format!("p = pipeline\n{}", list(4000, &|i| format!("a{i} = dataset {{ x: int }}\nb{i} = dataset {{ x: int {{ from a{i}.x }} }}\n{}", line.replace('#', &i.to_string()))))
    };
    quick("one hub", &sets("a# -[data]-> p -[writes]-> b#\n"));
    quick("no lines", &sets(""));
    quick("a long way round", &(sets("a# -[data]-> p\nq# = pipeline\n") + &list(3999, &|i| format!("q{i} -[data]-> q{}\n", i + 1)) + "p -[data]-> q0\n"));
    quick(
        "many metrics",
        &(format!("d = dataset {{ {} }}\n", list(2000, &|i| format!("c{i}: int\n")))
            + &list(4000, &|i| format!("m{i} = metric {{ formula \"sum(c{}) + c1 + c2\" }}\nd -> m{i}\n", i % 2000))),
    );
}

#[test]
fn the_worked_example_shows_where_data_goes() {
    let src = example("governed.mermarch").unwrap();
    let c = compile("t", &src, &example);
    assert_eq!(say(&c.problems), "");
    assert_eq!(say(&mermarch_core::meaning::review(&c.model)), "");
    assert_eq!(marks(&c.model), ["shop.orders pii", "bronze pii", "bronze.email pii"]);
    assert!(mermarch_core::register::table(&c.model, "columns").unwrap().contains("| `shop.orders.email` | - | `pii` (inferred) |"));
    let view = |name: &str| {
        let c = compile_with("t", &src, &example, &CompileOptions { view: Some(name.into()), ..Default::default() });
        assert_eq!(say(&c.problems), "");
        lines(&view::view(&c.model, 0))
    };
    assert_eq!(view("lineage"), ["shop.orders>bronze", "bronze>gold"]);
    assert_eq!(view("path"), ["shop.orders>bronze", "bronze>gold", "gold>report"]);
    assert_eq!(view("why"), ["spare[gold]>recover", "adr1>recover"]);
    assert!(!view("test").iter().any(|l| l.contains("report")));
}

#[test]
fn a_trace_can_say_how_it_starts() {
    let words = |path: &str| {
        let m = model(&format!("a = source\nb = dataset\nc = dataset\na -[data]-> b -[data]-> c\ntrace t {{ {path} }}\n"));
        m.traces[0].steps.iter().map(|s| s.label.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(words(r#"a "At 6am" -> b "Copied" -> c "**Cleaned**""#), ["At 6am. Copied", "Cleaned"]);
    assert_eq!(words(r#"a "At **6am**." -> b "Copied" -> c"#), ["At 6am. Copied", ""]);
    assert_eq!(words(r#"a "At 6am" -> b"#), ["At 6am"]);
    assert_eq!(words(r#"a -> b "Copied""#), ["Copied"]);
}

#[test]
fn a_view_can_show_every_line_again() {
    let m = model("a = app\nb = dataset\nlines data\na -> b\na -[data]-> b\nview every { lines all }\nview same {}\n");
    assert!(m.named_view("every").unwrap().ask.lines.is_empty());
    assert_eq!(m.named_view("same").unwrap().ask.lines.len(), 1);
}

#[test]
fn a_column_can_come_from_nothing() {
    let src = "class pii\na = source { x: string { class pii } }\nb = dataset { x: string { from a.x }\n label: string { from none }\n loose: string }\na -[data]-> b\n";
    let m = model(src);
    let of = |c: &str| m[m.find("b").unwrap()].field(c).unwrap().classes.len();
    assert_eq!((of("x"), of("label"), of("loose")), (1, 0, 1));
    let bad = compile("t", &src.replace("from none", "from none\n from a.x"), &example);
    assert!(bad.problems.iter().any(|p| p.code == "E214"), "{:?}", bad.problems);
}

#[test]
fn columns_share_types() {
    let types = "type money: decimal(18, 2) { unit AUD; class pii }\ntype price: money { how \"per GJ\" }\n";
    let m = model(&format!("a = dataset {{\n x: money\n y: price {{ unit NZD }}\n z: string key\n}}\n{types}class pii\n"));
    let a = &m[m.find("a").unwrap()];
    let of = |c: &str| {
        let f = a.field(c).unwrap();
        (f.kind.clone(), f.unit.clone(), f.how.clone(), f.classes.len())
    };
    assert_eq!(of("x"), ("decimal(18, 2)".into(), "AUD".into(), "".into(), 1));
    assert_eq!(of("y"), ("decimal(18, 2)".into(), "NZD".into(), "per GJ".into(), 1));
    for (bad, code) in
        [("type a: b\ntype b: a\nd = dataset { x: a }", "E601"), ("type a: int\ntype a: int", "E208"), ("type a: int key", "E214"), ("d = dataset { type a: int }", "E213")]
    {
        let c = compile("t", bad, &example);
        assert!(c.problems.iter().any(|p| p.code == code), "{bad}: {:?}", c.problems);
    }
    // It's still free as a name and as a property.
    model("kind shop.tap : service { type: text }\nt = shop.tap { type big }\n");
}

/// Each card's columns, `?` on one that's only possible, then the lines that
/// join a column to a column.
fn drawn(src: &str) -> (String, String) {
    let v = shown(src);
    let cards = v.walk(mermarch_core::ROOT).into_iter().filter(|&i| !v[i].fields.is_empty());
    let cards = cards.map(|i| format!("{}({})", v[i].path, v[i].fields.iter().map(|f| format!("{}{}", f.name, if f.maybe { "?" } else { "" })).collect::<Vec<_>>().join(",")));
    let end = |i: Id, row: Option<usize>| format!("{}{}", v[i].path, row.map_or(String::new(), |k| format!(".{}", v[i].fields[k].name)));
    let mut lines: Vec<String> = v.edges.iter().filter(|e| e.rows != (None, None)).map(|e| format!("{}>{}", end(e.from, e.rows.0), end(e.to, e.rows.1))).collect();
    lines.sort();
    (cards.collect::<Vec<_>>().join(" "), lines.join(" "))
}

const SALES: &str = "till = dataset { id: int key; amount: int; mail: string }\n\
    clean = dataset { id: int { from till.id }; amount: int { from till.amount }; who: string { from till.mail } }\n\
    day = dataset { total: int { from clean.amount }; mean: int { from clean.amount, clean.id } }\n\
    till -[data]-> clean -[data]-> day\nshow columns\n";

#[test]
fn a_traced_column_is_drawn_by_its_columns() {
    let (cards, lines) = drawn(&format!("{SALES}trace day.total up"));
    assert_eq!((cards.as_str(), lines.as_str()), ("till(amount) clean(amount) day(total)", "clean.amount>day.total till.amount>clean.amount"));
    let (cards, lines) = drawn(&format!("{SALES}trace till.mail down"));
    assert_eq!((cards.as_str(), lines.as_str()), ("till(mail) clean(who)", "till.mail>clean.who"));
    // Tracing a whole dataset, or not asking for columns, is as it was.
    assert_eq!(drawn(&format!("{SALES}trace day up")).1, "");
    assert_eq!(drawn(&format!("{}trace day.total up", SALES.replace("show columns", ""))).1, "");
}

#[test]
fn a_flow_down_the_page_lists_the_columns_and_joins_the_cards() {
    let (cards, lines) = drawn(&format!("{SALES}direction down\ntrace day.total up"));
    assert_eq!((cards.as_str(), lines.as_str()), ("till(amount) clean(amount) day(total)", ""));
}

#[test]
fn a_column_nobody_can_name_is_marked() {
    let src = "a = dataset { x: int; y: int }\nb = dataset { z: int }\na -[data]-> b\nshow columns\ntrace b.z up";
    assert_eq!(drawn(src).0, "a(Any column?) b(z)");
}

#[test]
fn a_column_line_goes_through_the_pipeline() {
    let src = "a = dataset { x: int; y: int }\np = pipeline\nb = dataset { z: int { from a.x } }\nidle = pipeline\na -[data]-> p -[writes]-> b\na -[data]-> idle\nshow columns\ntrace b.z up";
    let v = shown(src);
    assert!(v.find("p").is_some() && v.find("idle").is_none());
    let (_, lines) = drawn(src);
    assert!(lines.starts_with("a.x>p") && lines.contains(">b.z"), "{lines}");
}

#[test]
fn a_note_on_a_column_is_kept() {
    let m = model("a = dataset { x: int { note \"Rounded to cents\" } }\nenvironment dev { extend a { x: int { unit AUD } } }");
    let f = m[m.find("a").unwrap()].field("x").unwrap();
    assert_eq!(f.note, "Rounded to cents");
    let src = "a = dataset { x: int { note \"Rounded to cents\" } }\nenvironment dev { extend a { x: int { unit AUD } } }";
    let c = compile_with("t", src, &example, &CompileOptions { env: Some("dev".into()), ..Default::default() });
    let f = c.model[c.model.find("a").unwrap()].field("x").unwrap();
    assert_eq!((f.note.as_str(), f.unit.as_str()), ("Rounded to cents", "AUD"));
}
