//! Bad input gives problems. It never crashes or hangs.

mod common;
use common::*;
use mermarch_core::{CompileOptions, Compiled, Date, Origin, ROOT, Stage, access, compile, eject, explain, focus, meaning, register, theme, view};
use std::time::Instant;

/// Everything a caller can do with a file, whatever is in it.
fn all(src: &str) -> bool {
    let options = CompileOptions { env: Some("prod".into()), view: Some("v".into()), draws: None, strict: true, today: Date::read("2026-12-25") };
    let strict = stages(src, &options);
    let options = CompileOptions::default();
    let c = stages(src, &options);
    assert!(!c.failed() || strict.failed());
    let m = &c.model;
    meaning::review(m);
    for t in register::TABLES {
        let told = register::table(m, t);
        assert!(told.is_ok() || told.unwrap_err().contains("too"), "only size stops a table");
    }
    let t = theme::choose(m, None, None, &example).unwrap_or_default();
    for depth in 0..3 {
        theme::dress(&mut view::view(m, depth), &t);
    }
    for i in m.walk(ROOT).into_iter().take(3).chain([ROOT]) {
        explain::explain(m, i, &|f| f.into());
        let _ = access::readers(m, i);
        theme::dress(&mut focus::focus(m, i, 0), &t);
    }
    m.patterns.iter().take(20).for_each(|p| drop(eject::eject(m, &p.name)));
    serde_json::to_string(m).unwrap();
    c.failed()
}

/// Every stage, with each pattern made whether or not someone chose it.
fn stages(src: &str, options: &CompileOptions) -> Compiled {
    let mut st = Stage::start("t.mermarch", src, &example, options);
    let patterns = st.model().patterns.clone();
    let found: Vec<_> = patterns.iter().map(|p| st.matches(&p.each, &p.vars)).collect();
    for (p, found) in patterns.iter().zip(&found) {
        found.iter().for_each(|f| st.run(&p.make, f, Origin::Generated { from: p.name.clone(), at: p.at.clone(), decision: None }));
    }
    st.settle();
    st.choose();
    st.resolve();
    st.govern("test");
    for r in st.model().checks.clone() {
        for f in st.matches(&r.each, &r.vars) {
            r.needs.iter().for_each(|n| {
                let _ = st.holds(n, &f);
            });
            r.says.iter().for_each(|e| drop(st.text(e, &f)));
        }
    }
    st.finish()
}

fn quick(what: &str, src: &str) -> bool {
    let start = Instant::now();
    let failed = all(src);
    let took = start.elapsed().as_secs_f64();
    println!("{what}: {took:.2} s, {}", if failed { "refused" } else { "accepted" });
    // Loose, for slow shared machines. Without its guard, a case takes minutes.
    assert!(took < 30.0, "{what} took {took:.1} s");
    failed
}

#[test]
fn files_cut_off_anywhere() {
    for f in ["board", "company", "meaning", "network", "platform", "request", "rich", "styles", "themes/brand"] {
        let src = example(&format!("{f}.mermarch")).unwrap();
        for i in (0..src.len()).filter(|&i| src.is_char_boundary(i)) {
            let c = compile("t.mermarch", &src[..i], &example);
            if i % 5 == 0 {
                all(&src[..i]);
            }
            // The start of a file, taken away, is just as odd.
            let c = c.problems.len() + compile("t.mermarch", &src[i..], &example).problems.len();
            assert!(c < 500);
        }
        let files = |p: &str| p.strip_prefix("cut").and_then(|n| n.split('.').next()?.parse().ok()).and_then(|n: usize| src.get(..n)).map(String::from);
        (0..src.len()).for_each(|i| drop(theme::load(&format!("cut{i}.mermarch"), "", &files)));
    }
}

/// The blocks of `spec.md` use every form there is.
fn forms() -> String {
    let text = include_str!("spec.md");
    let blocks: String = text.split("```").skip(1).step_by(2).collect::<Vec<_>>().join("\n");
    blocks + "\ntrace erp.invoices up\nwhy orders\nfollow daily\nmoved a.b to erp\nif count([1]) > 0 and not (1 == 2) { x1 = app } else if yes { x2 = app } else { x3 = app }\n"
}

#[test]
fn every_form_cut_off_anywhere() {
    let src = forms();
    for i in (0..src.len()).filter(|&i| src.is_char_boundary(i)) {
        if i % 11 == 0 {
            all(&src[..i]);
        } else if i % 3 == 0 {
            all_quietly(&src[..i]);
            all_quietly(&src[i..]);
        }
    }
}

#[test]
fn every_word_missing_or_doubled() {
    let src = forms();
    let words: Vec<&str> = src.split_inclusive([' ', '\n']).collect();
    for i in 0..words.len() {
        all_quietly(&[&words[..i], &words[i + 1..]].concat().concat());
        all_quietly(&[&words[..i], &words[i..=i], &words[i..]].concat().concat());
        all_quietly(&[&words[..i], &["{"], &words[i..]].concat().concat());
    }
}

#[test]
fn modules_that_never_end() {
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    assert!(quick("circle", &list(5000, &|i| format!("module m{i} {{ x = m{} }}\ny{i} = m{i}\n", (i + 1) % 5000))));
    assert!(quick("two circles", "module a { x = b; y = c }\nmodule b { x = a }\nmodule c { x = c }\nmodule d { x = a }\nq = d\n"));
    assert!(quick("chain", &(list(3000, &|i| format!("module m{i} {{ x = m{} }}\n", i + 1)) + "module m3000 { x = app }\ny = m0\n")));
    assert!(quick("doubling", &(list(40, &|i| format!("module m{i} {{ x = m{0}; y = m{0} }}\n", i + 1)) + "module m40 { x = app }\ny = m0\n")));
    assert!(quick("loops in modules", "module a { for i in range(1, 9000) { for j in range(1, 9000) { for k in range(1, 9000) { x[i, j, k] = app } } } }\nq = a\n"));
    assert!(quick("empty loops in modules", "module a { for i in range(1, 9000) { for j in range(1, 9000) { } } }\nmodule b { for i in range(1, 9000) { x[i] = a } }\nq = b\n"));
    assert!(quick("many given", &format!("module a {{ {} }}\nfor i in range(1, 5000) {{ x[i] = a }}\n", list(3000, &|i| format!("given g{i}: number {{ default 1 }}\n")))));
    assert!(quick(
        "long text given",
        &format!("module a {{ given t: text; x = app \"{{t}}\" }}\nlet t = \"{}\"\nfor i in range(1, 9000) {{ x[i] = a {{ t \"{{t}}\" }} }}\n", "**a** b ".repeat(10_000))
    ));
    assert!(quick(
        "wide",
        &(list(1000, &|i| format!("module m{i} {{ x = {} }}\n", if i < 999 { format!("m{}", i + 1) } else { "app".into() })) + &list(1000, &|i| format!("y{i} = m{i}\n")))
    ));
}

#[test]
fn values_that_never_end() {
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    assert!(quick("ranges", &format!("let a = [{}]\nb = app\n", "range(1, 10000), ".repeat(20_000))));
    assert!(quick("ranges in loops", "for i in range(1, 9000) { for j in range(1, 9000) { let r = range(1, 9999) } }\n"));
    assert!(quick("lists in loops", &format!("for i in range(1, 9000) {{ for j in range(1, 90) {{ let r = [{}] }} }}\n", "1, ".repeat(9000))));
    assert!(quick("backwards and huge", "let a = range(9, 1)\nlet b = range(1, 18446744073709551615)\nlet c = range(18446744073709551615)\nx = app\n"));
    assert!(quick(
        "replacing",
        &format!("let a0 = \"{}\"\n{}x = app\n", "a".repeat(1000), list(20, &|i| format!("let a{} = replace(a{i}, \"a\", \"{}\")\n", i + 1, "a".repeat(1000))))
    ));
    assert!(quick("joining", &format!("let l = range(1, 9999)\nlet a = join(l, \"{}\")\nx = app\n", ", ".repeat(5000))));
    assert!(quick("comparing", &format!("let a = \"{0}\"\nlet b = \"{0}\"\nfor i in range(1, 9000) {{ for j in range(1, 9000) {{ if a == b {{ }} }} }}\n", "x".repeat(90_000))));
    quick("long tests", &format!("if {} {{ x = app }}\nif {} {{ x = app }}\n", "1 == 1 and ".repeat(50_000) + "yes", "not ".repeat(50_001) + "no"));
    assert!(quick("deep tests", &format!("if {}yes {{ }}\n", "(".repeat(50_000))));
    assert!(quick("deep calls", &format!("let a = {}\n", "lower(".repeat(50_000))));
    quick("many arms", &format!("if no {{ }} {}\nx = app", "else if no { }\n".repeat(50_000)));
}

#[test]
fn kinds_from_hostile_files() {
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    assert!(quick(
        "circle of kinds",
        &(list(5000, &|i| format!("kind k{i} : k{} {{ p{i}: text {{ default a }} }}\n", (i + 1) % 5000)) + &list(5000, &|i| format!("x{i} = k{i}\n")))
    ));
    assert!(quick("chain of kinds", &(list(5000, &|i| format!("kind k{} : k{i}\n", i + 1)) + "kind k0\nx = k5000\n")));
    assert!(quick("defaults", &format!("kind k {{ {} }}\nfor i in range(1, 9000) {{ x[i] = k }}\n", list(5000, &|i| format!("p{i}: number {{ default 1 }}\n")))));
    quick("free properties", &format!("a = box {{\n{}}}\n", list(50_000, &|i| format!("p{i} v{i}\n"))));
    // `(a+)+` and the like must not take time that doubles with each letter.
    for p in ["^(a+)+$", "^(a|aa)*b$", "(a?){300}a{300}$", "((a{1,30}){1,30})$", "^(.*)*x$"] {
        assert!(quick(p, &format!("kind k {{ t: text {{ matching \"{p}\" }} }}\nlet t = \"{}!\"\nfor i in range(1, 9000) {{ x[i] = k {{ t \"{{t}}\" }} }}\n", "a".repeat(9000))));
    }
    assert!(quick("bad patterns", &list(3000, &|i| format!("kind k{i} {{ t: text {{ matching \"((((a{{1000}}){{1000}}){{1000}}){{1000}}){{1000}}\" }} }}\n"))));
}

#[test]
fn rules_and_patterns_from_hostile_files() {
    let many = "for i in range(1, 3000) { d[i] = dataset { x: int } }\n";
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    assert!(quick("every by every", &format!("{many}rule r {{ for a in every dataset; for b in every dataset; for c in every column; needs a == b }}\n")));
    assert!(quick("pattern by pattern", &format!("{many}pattern p {{ for a in every dataset; for b in every dataset; make {{ x[a, b] = app }} }}\n")));
    quick("many rules", &format!("{many}{}", list(3000, &|i| format!("rule r{i} {{ for a in every dataset where a.owner == x{i}; says \"{{a.label}}\" }}\n"))));
    quick("inside", &format!("{many}rule r {{ for a in every dataset where a.tones == 1 or a.nope == 2; needs a.x.y.z == 1; says \"{{a.x}} {{b}}\" }}\n"));
    quick("views", &(String::from("a -> b\n") + &list(9000, &|i| format!("view v{i} {{ only a, b, c; use nope{i}; trace a up }}\nstyle s{i} {{ look bar }}\n"))));
    quick(
        "environments",
        &(list(3000, &|i| format!("a{i} = app {{ owner x }}\nextend b{i} {{ tip \"x\" }}\n"))
            + &format!("environment prod {{ {} }}\n", list(3000, &|i| format!("extend a{i} {{ owner y }}\nwithout a{i}, zz{i}\n")))),
    );
    quick("moves", &(String::from("x = app\n") + &list(9000, &|i| format!("moved a{i} to x\nmoved q to a{i}\n"))));
    quick(
        "waivers",
        &(String::from("x = app\nrule r { for a in every app }\n") + &list(5000, &|i| format!("waive r on a{i}.b {{ because x }}\ncontrol c{i} {{ evidence r, x, zz{i} }}\n"))),
    );
    quick("columns from columns", &(list(9000, &|i| format!("d{i} = dataset {{ x: int {{ from d{}.x, d{i}.y }} }}\n", (i + 1) % 9000)) + "d0 -> d1\n"));
}

#[test]
fn patterns_and_decisions_from_hostile_files() {
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    let many = "for i in range(1, 3000) { r[i] = requirement { rpo 1h }; d[i] = dataset }\n";
    let one = "pattern p { for r in every requirement; make { x[r] = app; x[r] -[satisfies]-> r } }\n";
    let to = |n: usize| list(n, &|i| format!("{}r[{}]", if i > 0 { ", " } else { "" }, i + 1));
    quick("open choices", &format!("{many}{one}"));
    quick("one decision for all", &format!("{many}{one}a = decision {{ addresses {}; choose p }}\n", to(3000)));
    quick("a decision each", &format!("{many}{one}{}", list(3000, &|i| format!("a{i} = decision {{ addresses r[{}]; choose p }}\n", i + 1))));
    quick("every decision for one", &format!("{many}{one}{}", list(3000, &|i| format!("a{i} = decision {{ addresses r[1]; choose p; over z{i} }}\n"))));
    quick("every decision for all", &format!("{many}{one}{}", list(60, &|i| format!("a{i} = decision {{ addresses {}; choose z{i} }}\n", to(3000)))));
    quick(
        "patterns by decisions",
        &format!(
            "{many}{}{}",
            list(300, &|i| format!("pattern p{i} {{ for r in every requirement; make {{ x{i}[r] = app }} }}\n")),
            list(300, &|i| format!("a{i} = decision {{ addresses r[{}]; choose p{i}; over {} }}\n", i + 1, list(300, &|j| format!("p{j}, "))))
        ),
    );
    quick(
        "all of all",
        &format!("{many}pattern p {{ for r in every requirement; for d in every dataset; make {{ x[r, d] = app }} }}\na = decision {{ addresses {}; choose p }}\n", to(3000)),
    );
    quick(
        "the same name",
        &format!("{many}pattern p {{ for r in every requirement; make {{ x = app; r[1] = app; \"a b\" = app }} }}\na = decision {{ addresses {}; choose p }}\n", to(3000)),
    );
    quick("patterns with one name", &format!("{many}{}a = decision {{ addresses {}; choose p }}\n", one.repeat(2000), to(3000)));
    quick(
        "no element",
        &format!(
            "{many}pattern p {{ for a in range(1, 9000); for b in range(1, 9000); make {{ x[a, b] = app }} }}\n{}",
            list(3000, &|i| format!("a{i} = decision {{ choose p }}\n"))
        ),
    );
    quick("long names", &format!("\"{0}\" = requirement\npattern \"{0}\" {{ for r in every requirement; make {{ x[r] = app \"{{r.label}}\" }} }}\n", "n".repeat(500_000)));
    let deep = format!("{}y = app{}", "x = group { ".repeat(55), " }".repeat(55));
    quick("deep patterns", &format!("r = requirement\npattern p {{ for r in every requirement; make {{ {deep} }} }}\na = decision {{ addresses r; choose p }}\n"));
    quick(
        "patterns that use modules",
        &format!(
            "{many}module m {{ for i in range(1, 9000) {{ y[i] = app }} }}\npattern p {{ for r in every requirement; make {{ x[r] = m }} }}\na = decision {{ addresses {}; choose p }}\n",
            to(3000)
        ),
    );
}

#[test]
fn governance_from_hostile_files() {
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    let many = "for i in range(1, 3000) { d[i] = dataset { x: int } }\n";
    let rule = "rule r { for a in every dataset; needs a.owner; says \"{a.label} has no owner\" }\n";
    quick("findings", &format!("{many}{}", list(300, &|i| rule.replace("rule r", &format!("rule r{i}")))));
    quick("waivers", &format!("{many}{rule}{}", list(3000, &|i| format!("waive r on d[{}] {{ because \"x\"; by y; until \"2026-01-01\" }}\n", i + 1))));
    quick("waivers of one", &format!("{many}{rule}{}", "waive r on d[1] { because \"x\"; by y; until \"2027-01-01\" }\n".repeat(20_000)));
    let nested = format!("{}d = dataset{}\n", "g = group { ".repeat(50), " }".repeat(50));
    quick("waivers around", &format!("{nested}{rule}{}", "waive r on g { because \"x\"; by y; until \"9999-99-99\" }\n".repeat(5000)));
    quick("long words", &format!("{many}rule r {{ for a in every dataset; says \"{}\" }}\n", "w".repeat(90_000)));
    quick("evidence", &format!("{many}{rule}{}", list(3000, &|i| format!("control c{i} {{ evidence r, d[{}] }}\n", i + 1))));
    // Roles that join each other, and long chains of them.
    let roles = |n: usize, by: usize| list(n, &|i| format!("r{i} = role\np{i} = person\np{i} -[member_of]-> r{i}\nr{i} -[member_of]-> r{}\n", (i + by) % n));
    quick("a circle of roles", &format!("{}d = dataset\n{}", roles(3000, 1), list(3000, &|i| format!("r{i} -[grants]-> d\n"))));
    quick(
        "a chain of roles",
        &format!(
            "{}p = person\np -[member_of]-> r0\n{}",
            list(3000, &|i| format!("r{i} = role\n")),
            list(2999, &|i| format!("r{i} -[member_of]-> r{}\nr{i} -[grants]-> d\n", i + 1))
        ),
    );
    quick(
        "roles by people by data",
        &format!("{many}role1 = role\n{}{}", list(3000, &|i| format!("p{i} = person\np{i} -[member_of]-> role1\n")), list(3000, &|i| format!("role1 -[grants]-> d[{}]\n", i + 1))),
    );
    quick(
        "everyone to everything",
        &format!(
            "g = group {{ {} }}\nr = role\ng -[member_of]-> r\nr -[member_of]-> g\nr -[grants]-> g\ng -[grants]-> r\ng -[grants]-> g\n",
            list(3000, &|i| format!("p{i} = person\n"))
        ),
    );
    quick("straight to people", &format!("p = person\nb = dataset {{ tone bronze }}\n{}", "p <-[grants]-> b\n".repeat(9000)));
}

/// Includes load once each, however they're arranged.
#[test]
fn includes_that_never_end() {
    let files = |p: &str| p.strip_prefix('f').and_then(|n| n.split('.').next()?.parse::<usize>().ok()).map(|n| format!("include \"f{}.mermarch\"\nkind k{n}\n", n + 1));
    let c = compile("t", "include \"f0.mermarch\"\na = app", &files);
    expect(&say(&c.problems), "included through more than 32 others", "");
    let files = |p: &str| p.strip_prefix('f').and_then(|n| n.split('.').next()?.parse::<usize>().ok()).map(|n| format!("x = group {{ include \"f{}.mermarch\" }}\n", n + 1));
    let c = compile("t", "include \"f0.mermarch\"\na = app", &files);
    expect(&say(&c.problems), "included through more than 32 others", "");
    let files = |p: &str| p.starts_with('f').then(|| "include \"f0.mermarch\"\ninclude \"f1.mermarch\"\n".to_string());
    assert!(!compile("t", "include \"f0.mermarch\"\na = app", &files).failed());
}

#[test]
fn swapped_characters() {
    let src = example("meaning.mermarch").unwrap() + &example("styles.mermarch").unwrap() + &forms();
    let odd: Vec<char> = "{}[]()\"\\$*`<^_;,.:=->#\n\u{0}\u{FEFF}\u{202E}é😀".chars().collect();
    let chars: Vec<char> = src.chars().collect();
    for i in 0..chars.len() {
        let mut c = chars.clone();
        c[i] = odd[i * 7 % odd.len()];
        all_quietly(&c.into_iter().collect::<String>());
    }
}

fn all_quietly(src: &str) {
    let c = compile("t.mermarch", src, &example);
    view::view(&c.model, 1);
    meaning::review(&c.model);
}

#[test]
fn deep_nesting() {
    let n = 20_000;
    assert!(quick("groups", &"a = group \"A\" {\n".repeat(n)));
    assert!(quick("lists", &format!("let a = {}", "[".repeat(n))));
    assert!(quick("records", &format!("let a = {}", "{a: ".repeat(n))));
    assert!(quick("indexes", &format!("{}\n", "a[".repeat(n))));
    assert!(quick("loops", &"for a in [1] {".repeat(n)));
    assert!(quick("braces", &"{".repeat(n)));
    assert!(quick("closing", &"}".repeat(n)));
    assert!(quick("style", &"style a {".repeat(n)));
    assert!(quick("fractions", &format!("a = app \"${}$\"", "\\frac{".repeat(n))));
    assert!(quick("roots", &format!("a = app \"$x{}$\"", "\\sqrt".repeat(n))));
    assert!(quick("scripts", &format!("a = app \"$x{}$\"", "{".repeat(n))));
    quick("stars", &format!("a = app \"{}x{}\"", "*a **b ".repeat(n / 2), "** c* ".repeat(n / 2)));
    quick("formula", &format!("a = metric {{ formula \"{}1\" }}", "(".repeat(n)));
    // Lists that hold lists, one line at a time.
    let mut chain = String::from("let a0 = [1]\n");
    (1..n).for_each(|i| chain += &format!("let a{i} = [a{}]\n", i - 1));
    assert!(quick("chained lists", &chain));
}

#[test]
fn huge_loops() {
    let list = "let l = range(1, 3000)\n";
    assert!(quick("empty loops", &format!("{list}for a in l {{ for b in l {{ for c in l {{ }} }} }}")));
    assert!(quick("elements", &format!("{list}for a in l {{ for b in l {{ x[a] = app }} }}")));
    let many = format!("let l = [{}]\n", (0..300).map(|i| i.to_string()).collect::<Vec<_>>().join(", "));
    assert!(quick("connections", &format!("{many}for a in l {{ for b in l {{ x[a] -> y[b] }} }}")));
    assert!(quick("too many elements", &format!("{many}for a in l {{ for b in l {{ x[a, b] = app }} }}")));
    assert!(quick("new names", &format!("{many}for a in l {{ for b in l {{ \"x{{a}} {{b}}\" -> z }} }}")));
    assert!(quick("styles", &format!("{many}a = app\nfor a in l {{ for b in l {{ style all {{ look bar }} }} }}")));
    // Text that doubles on every line.
    let mut laughs = String::from("let a0 = \"ha ha ha ha\"\n");
    (1..60).for_each(|i| laughs += &format!("let a{i} = \"{0}{0}{0}{0}\"\n", format_args!("{{a{}}}", i - 1)));
    assert!(quick("laughs", &laughs));
    assert!(quick("long labels", &format!("{many}let t = \"{}\"\nfor a in l {{ for b in l {{ x[a, b] = app \"{{t}}\" }} }}", "**x** ".repeat(15_000))));
}

#[test]
fn wide_files() {
    let list = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    quick("undeclared names", &list(15_000, &|i| format!("item{i} -> thing{}\n", i * 7 % 3000)));
    quick("siblings in rows", &(list(18_000, &|i| format!("n{i} = app\n")) + &list(9000, &|i| format!("row n{i}, n{}\n", 17_999 - i))));
    quick("columns", &format!("a = dataset {{\n{}}}", list(30_000, &|i| format!("c{i}: int {{ means t{i} }}\n"))));
    quick("tags", &format!("a = app {{ tag {} }}", list(50_000, &|i| format!("t{i}, "))));
    quick("references", &list(20_000, &|i| format!("ref r{i} \"R\"\na{} = app \"[^r{i}] [^x{i}]\"\n", i % 9000)));
    quick("bands", &format!("columns {}\nbands \"a\", \"b\"\n{}", list(20_000, &|i| format!("c{i}, ")), list(5000, &|i| format!("n{i} = app {{ at c{}, d{i} }}\n", i * 3))));
    let mut groups = list(2, &|g| format!("g{g} = group {{\n{}}}\n", list(5000, &|i| format!("m{i} = metric {{ formula \"m{i} + m{} + z\"; x: int }}\n", i + 1))));
    groups += &"g0 -> g1\ng1 -> g0\n".repeat(200);
    quick("groups of metrics", &groups);
    quick("a long formula", &format!("a = metric {{ formula \"{}\"; x: int }}\nb = metric {{ formula \"1\"; y: int }}\nb -> a", "sum(xy) + ".repeat(9000)));
    quick("one long name", &format!("{0} -> {0}x", "a".repeat(1_000_000)));
    quick("stars", &format!("a = app \"{}\"", "*a **b `c [^d $e ".repeat(5000)));
    quick("holes", &format!("a = app \"{}\"", "{a".repeat(40_000)));
    quick("noise", &"\u{1}\n".repeat(50_000));
    quick("semicolons", &";".repeat(300_000));
}

#[test]
fn a_thousand_elements_take_milliseconds() {
    let mut src = String::new();
    for g in 0..50 {
        src += &format!("g{g} = group \"Group {g}\" {{\n");
        (0..20).for_each(|i| src += &format!(" n{i} = app \"Item {i}\" \"Some detail\" {{ tag \"t{}\" }}\n", i % 5));
        src += "}\n";
    }
    (0..1500).for_each(|i| src += &format!("g{}.n{} -> g{}.n{}\n", i % 50, i % 20, (i * 7 + 1) % 50, i * 3 % 20));
    src += "style tag \"t1\" { look bar }\nstyle all { shape round }\n";
    let time = |what: &str, f: &mut dyn FnMut()| {
        let best = (0..5)
            .map(|_| {
                let s = Instant::now();
                f();
                s.elapsed().as_secs_f64() * 1000.0
            })
            .fold(f64::MAX, f64::min);
        println!("{what}: {best:.1} ms");
        assert!(best < 100.0, "{what} took {best:.0} ms");
    };
    let m = compile("t", &src, &example).model;
    let t = theme::choose(&m, None, None, &example).unwrap();
    time("compile", &mut || drop(compile("t", &src, &example)));
    time("view", &mut || drop(view::view(&m, 1)));
    time("dress", &mut || drop(theme::dress(&mut m.clone(), &t)));
    time("focus", &mut || drop(focus::focus(&m, m.find("g3.n3").unwrap(), 3)));
    time("review", &mut || drop(meaning::review(&m)));
}

/// Rules, waivers, patterns and roles together, at the size of a big company.
#[test]
fn governing_a_thousand_elements_takes_milliseconds() {
    let mut src = String::from("ops = role\nadr = decision { addresses goal; choose p }\ngoal = requirement \"Up\" { rpo 1h }\n");
    for g in 0..50 {
        src += &format!("g{g} = group \"Group {g}\" {{\n");
        (0..20).for_each(|i| src += &format!(" n{i} = dataset \"Item {i}\" {{ tone {}; x: int; y: string {{ class pii }} }}\n", if i % 2 == 0 { "gold" } else { "silver" }));
        src += &format!("}}\nops -[grants]-> g{g}\nwaive r0 on g{g}.n0 {{ because \"x\"; by y; until \"2030-01-01\" }}\n");
    }
    (0..20).for_each(|i| src += &format!("rule r{i} {{ for d in every dataset where d.tone == gold; needs d.owner; says \"{{d.label}} has no owner\" }}\n"));
    src += "class pii \"P\" { }\npattern p { for r in every requirement where r.rpo <= 1h; for d in every dataset where d.tone == gold; make { copy[d] = dataset } }\n";
    let options = CompileOptions { today: Date::read("2026-12-25"), ..Default::default() };
    let mut best = f64::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        let c = mermarch_core::compile_with("t", &src, &example, &options);
        best = best.min(start.elapsed().as_secs_f64() * 1000.0);
        assert_eq!((c.model.findings.len(), c.model.elements.len()), (20 * 500, 1000 + 500 + 50 + 4));
    }
    println!("20 rules over 1,500 elements: {best:.1} ms");
    assert!(best < 1000.0, "took {best:.0} ms");
}

#[test]
fn odd_unicode() {
    for s in ["\u{202E}abc", "e\u{301}", "👩‍👩‍👧‍👦", "İ", "ß", "\u{FDD0}x\u{FDD3}", "\u{85}", "\u{A0}", "\u{2028}", "ﷺ", "\u{10FFFF}", "\u{200B}", "x\u{1F1E6}", "ı̇"]
    {
        for src in [
            format!("a = app \"{s}\" \"**{s}** ${s}$ `{s}` [^{s}]\""),
            format!("\"{s}\" = app\n\"{s}\" -> \"{s}x\"\nstyle {s} {{ look bar }}"),
            format!("{s} = app\n{s}{s} -> {s}"),
        ] {
            all(&src);
        }
    }
    // Kelvin and dotted capital I change length in lower case.
    all("a = dataset { \"K\": int; \"İx\": int }\nm = metric { formula \"sum(K) + İx + ß\" }\na -> m\nterm İİİ \"x\" {}\nn = app { means iii }");
}

#[test]
fn themes_from_hostile_files() {
    let ring: Vec<(String, String)> = (0..12).map(|i| (format!("t{i}.mermarch"), format!("extends \"t{}.mermarch\"", (i + 1) % 12))).collect();
    let ring: Vec<(&str, &str)> = ring.iter().map(|r| (r.0.as_str(), r.1.as_str())).collect();
    expect(&say(&theme::load("t0.mermarch", "", &Files::new(&ring)).unwrap_err()), "extends itself", "");
    let loops = format!("let l = [{}]\nfor a in l {{ for b in l {{ for c in l {{ radius 2 }} }} }}", (0..500).map(|i| format!("{i}, ")).collect::<String>());
    let rules = format!("for a in [{}] {{ style all {{ look bar }} }}", (0..5000).map(|i| format!("{i}, ")).collect::<String>());
    let files = Files::new(&[
        ("loops.mermarch", &loops),
        ("rules.mermarch", &rules),
        ("deep.json", &"{\"ink\": [".repeat(9000)),
        ("nul.mermarch", "ink \"#\u{0}\""),
        ("wide.mermarch", "ink \"#ééé\""),
    ]);
    for (f, want) in [
        ("loops.mermarch", "too many steps"),
        ("rules.mermarch", "more than 1000 style rules"),
        ("deep.json", "deep"),
        ("nul.mermarch", "control character"),
        ("wide.mermarch", "isn't a colour"),
    ] {
        expect(&say(&theme::load(f, "", &files).unwrap_err()), want, f);
    }
}

#[test]
fn focus_and_paths_survive_bad_ids() {
    let m = model("a -> b");
    assert_eq!(focus::focus(&m, mermarch_core::Id(99), 1).elements.len(), 3);
    assert_eq!(focus::focus(&m, ROOT, 1).edges.len(), 1);
    assert_eq!(focus::focus(&m, m.find("a").unwrap(), usize::MAX).edges.len(), 1);
}
