//! Kinds, modules, environments, expressions, relations and named views.

mod common;
use common::*;
use mermarch_core::kinds::*;
use mermarch_core::*;

fn with(src: &str, options: CompileOptions) -> Compiled {
    compile_with("test", src, &example, &options)
}
fn env(src: &str, name: &str) -> Model {
    let c = with(src, CompileOptions { env: Some(name.into()), ..Default::default() });
    assert!(!c.failed(), "{}\n{src}", say(&c.problems));
    c.model
}
fn prop(m: &Model, path: &str, name: &str) -> String {
    at(m, path).props.get(name).map_or("unset".into(), |p| serde_json::to_string(&p.value).unwrap())
}

#[test]
fn errors_say_what_to_do() {
    for (src, want) in [
        ("kind a : b\nb = a", "test:1: there's no kind called `b` to build on"),
        ("kind a : b\nkind b : a\nx = a", "the kind `a` is built on itself"),
        ("kind app { }\nx = app", "comes with the tool"),
        ("kind a { owner: text }", "already has a meaning on every element"),
        ("kind a { x: txt }", "did you mean `text`"),
        ("kind a { x: one_of }", "needs its choices"),
        ("kind a { x: number { default lots } }", "`x` needs a number, not `lots`"),
        ("kind a { x: text { matching \"(\" } }", "can't use this pattern, because a `(` is never closed"),
        ("kind a { x: number { matching \"a\" } }", "works on text only"),
        ("for i in [1] { kind a }\nx = app", "outside loops and tests"),
        ("a = app { kind b }", "belongs at the top level"),
        ("a = storage { replicaton GRS }", "`replicaton` isn't a property of `storage`, did you mean `replication`"),
        ("a = azure.storage_account { replication GSR }", "`replication` can be LRS, ZRS"),
        ("a = pipeline { takes long }", "a length of time"),
        ("a = pipeline { starts \"5am\" }", "a time of day such as \"05:00\""),
        ("kind k { x: text { needed yes } }\na = k", "test:2: `a` needs `x`"),
        ("kind k { x: text { matching \"^[a-z]+$\" } }\na = k { x \"A1\" }", "text that matches `^[a-z]+$`"),
        ("module m { x = m }\na = m", "the module `m` uses itself"),
        ("module a { x = b }\nmodule b { if 1 == 2 { x = a } }\nq = a", "the module `a` uses itself, through `b`"),
        ("module m { given n: number }\na = m", "test:2: `m` needs `n`"),
        ("module m { given n: number }\na = m { n many }", "`n` needs a number"),
        ("module m { given l: list }\na = m { l one }", "needs a list"),
        ("module m { given l: list }\na = m { k 1 }", "isn't given `k`"),
        ("module m { given l: thing }\na = m", "can be given list, element"),
        ("module m { given e: element }\na = m { e nope }", "nothing here is called `nope`"),
        ("module m { x = app; x -> hub.y }\nhub = group { y = app }\na = m", "A module sees only what it makes"),
        ("module m { title \"x\" }\na = m", "belongs at the top level"),
        ("module m { x = app }\na = m { y = app }", "takes settings here"),
        ("module app { x = box }", "`app` is a kind"),
        ("module m { x = app }\nmodule m { y = app }", "already defined at test:1"),
        ("module m { given e: element\n if e.owner == x { y = app } }\nmodule n { z = app }\nq = n\na = m { e q.z }", "was made by a module"),
        ("given x: list\na = app", "belongs at the top of a module"),
        ("for i in [1, 2, 1] { x[i] = app }", "`1` is in this loop twice"),
        ("for i in every app { x[i] = app }", "works only in patterns and rules"),
        ("if 4h < 3 { a = app }", "`4h` is a duration and `3` is a number"),
        ("if a < b { a = app }", "isn't a variable here"),
        ("if \"1 GB\" > \"1 GB/day\" { a = app }", "different lengths of time"),
        ("if [1] == 1 { a = app }", "a list can't be compared"),
        ("if maybe { a = app }", "`maybe` isn't yes or no"),
        ("let n = cuont([1])\na = app", "did you mean `count`"),
        ("let n = range(1, 99999999)\na = app", "a range can hold 10000"),
        ("let n = range(a)\na = app", "`range` needs whole numbers"),
        ("let n = replace(\"a\", \"\", \"b\")\na = app", "write `replace(text, from, to)`"),
        ("a = app { owner x }\nextend a { owner y }", "`owner` is already set on `a` at test:1"),
        ("a = app\nextend b { owner y }", "nothing here is called `b`"),
        ("a = app\nwithout a", "belongs in an environment"),
        ("a = app\nuse prod", "there's no environment called `prod`"),
        ("a = app\nenvironment prod { without b }\nuse prod", "nothing here is called `b`"),
        ("a = app\nmoved b to c", "nothing here is called `c`"),
        ("a = app\nb = app\nmoved b to a", "still here"),
        ("a -> b\ntrace t \"T\" { a <- b }", "plain `->` arrows"),
        ("a -> b\ntrace t { }", "needs a path"),
        ("a -> b\ntrace a sideways", "`up` or `down`"),
        ("a -> b\nfollow t", "there's no trace called `t`"),
        ("a -> b\nview v { as sideways }", "can be flow, layers"),
        ("a -> b\nview v { view layers }", "write `as layers`"),
        ("a -> b\nview v { columns \"x\" }", "shared by every view"),
        ("a -> b\nview v { c = app }", "a view holds settings"),
        ("a -> b\nview v { use prod }", "there's no environment called `prod`"),
        ("a -> b\nview v { }\nview v { }", "the view `v` is already defined"),
        ("a = dataset { x: int { from b.y } }\nb = dataset { z: int }", "`b` has no column called `y`"),
        ("a = dataset { x: int { class pii } }", "there's no class called `pii`"),
        ("a = dataset { x: int { watermark maybe } }", "`watermark` can be yes or no"),
        ("rule r { needs a == b }", "needs a `for` line"),
        ("rule r { for d in every dataset; make { } }", "a rule holds"),
        ("pattern p { for d in every dataset }", "needs a `make` block"),
        ("rule r { for d in every dataset; severity loud }", "can be error, warning"),
        ("a = app\nwaive r on a { }", "there's no rule called `r`"),
        ("rule r { for d in every dataset }\nwaive r on a { until soon }", "`until` needs a date"),
        ("control c { evidence nothing }\na = app", "nothing here is called `nothing`"),
        ("d = decision { addresses nfr }", "nothing here is called `nfr`"),
        ("needs a == b", "belongs in a rule"),
        ("a = app { make { } }", "belongs in a pattern"),
    ] {
        expect(&say(&read(src).problems), want, src);
    }
}

#[test]
fn kinds_inherit() {
    let m = model(
        "kind c : b { size: size; tier: one_of(\"Very big\", small) { default small } }\nkind b : storage { layer data; icon \"x\"; public: yes_no { default yes } }\n\
                   x = c { size \"40 GB\"; region aue; tier \"Very big\" }\ny = c { public no; icon \"own\" }\nstyle b { look bar }\n",
    );
    let (x, y) = (at(&m, "x"), at(&m, "y"));
    assert_eq!((x.layer.as_str(), x.icon.as_str(), y.icon.as_str(), x.glyph()), ("data", "x", "own", "storage"));
    assert_eq!([prop(&m, "x", "public"), prop(&m, "y", "public"), prop(&m, "x", "tier"), prop(&m, "y", "size")], ["true", "false", "\"Very big\"", "unset"]);
    assert_eq!(m.kinds.chain("c").map(|k| k.name.as_str()).collect::<Vec<_>>(), ["c", "b", "storage", "any"]);
    assert!(m.kinds.is("c", "storage") && !m.kinds.is("storage", "c"));
    // A style for a kind covers what's built on it.
    let (d, _) = dressed("kind lake : storage\nx = lake\ny = storage\nstyle lake { look bar }\nstyle storage { shape cut }", "");
    assert_eq!([at(&d, "x"), at(&d, "y")].map(|e| (e.paint.look, e.paint.shape)), [(Look::Bar, Shape::Cut), (Look::Card, Shape::Cut)]);
}

#[test]
fn a_box_takes_anything() {
    let m = model("a = box { colour blue; ports 80, 443; list [\"x\"] }\n").elements;
    assert_eq!(m[1].props.len(), 3);
    assert_eq!(serde_json::to_value(&m[1].props["ports"].value).unwrap(), serde_json::json!(["80", "443"]));
}

#[test]
fn expressions() {
    let yes = |test: &str| {
        let src = format!("let e = \"dev\"\nlet l = [\"a\", \"b\"]\nlet r = {{x: 4h}}\nif {test} {{ yes = app }} else {{ no = app }}\n");
        model(&src).find("yes").is_some()
    };
    for t in [
        "e == dev",
        "e != prod",
        "not e == prod",
        "1h == 60m",
        "r.x <= 240m",
        "9 < 10",
        "\"900 MB\" < \"1.1 GB\"",
        "2026-12-25 < 2027-01-01",
        "l has a",
        "not l has c",
        "r has x",
        "e == prod or e == dev",
        "e == prod and e == dev or 1 < 2",
        "e == dev and (e == prod or not 1 > 2)",
        "count(l) == 2",
        "upper(e) == DEV",
        "not not yes",
        "\"05:00\" < \"17:30\"",
        "lower(\"ABC\") == abc",
        "replace(\"a-b\", \"-\", \"_\") == \"a_b\"",
        "join(l, \", \") == \"a, b\"",
        "count(range(2, 4)) == 3",
        "count(range(4, 2)) == 0",
        "count([]) < 1",
        "e == dev and\n 1 < 2",
    ] {
        assert!(yes(t), "{t}");
    }
    for t in ["e == 1", "1h != 60m", "not yes", "l has \"A\"", "e == dev and 1 > 2", "007 == 7"] {
        assert!(!yes(t), "{t}");
    }
    let m = model("let big = count([1, 2]) > 1\nif no { a = app }\nelse if big { b = app }\nelse { c = app }\nfor i in range(3) where i != 2 { x[i] = app }\n");
    assert_eq!(m.elements[1..].iter().map(|e| e.path.as_str()).collect::<Vec<_>>(), ["b", "x[1]", "x[3]"]);
}

#[test]
fn new_words_are_still_names() {
    let m = model(
        "rule -> pattern\nmodule = app\nuse = app\nelse -> every\nwhere -> view\nd = dataset { kind: string; from: int; use: int key }\nis -- has\nmake[1] = app\nneeds -> given",
    );
    assert!(m.elements.len() > 12);
    assert_eq!(at(&m, "d").fields.len(), 3);
}

#[test]
fn modules() {
    let src = "module pair {\n given of: element\n given n: number { default 2 }\n given tags: list { default [\"x\"] }\n\
               for i in range(1, n) { copy[i] = app \"{of.label} {i}\" { tag tags_none }\n of -> copy[i] }\n row copy[1], copy[2]\n both = one { of of } }\n\
               module one { given of: element\n it = app { owner of.owner }\n it -> of }\n\
               g = group { owner \"Ann\"; p = pair \"Pair\" { of w; tone gold }\n w = app \"Web\" }\nq = pair { of g.w; n 3 }\nextend q.both.it { tip \"Hi\" }\nq.copy[3] -> g.p\n";
    let m = model(src);
    assert_eq!(at(&m, "g.p").children.len(), 3);
    assert_eq!((&*at(&m, "g.p").label, at(&m, "g.p").tone, at(&m, "g.p").kind.as_str()), ("Pair", Some(Tone::Gold), "group"));
    assert_eq!((&*at(&m, "g.p.copy[2]").label, at(&m, "g.p.both.it").owner.as_str(), &*at(&m, "q.both.it").tip), ("Web 2", "Ann", "Hi"));
    assert_eq!((m.rules.len(), m.edges.len()), (2, 8));
    let Origin::Generated { from, at: span, .. } = &at(&m, "q.both.it").origin else { panic!() };
    assert_eq!((from.as_str(), span.line), ("one", 8));
    assert!(m.edges.iter().filter(|e| e.origin.is_generated()).count() == 7);
    // Order never matters, and neither does the file a module is in.
    let files = Files::new(&[("lib.mermarch", "let who = \"Ops\"\nmodule m { given e: element; x = k { owner who }\n x -> e }\nkind k : app")]);
    let c = compile("t", "a = m { e z }\nz = app\ninclude \"lib.mermarch\"", &files);
    assert!(!c.failed(), "{}", say(&c.problems));
    assert_eq!((at(&c.model, "a.x").owner.as_str(), at(&c.model, "a.x").base), ("Ops", "app"));
}

#[test]
fn environments_change_the_design() {
    let src = "core = storage { replication LRS }\ndr = group { s = storage }\nweb = app\nweb -> core\nweb -> dr.s\ncore -> dr\nrow web, dr\nonly web, dr, core\n\
               trace t \"T\" { web -> core -> dr }\n\
               environment prod \"Production\" { extend core { replication GRS; owner Ops }\n extra = app\n extra -> web }\n\
               environment dev { without dr }\nview p \"P\" { use prod; as layers }\nview d { use dev }\n";
    let shared = model(src);
    assert_eq!((prop(&shared, "core", "replication"), shared.env.clone(), shared.elements.len()), ("\"LRS\"".into(), None, 5));
    let prod = env(src, "prod");
    assert_eq!((prop(&prod, "core", "replication"), at(&prod, "core").owner.as_str(), prod.find("extra").is_some()), ("\"GRS\"".into(), "Ops", true));
    let dev = env(src, "dev");
    assert_eq!((dev.find("dr"), dev.find("dr.s"), lines(&dev), dev.ask.only.len(), dev.traces[0].steps.len()), (None, None, vec!["web>core".to_string()], 2, 1));
    view::view(&dev, 0);
    assert!(with(&format!("{src}use dev\nfocus dr"), CompileOptions::default()).problems.iter().any(|p| p.message.contains("leaves out `dr`")));
    // A view brings its environment, and a flag wins over both.
    let c = with(&format!("{src}use dev"), CompileOptions { view: Some("p".into()), ..Default::default() });
    assert_eq!((c.model.env.as_deref(), c.model.ask.view, c.model.views[1].env.as_deref()), (Some("prod"), Some(View::Layers), Some("dev")));
    let c = with(src, CompileOptions { view: Some("p".into()), env: Some("dev".into()), strict: false, ..Default::default() });
    assert_eq!(c.model.env.as_deref(), Some("dev"));
    let c = with(src, CompileOptions { env: Some("pord".into()), ..Default::default() });
    expect(&say(&c.problems), "did you mean `prod`", "");
}

#[test]
fn moved_names_still_find_their_element() {
    let m = model(
        "lake = group { gold[a] = dataset { x: int } }\nlet a = \"a\"\nmoved bronze.old[a] to lake.gold[a]\nmoved \"first/name\" to lake\n\
                   rule r { for d in every dataset }\nwaive r on bronze.old[a].x { }\nwaive r on nowhere { }",
    );
    assert_eq!(m.find_moved("bronze.old[a]"), m.find("lake.gold[a]"));
    assert_eq!(m.find_moved("\"first/name\""), m.find("lake"));
    assert_eq!(m.waivers[0].on.as_ref().map(|t| t.path.as_str()), Some("lake.gold[a].x"));
    assert!(m.waivers[1].on.is_none());
}

#[test]
fn relations_know_their_direction_and_trace() {
    let m = model("r = report\nd = dataset\nr -[reads]-> d\nd -[serves]-> r\napp1 = app -- one\n".replace("app1 = app -- one\n", "").as_str());
    let (r, d) = (m.find("r").unwrap(), m.find("d").unwrap());
    assert_eq!([m.edges[0].flow(), m.edges[1].flow()], [(d, r), (d, r)]);
    assert_eq!((relation_named("runs_on").unwrap().follow, relation_named("grants").unwrap().follow), (Follow::Realisation, Follow::Access));
    // A report that reads a dataset is fed by it.
    let c = read("term t \"T\" { means x; owner y }\nm = metric { formula \"sum(nope)\"; means t }\nd = dataset { x: int }\nm -[reads]-> d");
    expect(&say(&meaning::review(&c.model)), "uses `nope`", "");
    expect(&say(&read("a = app\nb = app\na -[satisfies]-> b").problems), "`satisfies` should end at requirement or goal or constraint, and `b` is `app`", "");
}

#[test]
fn plain_arrows_pick_only_the_obvious() {
    let m = model(
        "a = app\nn = requirement\np = policy\nd = dataset\nann = person\nr = role\nfw = firewall\nnet = network\n\
                   a -> n\nn -> a\nd <- p\na -> p\na -> d\nann -> r\nann -> fw\nfw -> net\na -- n\nx -> n\n",
    );
    let got: Vec<_> = m.edges.iter().map(|e| e.relation.as_str()).collect();
    assert_eq!(got, ["satisfies", "applies_to", "", "governed_by", "", "member_of", "", "", "", ""]);
}

#[test]
fn strict_leaves_nothing_to_guess() {
    let strict = |src: &str| say(&with(src, CompileOptions { strict: true, ..Default::default() }).problems);
    expect(&strict("a = app\na -> b"), "`b` has no kind, so declare it, such as `b = app`", "");
    expect(&strict("a = app\nd = dataset\na -> d"), "could mean `-[data]->` or `-[reads]->` or", "");
    assert_eq!(strict("a = app\nb = app\nd = dataset\na -> b\na -[writes]-> d"), "");
    assert!(!read("a = app\nd = dataset\na -> d").failed());
    assert!(read("a = app\nd = dataset\na -> d").problems.is_empty());
}

#[test]
fn named_views() {
    let src = "title \"All\"\nview layers\ndepth 2\na = app { status unconfirmed }\ng = group { d = dataset { x: int } }\na -> g.d { status unconfirmed }\ntrace t \"T\" { a -> g.d }\nfocus a\n\
               view one \"One\" { as map; only g; follow t; show columns }\nview two { trace g.d.x up; title \"Two\" }\nview three { why g.d; focus g }\nview four { as focus; focus g.d; hops 1 }\n";
    let m = model(src);
    let v = |n: &str| m.named_view(n).unwrap().ask;
    let g = m.find("g").unwrap();
    assert_eq!((v("one").view, v("one").focus, v("one").only, v("one").follow.as_deref(), v("one").depth), (Some(View::Map), None, vec![g], Some("t"), 2));
    let two = v("two");
    assert_eq!((two.trace.as_ref().map(|t| (t.of.path.as_str(), t.up)), two.title.as_str(), two.view), (Some(("g.d.x", true)), "Two", Some(View::Layers)));
    assert_eq!((v("three").why.map(|t| t.path), v("three").focus, v("three").view), (Some("g.d".into()), Some(g), None));
    assert_eq!((v("four").view, v("four").hops, m.ask.title.as_str(), m.views[0].label.as_str()), (None, 1, "All", "One"));
    assert_eq!((at(&m, "a").status, m.edges[0].status), (Some(Status::Unconfirmed), Some(Status::Unconfirmed)));
    for w in ["entities", "matrix", "transit"] {
        assert_eq!(model(&format!("view {w}\na -> b")).ask.view.map(View::word), Some(w));
    }
    let c = with(src, CompileOptions { view: Some("ones".into()), ..Default::default() });
    expect(&say(&c.problems), "there's no view called `ones`, did you mean `one`", "");
}

#[test]
fn json_holds_the_definitions() {
    let v = serde_json::to_value(model(
        "class pii \"P\" { owner x }\nkind k : app { z: text { default q } }\na = k { class pii; picture \"./a.jpg\" }\nrule r \"R\" { for d in every dataset }\nwaive r on a { by me }\n\
         environment e { }\nuse e\nview v { }\ncontrol c { evidence r, a }\nlogo \"x.svg\"\nd = decision { because \"so\" }",
    ))
    .unwrap();
    for k in ["classes", "kinds", "rules", "waivers", "environments", "views", "controls", "decisions"] {
        assert_eq!(v[k].as_array().map(Vec::len), Some(1), "{k}");
    }
    let a = &v["elements"][0];
    assert_eq!((&a["classes"][0]["class"], &a["props"]["z"]["default"], &a["picture"], &v["environment"]), (&"pii".into(), &true.into(), &"./a.jpg".into(), &"e".into()));
    assert_eq!((&v["controls"][0]["evidence"][0]["rule"], &v["controls"][0]["evidence"][1]["on"], &v["waivers"][0]["on"]), (&"r".into(), &"a".into(), &"a".into()));
}

#[test]
fn stages_run_rules_and_patterns() {
    let src = "class pii \"P\" { }\nnfr = requirement { rpo 1h }\nnfr -[applies_to]-> db\nslow = requirement { rpo 2d }\nslow -[applies_to]-> db\nnone = requirement\ndb = azure.sql_database \"Orders\"\n\
               gold = group { t = dataset { tone gold; email: string { class pii }; id: int }\n ok = dataset { tone gold; mail: string { class pii } } }\npol = policy\ngold.ok -[governed_by]-> pol\n\
               module spare { given of: element; s = app \"Spare for {of.label}\"\n s -> of }\n\
               pattern geo \"Geo\" {\n for r in every requirement where r.rpo <= 1h\n for d in r.applies_to where d is database\n cost high\n downside \"Twice\"\n\
               make { failover[d] = azure.sql_database \"Failover for {d.label}\"\n d -[data]-> failover[d]\n failover[d] -[satisfies]-> r\n extra = spare { of d } } }\n\
               rule r \"R\" { for c in every column where c has pii and c.dataset.tone == gold\n needs c.dataset governed_by policy\n says \"{c} holds {c.class_none}\" }\n\
               rule q { for c in every column where c has pii\n needs c.dataset governed_by policy\n says \"{c} in {c.dataset.label} has no policy\"\n severity warning }\nonly failover[db]\n";
    let options = CompileOptions::default();
    let mut st = Stage::start("t", src, &example, &options);
    let p = st.model().patterns[0].clone();
    let found = st.matches(&p.each, &p.vars);
    assert_eq!(found.len(), 1);
    let (r, d) = (found[0].element("r").unwrap(), found[0].element("d").unwrap());
    assert_eq!((st.model()[r].path.as_str(), st.model()[d].path.as_str(), p.cost.as_str()), ("nfr", "db", "high"));
    for f in &found {
        st.run(&p.make, f, Origin::Generated { from: p.name.clone(), at: p.at.clone(), decision: None });
    }
    st.settle();
    st.resolve();
    let rule = st.model().checks[1].clone();
    let mut said = Vec::new();
    for f in st.matches(&rule.each, &rule.vars) {
        assert!(f.column("c").is_some());
        if !rule.needs.iter().all(|n| st.holds(n, &f) == Some(true)) {
            said.extend(st.text(rule.says.as_ref().unwrap(), &f));
        }
    }
    assert_eq!(said, ["gold.t.email in t has no policy"]);
    let bad = st.model().checks[0].clone();
    let f = st.matches(&bad.each, &bad.vars).remove(0);
    assert_eq!(st.text(bad.says.as_ref().unwrap(), &f), None);
    let c = st.finish();
    expect(&say(&c.problems), "a column has no setting called `class_none`", "");
    let m = &c.model;
    let made = at(m, "failover[db]");
    assert_eq!((&*made.label, made.layer.as_str(), made.origin.is_generated(), m.ask.only.len()), ("Failover for Orders", "platform", true, 1));
    assert_eq!(&*at(m, "extra.s").label, "Spare for Orders");
    assert!(lines(m).contains(&"failover[db]>nfr".to_string()) && lines(m).contains(&"extra.s>db".to_string()));
}

#[test]
fn relations_follow_from_either_end() {
    let src = "a = app\nq = requirement\nbox1 = group { b = app }\na -[satisfies]-> q\nbox1 -[satisfies]-> q\nrule r { for q in every requirement; for x in q.satisfied_by }\nrule s { for x in every app where x satisfies requirement }\n";
    let options = CompileOptions::default();
    let mut st = Stage::start("t", src, &example, &options);
    let mut paths = |i: usize| {
        let r = st.model().checks[i].clone();
        st.matches(&r.each, &r.vars).iter().map(|v| st.model()[v.element("x").unwrap()].path.clone()).collect::<Vec<_>>()
    };
    // A line from a container is about everything in it, from either end.
    assert_eq!(paths(0), ["a", "box1", "box1.b"]);
    assert_eq!(paths(1), ["a", "box1.b"]);
}

#[test]
fn a_product_comes_from_the_element_or_its_kind() {
    let src = "kind pg : database { icon relational; product \"PostgreSQL\" }\nkind pg.big : pg\na = pg \"A\" \"2 instances\"\nb = pg.big \"B\"\nc = pg \"C\" { product \"Aurora\" }\nd = database \"D\" \"Plain\"\nrule made \"Says what it runs\" {\n  for x in every database\n  needs x.product\n}\n";
    let m = with(src, CompileOptions::default());
    let says: Vec<String> = ["a", "b", "c", "d"].map(|n| at(&m.model, n).under().to_string()).to_vec();
    assert_eq!(says, ["PostgreSQL, 2 instances", "PostgreSQL", "Aurora", "Plain"]);
    let bad = say(&m.problems);
    assert!(bad.contains("`d`") || bad.contains(" d "), "{bad}");
    assert!(!bad.contains("`a`"), "{bad}");
}
