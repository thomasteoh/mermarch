//! What the language says about text that isn't quite right, and what it
//! leaves alone.

mod common;
use common::*;
use mermarch_core::kinds::closest;
use mermarch_core::{compile, diff, explain};

/// Each source gives exactly these problems.
fn told(list: &[(&str, &str)]) {
    for (src, want) in list {
        assert_eq!(say(&read(src).problems), *want, "{src:?}");
    }
}

#[test]
fn a_comma_does_not_swallow_the_next_setting() {
    told(&[
        ("a = app { tag one, two, owner \"Data\" }", "test:1: a comma doesn't end `tag`. Put `;` or a new line before `owner`, because it starts another setting [E214]"),
        ("a = app { meta \"x\", tag critical }", "test:1: a comma doesn't end `meta`. Put `;` or a new line before `tag`, because it starts another setting [E214]"),
        ("a = app { owner \"Data\", status planned }", "test:1: a comma doesn't end `owner`. Put `;` or a new line before `status`, because it starts another setting [E214]"),
        ("a = app { tag one, two three }", "test:1: put a comma between `two` and `three`, or `;` if a new setting starts there [E214]"),
    ]);
}

#[test]
fn braces_hold_a_name_or_say_why_not() {
    told(&[
        ("let order-id = 4\na = app \"No {order-id}\"", ""),
        ("let n = 4\na = app \"No { n }\"", ""),
        ("let n = 4\na = app \"No {n + 1}\"", "test:2: warning: `{n + 1}` is shown as it's written. Only the name of a value goes in braces. For real braces, write `\\{` [W101]"),
        (
            "let n = [\"x\"]\na = app \"No {count(n)}\"",
            "test:2: warning: `{count(n)}` is shown as it's written. Give it a name first, as in `let total = count(n)`, and write `{total}`. For real braces, write `\\{` [W101]",
        ),
        ("let n = 4\na = app \"No {n-1}\"", "test:2: `n-1` isn't defined here. There's no arithmetic, so work the number out and write that [E202]"),
        ("a = app \"No {café}\"", "test:1: `café` isn't defined here. Write `\\{` for a brace that isn't a variable [E202]"),
    ]);
}

#[test]
fn a_value_needs_a_name_that_can_be_read_back() {
    told(&[
        ("let yes = 4\na = app", "test:1: `yes` already has a meaning of its own, so this needs another name [E107]"),
        ("for true in [1] { a = app }", "test:1: `true` already has a meaning of its own, so this needs another name [E107]"),
        ("module m { given and: text; a = app }\nb = m", "test:1: `and` already has a meaning of its own, so this needs another name [E107]"),
        ("let 2x = 4\na = app", "test:1: `2x` starts with a number, so this needs another name [E107]"),
        ("let not = 4\na = app", "test:1: `not` already has a meaning of its own, so this needs another name [E107]"),
    ]);
}

#[test]
fn characters_that_look_like_others() {
    told(&[
        ("a = app\r# note\rb = databse", "test:3: there's no kind called `databse`, did you mean `database`? [E209]"),
        ("a = app\u{200b}", "test:1: there's a character here that nobody can see, U+200B. Take it out [E111]"),
        ("a = app 'Web'", "test:1: text goes in double quotes, not single ones [E102]"),
        ("a = app “Web”", "test:1: text goes in double quotes, not curly ones [E102]"),
    ]);
}

#[test]
fn arrows_from_other_tools() {
    told(&[
        ("a --> b", "test:1: write `->`, not `-->`. A label goes after the target, as in `a -> b \"Nightly\"` [E102]"),
        ("a ==> b", "test:1: write `->`, not `==>`. A label goes after the target, as in `a -> b \"Nightly\"` [E102]"),
        ("a -.-> b", "test:1: write `->`, not `-.->`. A label goes after the target, as in `a -> b \"Nightly\"` [E102]"),
        ("a --- b", "test:1: write `--` for a line with no arrowhead, not `---` [E102]"),
        ("a => b", "test:1: write `->`, not `=>`. A label goes after the target, as in `a -> b \"Nightly\"` [E102]"),
        ("a → b", "test:1: write `->`, not `→`. A label goes after the target, as in `a -> b \"Nightly\"` [E102]"),
        ("a <-> b", ""),
        ("a -[writes]- b", "test:1: an arrow with a relation in it ends with `]->`, as in `a -[writes]-> b` [E102]"),
        ("a ->", "test:1: expected a name, found end of file [E103]"),
        ("a, b -> c", "test:1: an arrow joins one name to the next. Write a line for each, such as `a -> b; a -> c` [E103]"),
        ("a & b -> c", "test:1: `&` doesn't join names. Write a line for each arrow, such as `a -> c; b -> c` [E102]"),
        ("a -> b, \"x\"", "test:1: an arrow joins one name to the next. Write a line for each, such as `a -> b; a -> c` [E103]"),
        ("a -> b : writes", "test:1: a label goes in double quotes straight after the target, as in `a -> b \"writes\"` [E103]"),
    ]);
}

#[test]
fn habits_from_other_tools() {
    told(&[
        ("flowchart LR\na -> b", "test:1: a file needs no line to say what it is. Take this out, and write `direction right` or `direction down` for the way it goes [E108]"),
        ("graph TD\na -> b", "test:1: a file needs no line to say what it is. Take this out, and write `direction right` or `direction down` for the way it goes [E108]"),
        ("subgraph one\na -> b\nend", "test:1: a container is written `core = group \"Core\" { ... }` [E108]\ntest:3: a block ends with `}` [E108]"),
        ("%% words\na -> b", "test:1: a comment starts with `#`, not `%%` [E102]"),
        ("/* words */\na -> b", "test:1: `/*` doesn't start a comment here. Begin each line of the comment with `#` [E102]"),
        ("<!-- words -->\na -> b", "test:1: `<!--` doesn't start a comment here. Begin each line of the comment with `#` [E102]"),
        ("```\na -> b", "test:1: leave the Markdown fence out of a .mermarch file [E102]"),
        ("app web \"Web shop\"", "test:1: an element's name comes first, as in `web = app \"Web shop\"` [E108]"),
        ("web app \"Web shop\"", "test:1: an element is declared with `=`, as in `web = app \"Web shop\"` [E108]"),
        ("web = \"Web shop\"", "test:1: say what kind of thing it is first, as in `web = app \"Web shop\"` [E103]"),
        ("app \"Web shop\" as web", "test:1: an element's name comes first, as in `web = app \"Web shop\"` [E214]"),
        ("workspace { a -> b }", "test:1: nothing goes around the whole file. Start with what's in it, such as `web = app \"Web shop\"` [E108]"),
        (
            "a[Web shop] -> b",
            "test:1: a loop key of more than one word goes in double quotes, as in `[\"Web shop\"]`. A label goes where the name is declared, as in `web = app \"Web shop\"` [E103]",
        ),
        ("actor sam", "test:1: a person is written `sam = person \"Sam\"`, and a system `web = app \"Web shop\"` [E108]"),
        ("web = app { description \"x\" }", "test:1: the words under a name are its detail, as in `detail \"Linux, 2 instances\"` [E108]"),
        ("web = app { url \"x\" }", "test:1: an address goes in a source. Write `ref runbook \"Runbook\" \"https://...\"` at the top level, and `ref runbook` here [E108]"),
    ]);
}

#[test]
fn a_setting_has_no_equals_sign() {
    told(&[
        ("w = app { owner = \"Data\" }", "test:1: a setting has no `=`, so write `owner \"Data\"` [E103]"),
        ("w = app { owner = finance }", "test:1: there's no kind called `finance`. A setting has no `=`, so write `owner finance` [E209]"),
        ("title = \"Orders\"\na = app", "test:1: a setting has no `=`, so write `title \"Orders\"` [E103]"),
        ("w = app\nw.owner = \"x\"", "test:2: a setting goes inside the braces of `w`, or is added later, as in `extend w { owner \"Data team\" }` [E107]"),
        ("g = group\ng.b = app", "test:2: declare `b` inside the braces of `g`, or add it later with `extend g { b = ... }` [E107]"),
    ]);
}

#[test]
fn a_setting_has_no_colon() {
    told(&[
        ("d = dataset { owner: finance }", "test:1: a setting has no colon, so write `owner finance`. For a column, put its name in quotes, as in `\"owner\": finance` [E214]"),
        ("d = dataset { owner: \"Data\" }", "test:1: a setting has no colon, so write `owner \"Data\"`. A column is `owner: string` [E103]"),
        ("d = dataset { status: planned }", "test:1: a setting has no colon, so write `status planned`. For a column, put its name in quotes, as in `\"status\": planned` [E214]"),
        ("d = dataset { engine: postgres }", ""),
        ("g = group { api: service }", "test:1: a colon makes a column. To declare an element, write `api = service` [E108]"),
        ("title: \"x\"\na = app", "test:1: a setting has no colon, so write `title \"x\"`. A column is `title: string` [E103]"),
        ("direction: right\na = app", "test:1: a setting has no colon, so write `direction right` [E214]"),
    ]);
}

#[test]
fn a_setting_with_no_value_shows_one() {
    told(&[
        ("w = app { owner }", "test:1: `owner` needs a value, such as `owner \"Data team\"` [E109]"),
        ("w = app { status }", "test:1: `status` needs a value, such as `status planned` [E109]"),
        ("style app { fill #FF0000 }\n}", "test:1: `fill` needs a value. Put the colour in quotes, as in `fill \"#FF0000\"`, because `#` starts a comment [E109]"),
        ("view v { columns }\na = app", "test:1: `columns` needs a value, such as `columns \"...\"` [E109]"),
    ]);
}

#[test]
fn a_quoted_name_is_told_apart_from_a_label() {
    told(&[
        ("view \"My view\" { only a }\na = app", "test:1: the name of a view is one word without quotes, as in `view my_view \"My view\" { ... }` [E107]"),
        ("module \"m\" { a = app }", "test:1: the name of a module is one word without quotes, as in `module m \"m\" { ... }` [E107]"),
        (
            "rule \"Has an owner\" { for x in every app; needs x.owner }",
            "test:1: the name of a rule is one word without quotes, as in `rule has_an_owner \"Has an owner\" { ... }` [E107]",
        ),
        ("environment \"test\" { }\na = app", "test:1: the name of an environment is one word without quotes, as in `environment test \"test\" { ... }` [E107]"),
        ("kind k { \"cost centre\": text }\na = k", "test:1: `cost centre` has to be one word to be set, such as `cost_centre` [E107]"),
    ]);
}

#[test]
fn words_that_are_not_kinds() {
    told(&[
        ("live = view \"Live\"\na = app", "test:1: view isn't a kind of element. Write it without `=`, as in `view live \"Label\" { ... }` [E209]"),
        ("m = module { a = app }", "test:1: module isn't a kind of element. Write it without `=`, as in `module m \"Label\" { ... }` [E209]"),
        ("pii = class \"Personal\"\na = app", "test:1: class isn't a kind of element. Write it without `=`, as in `class pii \"Label\"` [E209]"),
        ("o = entity \"Order\"", "test:1: entity isn't a kind of element. Write it without `=`, as in `entity o \"Label\"` [E209]"),
    ]);
}

#[test]
fn text_goes_in_quotes() {
    told(&[
        ("title Order service\na = app", "test:1: `title` takes one value. Text goes in double quotes, as in `title \"Order service\"` [E214]"),
        ("a = app { owner Data team }", "test:1: `owner` takes one value. Text goes in double quotes, as in `owner \"Data team\"` [E214]"),
    ]);
}

#[test]
fn tests_from_other_languages() {
    told(&[
        ("let x = 4\nif x = 4 { a = app }", "test:2: write `==` to compare two values, not `=` [E103]"),
        ("let x = 4\nif x == 4 && x > 2 { a = app }", "test:2: write `and`, not `&&` [E102]"),
        ("let x = yes\nif !x { a = app }", "test:2: write `not`, not `!` [E102]"),
        ("let x = yes\nif x { a = app }\nelif x { b = app }", "test:3: `b` needs a value [E109]\ntest:3: write `else if` [E108]"),
    ]);
}

#[test]
fn nothing_is_set_twice() {
    told(&[
        ("let r = { id 1; id 2 }\na = app", "test:1: expected `:`, found `1` [E103]"),
        ("let r = [{ id: 1, id: 2 }]\na = app", "test:1: `id` is in this record twice [E206]"),
        ("let x = 1\nlet x = 2\na = app", "test:2: `x` already has a value, from test:1 [E206]"),
    ]);
}

#[test]
fn one_mistake_is_said_once() {
    told(&[
        ("let x = [\n\"a\"\n\"b\",\n\"c\"\n]\na = app", "test:3: expected `,` or `]` in this list, found `\"b\"` [E103]"),
        ("a = app {\n  owner \"x\"", "test:1: this `{` is never closed [E104]"),
        ("a = app \"Web\nb -> a.c", "test:1: this string is missing its closing quote [E101]\ntest:2: `a` has nothing inside it called `c` [E217]"),
        ("a = app }", "test:1: expected a new line or `;`, found `}` [E103]"),
        ("a = databse\n}", "test:1: there's no kind called `databse`, did you mean `database`? [E209]\ntest:2: this `}` closes nothing [E103]"),
    ]);
}

#[test]
fn short_words_get_no_silly_suggestions() {
    told(&[
        ("wieght 4\na = app", "test:1: `wieght` needs `= kind` to declare it, or an arrow to connect it [E108]"),
        ("a = app\ndb = svc \"x\"", "test:2: there's no kind called `svc` [E209]"),
        ("x int\na = app", "test:1: `x` needs `= kind` to declare it, or an arrow to connect it [E108]"),
        ("a = app\nq -> a", ""),
    ]);
}

/// Files that were always right, or are now.
#[test]
fn these_are_fine() {
    for src in [
        // A column can have the name of a setting.
        "d = dataset { owner: string; status: string; layer: int; tone: text; domain: varchar(20); style: my_type }",
        "d = dataset { owner: finance key; detail: words { null no }; \"tone\": gold }",
        "type grade: string\nd = dataset { status: grade }",
        "d = dataset { engine: postgres; geometry: polygon }",
        // Only definitions, for other files to include.
        "module m { a = app }",
        "kind till : app { rpo: duration }",
        "type money: decimal(18, 2)",
        "style tag \"critical\" { border \"#B3261E\" }\na = app { tag critical }",
        "a = app { tag one, two,\n three }",
        "a = app { tag one, two; owner \"Data\" }",
        "row = app",
        "a = app \"\\{count(x)} \\{n + 1}\"",
    ] {
        assert_eq!(say(&read(src).problems), "", "{src:?}");
    }
}

#[test]
fn an_arrow_can_start_or_end_a_line() {
    for src in ["a\n  -> b\n  -[writes]-> c", "a ->\n  b -[writes]->\n  c", "a # first\n  -> b\n\n  -[writes]-> c"] {
        assert_eq!(lines(&model(src)), ["a>b", "b>c"], "{src:?}");
    }
}

#[test]
fn braces_beside_dollars_are_filled_in() {
    for (src, want) in [
        ("let x = 5\na = app \"Costs ${x} to ${x}\"", "Costs $5 to $5"),
        ("let x = 5\na = app \"$20 for { x }\"", "$20 for 5"),
        ("let order-id = 5\na = app \"No {order-id}\"", "No 5"),
    ] {
        assert_eq!(at(&model(src), "a").label.to_string(), want, "{src:?}");
    }
}

#[test]
fn names_keep_the_marks_on_their_letters() {
    // The e and its accent are two characters, as some keyboards write them.
    let m = model("cafe\u{301} = app\nहिन्दी = app\ncafe\u{301} -> हिन्दी");
    assert_eq!(lines(&m), ["cafe\u{301}>हिन्दी"]);
}

#[test]
fn a_file_can_end_a_line_any_way() {
    for end in ["\n", "\r\n", "\r"] {
        let m = model(&["a = app", "# note", "b = app", "a -> b"].join(end));
        assert_eq!(lines(&m), ["a>b"], "{end:?}");
    }
}

#[test]
fn problems_come_in_the_order_theyre_read() {
    let files = Files::new(&[("a.mermarch", "x = databse\n"), ("main.mermarch", "")]);
    let c = compile("main.mermarch", "include \"a.mermarch\"\nb = servce\nrow b\nc = databse", &files);
    let at: Vec<String> = c.problems.iter().map(|p| format!("{}:{}", p.at.file, p.at.line)).collect();
    assert_eq!(at, ["main.mermarch:2", "main.mermarch:3", "main.mermarch:4", "a.mermarch:1"]);
}

#[test]
fn a_file_can_include_the_main_one() {
    let main = "include \"parts.mermarch\"\na = app\na -> b";
    let files = Files::new(&[("main.mermarch", main), ("parts.mermarch", "include \"main.mermarch\"\nb = app")]);
    let c = compile("main.mermarch", main, &files);
    assert_eq!(say(&c.problems), "");
    assert_eq!(lines(&c.model), ["a>b"]);
    // Other text under that name isn't the file.
    let c = compile("main.mermarch", "include \"main.mermarch\"\nview flow", &files);
    assert_eq!((say(&c.problems).as_str(), lines(&c.model)), ("", vec!["a>b".to_string()]));
}

#[test]
fn suggestions_are_near_enough_to_be_meant() {
    for (word, options, want) in [
        ("svc", ["kv", "app"], None),
        ("pack", ["pay", "price"], None),
        ("x", ["a", "b"], None),
        ("ap", ["app", "kv"], Some("app")),
        ("tiem", ["time", "tide"], Some("time")),
        ("databse", ["dataset", "database"], Some("database")),
    ] {
        assert_eq!(closest(word, options).as_deref(), want, "{word}");
    }
}

#[test]
fn an_email_address_in_a_source_keeps_its_at() {
    let m = model("ref a \"See [ann@example.com] and [@smith2020]\"\nx = app { ref a }");
    assert_eq!(m.refs[0].label.to_string(), "See [ann@example.com] and smith2020");
}

#[test]
fn an_arrow_is_shown_as_its_written() {
    let src = "a -- b { volume 40GB }\nc <-> d\ne -[writes]-> f\n";
    let m = model(src);
    let arrows: Vec<String> = ["a", "c", "e"].iter().flat_map(|n| explain::explain(&m, m.find(n).unwrap(), &|f| f.into()).connections.into_iter().map(|f| f.arrow)).collect();
    assert_eq!(arrows, ["--", "<->", "-[writes]->"]);
    let told = diff::diff(&m, &model(&src.replace("40GB", "2TB").replace("e -[writes]-> f", "f = app"))).to_string();
    expect(&told, "a -- b: volume from \"40 GB\" to \"2 TB\"", src);
}
