//! Data, classes and formulas do what a reasonable person would expect, or say
//! what to write instead.

mod common;
use common::*;
use mermarch_core::lineage::{Found, impact, trace};
use mermarch_core::{Model, Target, meaning, register};

/// Everything `check` would say about the source and its data.
fn told(src: &str) -> String {
    let c = read(src);
    let mut all = c.problems.clone();
    if !c.failed() {
        all.extend(meaning::review(&c.model));
    }
    say(&all)
}

/// Each source with what it should say. Nothing means it's fine.
fn all_say(list: &[(&str, &str)]) {
    for (src, want) in list {
        let got = told(src);
        assert!(want.is_empty() == got.is_empty() && got.contains(want), "{src}\nwant {want:?}\ngot  {got}");
    }
}

fn target(m: &Model, path: &str) -> Target {
    if let Some(element) = m.find(path) {
        return Target { element, column: None, path: path.into() };
    }
    let (e, c) = path.rsplit_once('.').unwrap();
    Target { element: m.find(e).unwrap(), column: Some(c.into()), path: path.into() }
}

/// The columns that have a class, written or worked out.
fn classed(src: &str) -> String {
    let m = model(src);
    let all = m.walk(mermarch_core::ROOT).into_iter().flat_map(|i| m[i].fields.iter().filter(|f| !f.classes.is_empty()).map(move |f| (i, f)));
    let one = |(i, f): (mermarch_core::Id, &mermarch_core::Field)| format!("{}.{} {}", m[i].path, f.name, f.classes.iter().map(|c| c.class.as_str()).collect::<Vec<_>>().join("+"));
    all.map(one).collect::<Vec<_>>().join(", ")
}

const TWO: &str = "class pii\nclass pay\n";

#[test]
fn a_class_on_an_element_stays_on_every_column() {
    for (src, want) in [
        // Marking one column says nothing about the rest.
        ("a = dataset { class pii; email: text { class pii }; phone: text }", "a.email pii, a.phone pii"),
        ("a = dataset { class pii; email: text { class pay }; phone: text }", "a.email pay+pii, a.phone pii"),
        ("a = dataset { class pii; email: text { masks pii }; phone: text }", "a.phone pii"),
        ("g = group { class pii; a = dataset { email: text { class pii }; phone: text } }", "g.a.email pii, g.a.phone pii"),
        ("a = dataset { class pii; x: int { class pii }; y: int }\nb = dataset { z: int { from a.y } }", "a.x pii, a.y pii, b.z pii"),
    ] {
        assert_eq!(classed(&format!("{TWO}{src}")), want, "{src}");
    }
}

#[test]
fn a_type_and_its_column_add_their_classes() {
    let types = "type mail: string { class pii; how \"as typed\" }\ntype work: mail { class pay }\n";
    for (column, want) in [
        ("x: mail", "a.x pii"),
        ("x: mail { class pay }", "a.x pay+pii"),
        ("x: mail { class pii }", "a.x pii"),
        ("x: mail { masks pii }", ""),
        ("x: work", "a.x pay+pii"),
        ("x: work { masks pii }", "a.x pay"),
    ] {
        assert_eq!(classed(&format!("{TWO}{types}a = dataset {{ {column} }}")), want, "{column}");
    }
    all_say(&[
        ("class pii\na = dataset { x: int { class pii; masks pii } }", "`x` has the class `pii` and masks it"),
        ("class pii\na = dataset { x: int { class pii, pii } }", "`pii` is listed twice in `class`"),
        ("class pii\na = dataset { class pii, pii }", "`pii` is listed twice in `class`"),
        // A type nobody uses is read all the same.
        ("a = app\ntype t: int { colour red }", "a column can set"),
        ("a = app\ntype t: int { balance maybe }", "`balance` can be yes or no"),
        ("a = app\ntype t: int { class pi }", "there's no class called `pi`"),
        ("a = dataset { x: t }\ntype t: int { class pi }", "there's no class called `pi`"),
        ("a = app\ntype t: int { unit AUD }", ""),
        ("type money: int\na = dataset { x: mony }", "no type is called `mony`, so it's read as it stands, did you mean `money`"),
        ("type stamp: int\na = dataset { x: string; y: geography }", ""),
    ]);
}

#[test]
fn a_source_is_the_one_that_was_meant() {
    all_say(&[
        ("a = dataset { x: int { from a.x } }", "`a.x` can't come from itself. Name its source, or write `from none`"),
        (
            "orders = dataset { id: int }\nlake = group { orders = dataset { id: int { from orders.id } } }",
            "`lake.orders.id` can't come from itself. The dataset it's in hides `orders.id`",
        ),
        (
            "orders = dataset { id: int }\nlake = group { orders = dataset { id: int; copy: int { from orders.id } } }",
            "`lake.orders.copy` comes from `lake.orders.id` here, and not from `orders.id`",
        ),
        ("orders = dataset { id: int }\nlake = group { orders = dataset { id: int; copy: int { from lake.orders.id } } }", ""),
        // Yesterday's balance and today's sales.
        ("s = dataset { x: int }\na = dataset { x: int { from s.x, a.x } }", ""),
        ("a = dataset { x: int; y: int { from x } }", "`x` is a column of the same dataset, so write `from a.x`"),
        ("a = dataset { x: int { from none, none } }", ""),
        ("b = dataset { y: int }\na = dataset { x: int { from none, b.y } }", "can't come from nothing and from something"),
        ("none = dataset { y: int }\na = dataset { x: int { from none } }", "something here is called `none`"),
        ("b = dataset { y: int }\na = dataset { x: int { from none } }", ""),
        ("b = dataset { y: int }\na = dataset { x: int { from b.y, b.y } }", "`b.y` is listed twice in `from`"),
    ]);
}

#[test]
fn null_no_is_never_empty() {
    let m = model("a = dataset { x: int { null no }; y: int { null \"still out\" }; z: int { null yes }; w: int }");
    let nulls: Vec<&str> = m[m.find("a").unwrap()].fields.iter().map(|f| f.null.as_str()).collect();
    assert_eq!(nulls, ["", "still out", "yes", ""]);
    let t = register::table(&m, "columns").unwrap();
    expect(&t, "| `x` | `int` | - | - |", "");
    expect(&t, "Empty means still out", "");
    expect(&t, "| `z` | `int` | - | Can be empty |", "");
}

/// `sales` and another dataset feed a metric with this formula.
fn formula(f: &str) -> String {
    told(&format!(
        "raw = group {{ orders = dataset {{ amount: int {{ unit AUD }}; day: date; id: int }} }}\n\
         clean = group {{ orders = dataset {{ meta \"main.gold.fct_orders\"; paid: int {{ unit USD }}; id: int; \"Trip no\": int; order: int; address: json }} }}\n\
         m = metric {{ formula \"{}\" }}\nraw -[data]-> m\nclean -[data]-> m\n",
        f.replace('"', "\\\"")
    ))
}

#[test]
fn formulas_find_the_names_people_write() {
    for (f, want) in [
        // The whole path counts, or the real name in `meta`.
        ("sum(raw.orders.id)", ""),
        ("sum(clean.orders.id)", ""),
        ("sum(gold.fct_orders.paid)", ""),
        ("sum(raw.orders.paid)", "uses `raw.orders.paid`, which nothing"),
        ("sum(orders.id)", "`m` uses `orders.id`, which could be `raw.orders.id` or `clean.orders.id`. Write which"),
        ("sum(slaes.amount)", "uses `slaes.amount`, which nothing"),
        // Columns named like words of SQL.
        ("max(day)", ""),
        ("sum(order) over (order by day)", ""),
        ("sum(hour)", ""),
        ("sum(\"order\")", ""),
        ("sum(\"Trip no\") + sum([Trip no]) + sum(`Trip no`)", ""),
        ("sum(\"Trip on\")", "uses `trip on`"),
        ("sum(amount) * 1e5 + 1.5e-3", ""),
        ("cast(amount as numeric)", ""),
        ("cast(amount as double precision)", ""),
        ("sum(amount) as total", ""),
        ("count(address.city)", ""),
        ("select sum(o.amount) from orders o", ""),
        ("sum(amount) + sum(paid)", "adds AUD to USD"),
    ] {
        let got = formula(f);
        assert!(want.is_empty() == got.is_empty() && got.contains(want), "{f}\nwant {want:?}\ngot  {got}");
    }
    all_say(&[
        // The other source could have it.
        ("a = dataset { x: int }\np = pipeline\nm = metric { formula \"sum(y)\" }\na -[data]-> m\np -[data]-> m", ""),
        ("a = dataset { x: int }\nm = metric { formula \"\" }\na -[data]-> m", "`formula` needs some words or SQL"),
        // A person doesn't have columns, and neither does a rule about it.
        ("a = dataset { x: int }\nann = person\nm = metric { formula \"sum(y)\" }\na -[data]-> m\nann -> m", "uses `y`"),
        (
            "term t \"T\" { means \"m\"; owner \"o\" }\na = dataset { x: int }\nb = dataset { x: int }\n\
             m = metric { formula \"sum(x)\"; means t }\nn = metric { formula \"sum(x)\"; means t }\na -[data]-> m\nb -[data]-> n",
            "`m` and `n` both mean `t`, but use the same formula on different data: a.x | b.x",
        ),
    ]);
}

#[test]
fn a_formula_says_which_columns_a_metric_takes() {
    let src = "class pii\ns = dataset { amount: int; email: text { class pii } }\nn = metric { formula \"sum(amount)\" }\nd = metric { formula \"n / 2\" }\n\
               s -[data]-> n -[data]-> d\n";
    let m = model(src);
    let names = |list: &[Found]| list.iter().map(|f| m[f.element].path.clone()).collect::<Vec<_>>().join(" ");
    let down = |of: &str| names(&trace(&m, &target(&m, of), false).found);
    assert_eq!((down("s.amount"), down("s.email")), ("n d".into(), "".into()));
    assert!(m[m.find("n").unwrap()].classes.is_empty());
    let up = trace(&m, &target(&m, "n"), true);
    assert_eq!((up.found[0].columns.clone(), up.found[0].maybe.len(), up.lines), (vec!["amount".to_string()], 0, vec![0]));
    // Something that lists no columns could bring anything.
    let m = model(&format!("{src}p = pipeline {{ class pii }}\np -[data]-> n\n"));
    assert!(!m[m.find("n").unwrap()].classes.is_empty());
}

#[test]
fn impact_names_the_columns_it_cant_rule_out() {
    let m = model("a = dataset { x: int }\nb = dataset { x: int { from a.x }; loose: int; made: int { from none } }\na -[data]-> b\n");
    for found in [trace(&m, &target(&m, "a.x"), false).found, impact(&m, &target(&m, "a")).found] {
        assert_eq!((found[0].columns.clone(), found[0].maybe.clone()), (vec!["x".to_string()], vec!["loose".to_string()]));
    }
}

#[test]
fn metrics_are_built_from_data() {
    let m = model(
        "a = dataset { x: int }\nann = person\nr = role\nq = requirement\nm = metric { formula \"sum(x)\"; owner o }\n\
         a -[data]-> m\nann -> m\nr -[grants]-> m\nm -[satisfies]-> q\n",
    );
    expect(&register::table(&m, "metrics").unwrap(), "| a |", "");
}

#[test]
fn contracts_compare_what_lists_hold() {
    let src = |t: &str| format!("a = dataset {{ x: array(string) }}\nc = contract {{ x: {t} }}\nr = report\na -[data]-> c -[serves]-> r");
    all_say(&[(&src("array(varchar)"), ""), (&src("array(int)"), "`c` promises `x` as `array(int)`")]);
}

#[test]
fn entities_are_found_by_a_key_that_means_something() {
    let pair = "entity shop \"Shop\" { means \"m\"; key id }\n";
    all_say(&[
        // One table with an `id` could well be it. Two say nothing.
        (&format!("{pair}shops = dataset {{ id: int }}"), ""),
        (
            &format!("{pair}shops = dataset {{ id: int }}\nstaff = dataset {{ id: int }}"),
            "`id` is too common a name to say which table holds `shop`. Point a column at it, as in `id: string -> shop`",
        ),
        (&format!("{pair}shops = dataset {{ id: int -> shop }}\nstaff = dataset {{ id: int }}"), ""),
        // The grain can name an entity whose key is here.
        ("entity shop \"Shop\" { means \"m\"; key shop_id }\ns = dataset { grain shop; shop_id: int }", ""),
        ("entity shop \"Shop\" { means \"m\"; key shop_id }\ns = dataset { grain shop; shop_no: int -> shop }", ""),
        ("entity shop \"Shop\" { means \"m\"; key shop_id }\ns = dataset { grain shop; shop_no: int }", "no column or entity called `shop`"),
        ("s = dataset { grain id, id; id: int }", "`id` is listed twice in `grain`"),
        // How many, with nothing said of what they do.
        ("entity a \"A\" { means \"m\" }\nentity b \"B\" { means \"m\" }\na -[\"one to many\"]-> b", "such as `a -[places \"one to many\"]-> b`"),
        // A loop's name stands for what it holds.
        ("entity shop \"Shop\" { means \"m\"; key k }\nfor e in [\"shop\"] { d[e] = dataset { x: int -> e } }", ""),
        ("entity shop \"Shop\" { means \"m\"; key k }\nfor e in [\"ship\"] { d[e] = dataset { x: int -> e; y: int -> shop } }", "no entity called `ship`, did you mean `shop`"),
    ]);
    let m = model("entity a \"A\"\nentity b \"B\"\na -[\"one to many\"]-> b");
    assert!(m.relationships[0].ratio.is_some() && m.relationships[0].verb.is_empty());
}

#[test]
fn an_environment_changes_a_column() {
    let src = "class pii\ns = dataset { m: string; n: string }\na = dataset { mail: string key { class pii; from s.m; unit x; how \"copied\" }; z: int }\n";
    let run = |env: &str| {
        let c = read(&format!("{src}environment test {{ {env} }}\nuse test"));
        (say(&c.problems), c.model)
    };
    let (bad, m) = run("extend a { mail: text { masks pii; how \"hashed\" }; extra: int }");
    let a = &m[m.find("a").unwrap()];
    let f = &a.fields[0];
    assert_eq!(bad, "");
    assert_eq!(a.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["mail", "z", "extra"]);
    assert_eq!((f.kind.as_str(), f.key, f.unit.as_str(), f.how.as_str(), f.classes.len(), f.from[0].path.as_str()), ("text", true, "x", "hashed", 0, "s.m"));
    let (_, m) = run("extend a { mail: string { from s.n } }");
    let f = &m[m.find("a").unwrap()].fields[0];
    assert_eq!((f.from.len(), f.from[0].path.as_str(), f.how.as_str()), (1, "s.n", "copied"));
    let (_, m) = run("extend a { mail: string { from none } }");
    assert!(m[m.find("a").unwrap()].fields[0].from.is_empty() && m[m.find("a").unwrap()].fields[0].made);
    expect(&run("extend a { mail: int; mail: text }").0, "already has a column called `mail`", "");
    // Outside an environment nothing can change it.
    expect(&told(&format!("{src}extend a {{ mail: int }}")), "already has a column called `mail`, at test:3", "");
}

#[test]
fn column_names_are_clear() {
    all_say(&[
        ("a = source { x: int; x = dataset }", "`a` has a column and an element that are both called `x`"),
        ("a = dataset { \"\": int }", "a column needs a name"),
        ("a = dataset { É: int; é: int }", "already has a column called `É`"),
        ("a = dataset { É: int }\nb = dataset { x: int { from a.é } }", ""),
        ("a = dataset { x: int { key yes } }", "`key` goes after the type and not in braces, as in `x: int key`"),
    ]);
}

#[test]
fn arrows_and_relations_say_what_to_write() {
    let two = "a = dataset { x: int }\nb = dataset { y: int }\n";
    all_say(&[
        (&format!("{two}a.x -> b.y"), "`a.x` is a column, and an arrow joins elements. In `b`, write `y: int { from a.x }`"),
        (&format!("{two}b.y <- a.x"), "In `b`, write `y: int { from a.x }`"),
        (&format!("{two}a.x -> b"), "Connect `a`, and say which columns with `from`"),
        ("a = service\nb = database\nb -[written_by]-> a", "`written_by` is `writes` read from the other end, so turn it round: `a -[writes]-> b`"),
        ("a = person\nr = role\na <-[member_of]-> r", "`member_of` goes one way, and `r` can't start it. Write `a -[member_of]-> r`"),
        ("a = role\nr = role\na <-[member_of]-> r", ""),
        ("a = dataset\nb = dataset\na <-[data]-> b", ""),
    ]);
}

#[test]
fn a_kind_can_only_have_properties_that_work() {
    all_say(&[
        ("kind shop : app { stores: number }\ns = shop", "in rules, `stores` already gives the elements joined that way"),
        ("kind shop : app { \"floor area\": number }\ns = shop", "a property needs a plain name, such as `floor_area`"),
        ("kind shop : app { layer data; layer platform }\ns = shop", "already sets `layer` to `data`"),
        ("kind shop : app { floor_area: number }\ns = shop { floor_area 3 }", ""),
    ]);
}

#[test]
fn the_table_of_columns_says_everything() {
    let m = model(
        "term t \"Stock\" { means \"m\"; owner \"o\" }\nentity e \"Shop\" { means \"m\" }\ng = group { a = dataset \"Orders\" { id: int key -> e { means t; balance yes; watermark yes } } }\n\
         b = dataset \"Orders\" { id: int }\nc = dataset \"Other\" { id: int }",
    );
    let t = register::table(&m, "columns").unwrap();
    for want in ["| Orders (`g.a`) | `id` | `int` | - | Key. Identifies Shop. Stock. A balance. Says which rows are new |", "| Orders (`b`) |", "| Other |"] {
        expect(&t, want, "");
    }
}
