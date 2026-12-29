//! One way to lay out source. It only moves spaces, and never adds, drops or
//! moves a word, a sign, a comment or a line.

use crate::tokens::{Kind, Token, tokens};

/// The line and what's wrong, when laying it out could change what it means.
pub type Fault = (u32, &'static str);

const STEP: &str = "  ";

/// Signs with a space on both sides.
const APART: &[&str] = &["->", "<-", "<->", "--", "=", "==", "!=", "<", "<=", ">", ">=", "-[", "<-[", "]->"];

pub fn format(src: &str) -> Result<String, Fault> {
    let all = tokens(src);
    let mut out = String::with_capacity(src.len() + src.len() / 8);
    // Each open bracket, and the line it's on. Brackets opened together on a
    // line indent the lines below by one step, not one each.
    let mut open: Vec<(&str, u32)> = Vec::new();
    for line in all.split_inclusive(|t| t.kind == Kind::Line) {
        let words = line.strip_suffix(&line[line.len() - 1..]).filter(|_| line[line.len() - 1].kind == Kind::Line).unwrap_or(line);
        let closers = words.iter().take_while(|t| matches!(t.text, "}" | "]" | ")") && t.kind == Kind::Sign).count();
        let mut deep = levels(&open[..open.len().saturating_sub(closers)]);
        // A line that starts with an arrow carries on from the one above.
        deep += usize::from(words.first().is_some_and(|t| t.kind == Kind::Sign && matches!(t.text, "->" | "<-" | "<->" | "--" | "-[" | "<-[")));
        for (i, t) in words.iter().enumerate() {
            if !t.closed() {
                return Err((t.line, "this string is missing its closing quote"));
            }
            if i == 0 {
                (0..deep).for_each(|_| out.push_str(STEP));
            } else if space(&words[i - 1], t) {
                out.push(' ');
            }
            if t.kind == Kind::Sign {
                bracket(t, &mut open)?;
            }
            out.push_str(t.text);
        }
        out.push('\n');
    }
    if let Some(o) = open.first() {
        return Err((o.1, "this bracket is never closed"));
    }
    // One line end at the end of the file, and none in an empty one.
    let mut out = out.trim_end_matches('\n').to_string();
    if !out.is_empty() {
        out.push('\n');
    }
    if src.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    Ok(if src.starts_with('\u{FEFF}') { format!("\u{FEFF}{out}") } else { out })
}

fn levels(open: &[(&str, u32)]) -> usize {
    open.iter().enumerate().filter(|(i, o)| *i == 0 || open[i - 1].1 != o.1).count()
}

fn bracket<'a>(t: &Token<'a>, open: &mut Vec<(&'a str, u32)>) -> Result<(), Fault> {
    let closes = |o: &str| matches!((o, t.text), ("{", "}") | ("[", "]") | ("(", ")") | ("-[" | "<-[", "]->"));
    match t.text {
        "{" | "[" | "(" | "-[" | "<-[" => open.push((t.text, t.line)),
        "}" | "]" | ")" | "]->" => match open.pop() {
            Some(o) if closes(o.0) => {}
            _ => return Err((t.line, "this bracket closes nothing")),
        },
        _ => {}
    }
    Ok(())
}

/// Whether a space goes between two tokens on a line. Where the language could
/// come to care, such as before `[`, what the person wrote stays.
fn space(a: &Token, b: &Token) -> bool {
    let sign = |t: &Token, list: &[&str]| t.kind == Kind::Sign && list.contains(&t.text);
    if b.kind == Kind::Comment {
        return true;
    }
    if b.kind == Kind::End || sign(b, &[",", ")", "]", "]->"]) || sign(a, &["(", "[", "-[", "<-["]) {
        return false;
    }
    if a.is("{") && b.is("}") {
        return false;
    }
    // Two signs with nothing between them, such as `-->`, aren't ours to split.
    let mark = |t: &Token| t.kind == Kind::Sign && !matches!(t.text, "{" | "}" | "[" | "]" | "(" | ")" | "]->" | "-[" | "<-[" | "," | ":");
    if mark(a) && mark(b) && !b.gap {
        return false;
    }
    a.kind == Kind::End || sign(a, &[",", "{", "}"]) || sign(b, &["{", "}"]) || sign(a, APART) || sign(b, APART) || b.gap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_and_indents() {
        let src = "\n# top   \na=app   \"A  b\"{tone gold;owner \"x\"}#why\n\n\ng =group{\nb= app\n  // note\n  b->a-[ data ]->c[ f,g ]->d \"z\"\nlet l=[{a:\"b\",\nc : 1.5},\n  \"q\"]\n    -> x\n}\n\n";
        let want = "\n# top\na = app \"A  b\" { tone gold; owner \"x\" } #why\n\n\ng = group {\n  b = app\n  // note\n  b -> a -[data]-> c[f, g] -> d \"z\"\n  let l = [{ a:\"b\",\n    c : 1.5 },\n    \"q\"]\n    -> x\n}\n";
        assert_eq!(format(src).unwrap(), want);
        assert_eq!(format(want).unwrap(), want);
    }

    #[test]
    fn signs_that_touch_stay_together() {
        for src in ["a --> b\n", "a -.-> b\n", "a ==> b\n", "a => b\n", "a --- b\n", "a <--> b\n"] {
            assert_eq!(format(src).unwrap(), src);
        }
        assert_eq!(format("a[x]->b[y]--c\rd<-e\r").unwrap(), "a[x] -> b[y] -- c\nd <- e\n");
        assert_eq!(format("cafe\u{301}->b # x\rc=app").unwrap(), "cafe\u{301} -> b # x\nc = app\n");
    }

    #[test]
    fn broken_source_is_left_alone() {
        for (src, line) in [("a = app \"x\n", 1), ("\na = group {\n", 2), ("}\n", 1), ("x[a)\n", 1), ("a -[data] b", 1)] {
            assert_eq!(format(src).unwrap_err().0, line, "{src}");
        }
    }

    #[test]
    fn files_keep_their_line_ends() {
        assert_eq!(format("\u{FEFF}a->b\r\n\r\n# c\r\n").unwrap(), "\u{FEFF}a -> b\r\n\r\n# c\r\n");
        assert_eq!((format("").unwrap(), format("\n\n").unwrap()), (String::new(), String::new()));
    }

    fn examples() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
        let mut out = vec![];
        for dir in [dir.clone(), dir.join("themes"), dir.join("../rust/crates/core/themes")] {
            for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "mermarch")) {
                out.push((f.path().display().to_string(), std::fs::read_to_string(f.path()).unwrap()));
            }
        }
        assert!(out.len() > 8);
        out
    }

    /// Every block of the design document, with what each takes for granted
    /// at the end, and forms the document doesn't show.
    fn design() -> Vec<(String, String)> {
        const STUBS: &str = "core = storage\ndr_site = group { copy = storage }\napi = app\norders = azure.sql_database\nnfr4 = requirement\ngold = group { revenue = dataset; contacts = dataset { tone gold; email: string { class pii } } }\nclass pii \"P\" { }\nvault = secret\nplatform = group { a = app }\nhub = group { firewall = firewall }\nraw <- shop\nraw -> model -> gold\nenvironment prod { }\nrule pii_in_gold { for c in every column }";
        const MORE: &[&str] = &[
            "kind a.b:app{size:one_of(S,L){default S};n:number}\nx=a.b{size L;n 3}\ny = a.b \"Y\"{ status planned }",
            "module m{given to:element;given n:number{default 2}\nfor i in [1,2]{a[i]=app \"A{i}\"{owner \"o\"}\na[i] ->to}\nif n==2{b=app}else{c=app}}\nq=app\nz=m \"Z\"{to q}\nmoved old to q",
            "a=app;b=app{status unconfirmed}\nenvironment p \"P\"{extend a{owner \"x\"}\nwithout b}\nview v \"V\"{use p;only a}\nview w{trace a down}\ntrace t \"T\"{a->b \"1\"->a}\nfollow t",
            "entity a \"A\"{key k}\nentity b:a \"B\"{domain \"D\"}\na-[has \"one to many\"]->b{means \"x\"}\nb-[\"is part of\"]->a->b \"holds\"",
            "class pii{owner \"o\"}\nd=dataset{a:string key{class pii};b:decimal(18,2){from d.a;how \"x\";masks pii}}\nrule r \"R\"{for c in every column where c has pii and not(c.name==\"b\")\nneeds c.dataset governed_by policy}\nwaive r on d.a{because \"b\";until \"2027-01-01\"}\ncontrol k{evidence r,d}",
        ];
        let blocks = include_str!("../../core/tests/spec.md").split("```").skip(1).step_by(2);
        let blocks: Vec<_> = blocks.map(|b| b.split_once('\n').unwrap().1.to_string()).collect();
        assert_eq!(blocks.len(), 17);
        let names = |l: &str| l.split(' ').take(2).collect::<Vec<_>>().join(" ") + " ";
        let stubbed = blocks.iter().map(|b| STUBS.lines().filter(|l| !b.contains(&names(l))).fold(b.clone(), |b, l| b + l + "\n"));
        stubbed.chain(MORE.iter().map(|m| m.to_string())).map(|b| (b.clone(), b)).collect()
    }

    /// The model without positions, which are the one thing that may move.
    fn model(src: &str) -> String {
        fn strip(v: &mut serde_json::Value) {
            match v {
                serde_json::Value::Object(o) => {
                    o.remove("at");
                    o.values_mut().for_each(strip);
                }
                serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
                _ => {}
            }
        }
        let c = mermarch_core::compile("a", src, &|_: &str| None);
        let mut v = serde_json::json!([c.model, c.problems, format!("{:?}", c.model.ask).replace(|c: char| c.is_ascii_digit(), "")]);
        strip(&mut v);
        v.to_string()
    }

    #[test]
    fn the_new_forms_are_right() {
        for (_, src) in design() {
            let c = mermarch_core::compile("a", &src, &|_: &str| None);
            let bad: Vec<_> = c.problems.iter().filter(|p| p.blocks()).collect();
            assert!(bad.is_empty(), "{src}\n{bad:?}");
        }
    }

    #[test]
    fn the_model_never_changes() {
        for (name, src) in examples().into_iter().chain(design()) {
            let done = format(&src).unwrap();
            assert_eq!(model(&src), model(&done), "{name}");
            assert_eq!(format(&done).unwrap(), done, "{name}");
            let words = |s: &str| tokens(s).iter().map(|t| t.text.to_string()).collect::<Vec<_>>();
            assert_eq!(words(src.trim_end()), words(done.trim_end()), "{name}");
            // As tight as it goes, and then loose.
            for wide in [0, 1, 3] {
                let mut odd = String::new();
                let mut last: Option<Token> = None;
                for t in tokens(&src) {
                    let must = last.is_some_and(|l| l.kind != Kind::Sign && t.kind != Kind::Sign && l.kind != Kind::Line);
                    let tight = t.is("[") || t.is(".") || last.is_some_and(|l| l.is("."));
                    odd += &" ".repeat(if tight { 0 } else { wide.max(usize::from(must)) });
                    odd += t.text;
                    last = Some(t);
                }
                let again = format(&odd).unwrap();
                assert_eq!(model(&src), model(&again), "{name} {wide}");
                assert_eq!(format(&again).unwrap(), again, "{name} {wide}");
            }
        }
    }

    #[test]
    fn any_text_is_stable_or_refused() {
        let bits = ["a", "-", "->", "[", "]", "{", "}", "\"", "\\", "#", "//", "/", ";", "\n", " ", ",", "=", "<", "é", ".", "]->", "-[", "(", ")", ":", "\r"];
        let mut seed = 7u64;
        for _ in 0..40_000 {
            let mut s = String::new();
            for _ in 0..seed % 14 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                s += bits[(seed >> 33) as usize % bits.len()];
            }
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407) >> 1;
            if let Ok(once) = format(&s) {
                assert_eq!(format(&once).as_ref(), Ok(&once), "{s:?}");
                let words = |s: &str| tokens(s).iter().filter(|t| t.kind != Kind::Line).map(|t| t.text.to_string()).collect::<Vec<_>>();
                assert_eq!(words(&s), words(&once), "{s:?}");
            }
        }
    }
}
