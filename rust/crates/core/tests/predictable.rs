//! A reasonable guess works, or an error says what to write. Nothing is
//! ignored or wrong without a word.

/// Every line a file reports.
fn said(src: &str) -> String {
    mermarch_core::compile("test", src, &NoFiles).problems.iter().map(|p| format!("{p}\n")).collect()
}

struct NoFiles;
impl mermarch_core::Loader for NoFiles {
    fn load(&self, _: &str) -> Option<String> {
        None
    }
}

const SHOP: &str = "class pii \"Personal\"\nweb = app \"Web\" { owner \"Shop\" }\napi = service \"Api\" { owner \"Shop\" }\ng = group \"G\" { db = database \"Db\"; log = database \"Log\" }\npol = policy \"Pol\"\n\
    g.db -[governed_by]-> pol\na = dataset \"A\" { tone gold; email: string { class pii }; id: string }\n";

/// What rules read, and how many times each one is broken.
#[test]
fn names_in_rules_mean_elements() {
    for (rule, times) in [
        ("for w in [web, api]; needs w.owner == \"Other\"", 2),
        ("for w in [g.db]; needs w.owner", 1),
        ("for w in [\"web\"]; needs w == \"other\"", 1),
        ("for t in [gold, silver]; needs t == gold", 1),
        ("for d in every database where d != g.db; needs no", 1),
        ("for d in every database where d == g.db; needs no", 1),
        ("for w in every app; needs w.owner == api.owner", 0),
        ("for w in g.inside; needs no", 2),
        ("for w in every app where count(g.inside) == 2; needs no", 1),
        ("for d in every database; needs d governed_by pol", 1),
        ("for d in every database where d.governed_by has pol; needs no", 1),
        ("for w in every app where w.meta == \"\"; needs no", 1),
        ("for w in every app; needs w.owner != \"\"", 0),
        ("for p in every policy; needs p.owner != \"\"", 1),
        ("for c in every column where c has pii; needs no", 1),
        ("for c in every column where c.type == varchar; needs no", 2),
        ("for d in every database where d has governed_by; needs no", 1),
    ] {
        let src = format!("{SHOP}rule r \"R\" {{ {rule} }}\n");
        let got = said(&src);
        assert_eq!(got.matches("E810").count(), times, "{rule}\n{got}");
        assert!(times > 0 || got.is_empty(), "{rule}\n{got}");
    }
    // A list in a `let` works as the list does.
    let got = said(&format!("let main = [web, api]\n{SHOP}rule r \"R\" {{ for w in main where w.owner == \"Shop\"; needs no }}\n"));
    assert_eq!(got.matches("E810").count(), 2, "{got}");
}

/// A rule that can't mean what it says is an error, even if nothing reaches it.
#[test]
fn rules_are_read_before_they_run() {
    for (rule, want) in [
        (
            "for d in every dataset where tone == gold; needs no",
            "`tone` isn't a variable here, so this test is about two words. To read a setting, start with the variable, as in `d.tone`",
        ),
        ("for d in every dataset where d.tone == silver and tone == gold; needs no", "`tone` isn't a variable here"),
        ("for d in every database where d != gg.db; needs no", "nothing here is called `gg`"),
        ("for d in every database where d != db; needs no", "nothing here is called `db`, did you mean `g.db`?"),
        ("for d in every database; needs d governed_by poll", "there's no kind or element called `poll`, did you mean `pol`?"),
        ("for c in every column where c has pi; needs no", "no class, tag or setting here is called `pi`, so nothing can have it, did you mean `pii`?"),
        ("for d in every topic; needs d.ownr", "`topic` has no setting called `ownr`, did you mean `owner`?"),
        ("for c in every column; needs c.typ == string", "a column has no setting called `typ`, did you mean `type`?"),
        ("for d in every topic; needs d.owner; says \"{t} has none\"", "`t` isn't defined here"),
        ("for w in every app; needs w.owner; needs w.tone; says \"a\"; says \"b\"", "`says` is already set at"),
    ] {
        let got = said(&format!("{SHOP}rule r \"R\" {{ {rule} }}\n"));
        assert!(got.contains(want), "{rule}\nwant {want}\ngot {got}");
        assert!(!got.contains("E810"), "{rule}\n{got}");
        assert_eq!(got.matches(want).count(), 1, "{rule}\n{got}");
    }
}

/// A variable with an element's name in it works as that name would.
#[test]
fn a_variable_can_name_an_element() {
    let base = "web = app\napi = app\ndb = database\nsite[north] = app\n";
    for line in [
        "for x in [web, api] { x -> db }",
        "for x in [\"web\", \"api\"] { x -> db }",
        "let all = [web, api]\nfor x in all { x -> db }",
        "for s in [{ id: web }, { id: api }] { s.id -> db }",
        "module m { given ts: elements; for t in ts { t -> hub }; hub = queue }\nlet all = [web, api]\nq = m { ts all }",
    ] {
        let src = format!("{base}{line}\n");
        let c = mermarch_core::compile("test", &src, &NoFiles);
        assert!(c.problems.is_empty(), "{line}\n{}", said(&src));
        let ends: Vec<&str> = c.model.edges.iter().map(|e| c.model[e.from].path.as_str()).collect();
        assert_eq!(ends, ["web", "api"], "{line}");
        assert!(!c.model.elements.iter().any(|e| ["x", "t", "s"].contains(&e.name.as_str())), "{line}");
    }
    for (line, want) in [
        ("let all = [web, api]\nall -> db", "`all` is a list, and this needs the name of an element"),
        ("site -> db", "`site` was made by a loop, so say which one, such as `site[north]`"),
        ("module m { given ts: elements; for t in ts { t -> h } }\nq = m { ts [wbe] }", "nothing here is called `wbe`"),
        ("module m { x = app; x -> database1 }\nq = m\ndatabase1 = app", "so add `given database1: element` and pass it in"),
        ("module m { given hub: element; hub = app }\nq = m { hub web }", "`hub` already stands for `web` here"),
        ("for x in [1, 2] { s = app }", "give it a key for each turn of the loop, such as `s[x]`"),
        ("web -> zed\nextend zed { owner \"X\" }", "so declare it first, as in `zed = app`"),
        ("Web -> db", "`Web` is new here, did you mean `web`?"),
        ("g = group { dbb = app }\ndbb -> web", "`dbb` is new here, did you mean `g.dbb`?"),
    ] {
        let got = said(&format!("{base}{line}\n"));
        assert!(got.contains(want), "{line}\nwant {want}\ngot {got}");
    }
}

/// Words that would have been kept as text, and weren't meant to be.
#[test]
fn values_say_when_they_only_look_right() {
    for (src, want) in [
        ("web = app { owner \"A\" }\napi = app { owner web.owner }", "`web.owner` can be read only in patterns and rules"),
        ("api = app { owner web.owner }\nweb = app { owner \"A\" }", "`web.owner` can be read only in patterns and rules"),
        ("web = app\nif web.status == planned { b = app }", "`web.status` can be read only"),
        ("let kiosks = yes\nif kioks == yes { b = app }\na = app", "`kioks` isn't a variable here"),
        ("let n = 3\nlet m = n-1\na = app \"{m}\"", "`n-1` is one word, and there's no arithmetic here"),
        ("let y = x\nlet x = 2\na = app \"{y}\"", "`x` gets its value further down, so move this line below it"),
        ("let l = [\"a\"]\nlet x = l[0]\na = app \"{x}\"", "`l` is a list, and one item can't be picked out by its place"),
        ("let r = { a: 1 }\nlet x = r[\"b\"]\na = app \"{x}\"", "`r` has no field `b`"),
        ("module m { given n: number { default 1 }; if yes { given k: text }; a = app }\nx = m", "outside loops and tests"),
    ] {
        let got = said(src);
        assert!(got.contains(want), "{src}\nwant {want}\ngot {got}");
    }
    // Plain text with a dot in it is still text.
    for src in [
        "a = app { owner finance.team }",
        "let r = { a: One }\nlet x = r[\"a\"]\na = app \"{x}\"",
        "web = group { a = app }\nb = app { icon azure.web }",
        "if No == no { a = app }\nb = app",
    ] {
        assert!(!said(src).contains("E228"), "{src}\n{}", said(src));
    }
    // A fixed word means itself, whatever a variable is called.
    let c = mermarch_core::compile("test", "let right = down\nlet dark = 1\nlet planned = 2\ndirection right\na = app { status planned }", &NoFiles);
    assert!(c.problems.is_empty() && c.model.ask.direction == Some(mermarch_core::kinds::Direction::Right));
}

#[test]
fn each_setting_is_given_once() {
    for (src, want) in [
        ("title \"A\"\ntitle \"B\"\na = app", "test:2: `title` is already set at test:1"),
        ("direction right\na = app\ndirection down", "`direction` is already set at test:1"),
        ("a -> b { weight 2; weight 5 }", "`weight` is already set"),
        ("a = app\nview v \"V\" { depth 1; depth 2 }", "`depth` is already set"),
        ("a = app\nrule r \"R\" { for x in every app; needs x.owner; severity warning; severity error }", "`severity` is already set"),
    ] {
        let got = said(src);
        assert!(got.contains(want), "{src}\nwant {want}\ngot {got}");
    }
    assert_eq!(said("a = app { tag x; tag y }\ntheme dark\ntheme { paper \"#FFFFFF\" }"), "");
}

#[test]
fn a_file_is_read_into_one_place() {
    struct Files;
    impl mermarch_core::Loader for Files {
        fn load(&self, p: &str) -> Option<String> {
            match p {
                "part.mermarch" => Some("title \"Part\"\nx = app".into()),
                _ => None,
            }
        }
    }
    let run = |src: &str| {
        let c = mermarch_core::compile("test", src, &Files);
        (c.model.ask.title.clone(), c.problems.iter().map(|p| format!("{p}\n")).collect::<String>())
    };
    let twice = run("a = group { include \"part.mermarch\" }\nb = group { include \"part.mermarch\" }").1;
    assert!(twice.contains("`part.mermarch` is already read into `a`") && twice.contains("make them a `module`"), "{twice}");
    assert_eq!(run("include \"part.mermarch\"\ninclude \"part.mermarch\"").1, "");
    // The file you draw has the last word, before or after the include.
    for src in ["title \"Main\"\ninclude \"part.mermarch\"", "include \"part.mermarch\"\ntitle \"Main\""] {
        assert_eq!(run(src), ("Main".into(), String::new()), "{src}");
    }
}

/// One mistake is reported once, and what's around it is still read.
#[test]
fn one_mistake_is_one_message() {
    let rule = "rule r \"R\" { for a in every app; needs a.owner }\n";
    for (src, want, not) in [
        ("a = app \"{no}\" { x = databse }".into(), "there's no kind called `databse`", "zzz"),
        ("a = app\nrule r \"R\" { for d in every app; needs d.owner ==; severity warning }".into(), "expected a value", "breaks the rule"),
        ("kind column : app { }\na = app".into(), "so a kind needs another name", "zzz"),
        (format!("{rule}a = app {{ owner \"x\" }}\nwaive r on bbbb {{ because \"x\"; by \"y\"; until \"2027-12-01\" }}"), "nothing here is called `bbbb`", "take this waiver out"),
    ] {
        let got = said(&src);
        assert!(got.contains(want) && !got.contains(not), "{src}\n{got}");
    }
    let other = format!("{rule}a = app {{ owner \"x\" }}\nwaive r on b {{ because \"x\"; by \"y\"; until \"2027-12-01\" }}\nenvironment dev {{ b = app }}");
    assert_eq!(said(&other), "");
    assert_eq!(said("r1 = requirement \"R\"\nd = decision \"W\" { addresses r1; choose \"Snowflake\"; over \"Redshift\" }"), "");
}
