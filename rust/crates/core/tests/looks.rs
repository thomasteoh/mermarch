//! Rich text, themes and styles.

mod common;
use common::*;
use mermarch_core::kinds::*;
use mermarch_core::theme::{self, contrast, load};
use mermarch_core::{compile, rich};

fn runs(s: &str) -> String {
    let r = rich::read(s.into(), true).unwrap();
    let say = |r: &mermarch_core::Run| {
        let marks = [(r.bold, "b"), (r.italic, "i"), (r.code, "c"), (r.raise > 0, "^"), (r.raise < 0, "_"), (r.cite.is_some(), "r")];
        let marks: String = marks.iter().filter(|m| m.0).map(|m| m.1).collect();
        format!("{}|{marks}", r.cite.as_ref().unwrap_or(&r.text))
    };
    r.runs.iter().map(say).collect::<Vec<_>>().join(" / ")
}

#[test]
fn rich_text() {
    for (src, want) in [
        ("**bold** and *slant*", "bold and slant"),
        ("`fct_sales` in raw_zone_a", "fct_sales in raw_zone_a"),
        ("$5 to $10", "$5 to $10"),
        ("2 * 3 * 4", "2 * 3 * 4"),
        (r"\*not\* \$x$", "*not* $x$"),
        ("a <br> b<BR/>c", "a\nb\nc"),
        ("a < b", "a < b"),
        ("**open", "**open"),
        (r"$x_{t-1}^2$", "x_(t−1)^2"),
        (r"$\frac{a+b}{c}$", "(a + b)/c"),
        (r"$\frac{1}{ab}$", "1/(ab)"),
        (r"$\sigma \le -2$", "σ ≤ −2"),
        (r"$\sqrt{x+1}$", "√(x + 1)"),
        (r"$\text{MAPE} < 15\%$", "MAPE < 15%"),
        (r"$\frac{1}{n} \sum_t x$", "(1/n)∑_tx"),
        (r"$x\frac{a}{b} + 1$", "x(a/b) + 1"),
        ("**a *b* c**", "a b c"),
    ] {
        assert_eq!(&*rich::read(src.into(), true).unwrap(), want, "{src}");
    }
    for src in [r"$\hat y$", r"$\begin{x}$", "$x^{a^b}$", "${x$", "$x}$", r"$\frac{a}$", r"$\sqrt[3]{x}$", "$x^$"] {
        assert!(rich::read(src.into(), true).is_err(), "{src} should fail");
    }
    expect(&say(&read("\na = app \"$\\hat y$\"").problems), "test:2: can't draw `$\\hat y$` in a label: \\hat isn't supported", "");
}

#[test]
fn styled_text_becomes_runs() {
    assert_eq!(runs("Plain, $5 to $10, a_b_c"), "", "plain text costs nothing");
    assert_eq!(runs("**a *b* c** `d`"), "a |b / b|bi /  c|b /  | / d|c");
    assert_eq!(runs("**$x^2$**"), "x|bi / 2|b^");
    assert_eq!(runs("Kept [^policy], *x*"), "Kept| / policy|r / , | / x|i");
}

#[test]
fn presets_are_readable() {
    for p in theme::presets().chain(["themes/brand.mermarch"]) {
        load(p, "", &example).unwrap_or_else(|e| panic!("{}", say(&e)));
    }
    let t = load("brand.mermarch", "themes", &example).unwrap();
    assert_eq!((t.radius, t.compact, t.glyph.as_str(), t.line(Line::Data).width), (3.0, true, "#002068", 2.2));
}

const STYLED: &str = "a = app \"Payments\" { layer application; tag \"critical\"; OWN }\nb = dataset \"Orders\" { layer data }\na -> b\n";

#[test]
fn style_order() {
    let rules = "style quiet { accent \"#000001\" }\nstyle tag \"critical\" { accent \"#000002\"; look bar }\nstyle layer application { accent \"#000003\"; shape cut }\n\
                 style app { accent \"#000004\" }\nstyle all { accent \"#000005\"; look tile }\n";
    for (own, want) in [("", "#000002"), ("style quiet", "#000001")] {
        let (m, _) = dressed(&(STYLED.replace("OWN", own) + rules), "");
        let (a, b) = (&at(&m, "a").paint, &at(&m, "b").paint);
        assert_eq!((a.accent.as_str(), a.look, a.shape), (want, Look::Bar, Shape::Cut));
        assert_eq!((b.accent.as_str(), b.look), ("#000005", Look::Tile));
    }
    let (m, _) = dressed(&(STYLED.replace("OWN", "look plain") + rules), "");
    assert_eq!(at(&m, "a").paint.look, Look::Plain, "an element's own look wins");
}

#[test]
fn style_errors() {
    let plain = STYLED.replace("OWN", "");
    for (add, want) in [
        ("style app { fill \"#FFFF00\"; ink \"#FFFFFF\" }", "contrast"),
        ("style app { fill #FF0000 }", "Put the colour in quotes"),
        ("style app { shpe cut }", "did you mean `shape`"),
        ("theme drk", "test:4: there's no theme called `drk`, did you mean `dark`"),
        ("theme zebra", "Use clean, blueprint"),
        ("theme clean { line data { width 1.5 } }", "differ only in colour"),
        ("theme { muted \"#BBBBBB\" }", "contrast"),
        ("theme \"../../../../etc/passwd.mermarch\"", "outside the project"),
        ("theme \"nothing.mermarch\"", "can't read"),
        ("theme { radius 99 }", "0 to 16"),
        ("theme { extends dark }", "write the base after `theme`"),
        ("theme { glph \"#000000\" }", "did you mean `glyph`"),
        ("interact { flow sometimes }", "hover, always, off"),
        ("interact { reach 0 }", "or `all`"),
        ("style app { opacity 0 }", "from 0.1 to 1"),
        ("style app { texture tartan }", "crosshatch"),
        ("style colour \"x\" { look bar }", "can be tag, layer"),
        ("style app", "needs a block"),
        ("style darabase { look bar }", "nothing uses the style `darabase`, did you mean `database`"),
    ] {
        expect(&wrong(&format!("{plain}{add}"), ""), want, add);
    }
    expect(&wrong(&(STYLED.replace("OWN", "style quite") + "style quiet { look bar }"), ""), "did you mean `quiet`", "");
}

#[test]
fn themes_extend_and_stay_in_the_project() {
    let files = Files::new(&[
        ("loop.mermarch", "extends \"loop.mermarch\""),
        ("a.mermarch", "extends \"sub/b.mermarch\""),
        ("sub/b.mermarch", "extends \"../a.mermarch\""),
        ("late.mermarch", "radius 2\nextends print"),
        ("out.mermarch", "extends \"../../x.mermarch\""),
        ("shape.mermarch", "a = app"),
        ("ok.mermarch", "let c = \"#123456\"\nextends print\nglyph c"),
        ("old.json", "{\n \"ink\": \"#111111\", \"surfaces\": [\"#F0F0F0\", \"#E8E8E8\"], \"sans\": \"Foo, Arial\"\n}"),
        ("grey.json", "{\"muted\": \"#BBBBBB\"}"),
        ("typo.json", "{\"inc\": \"#111111\"}"),
        ("half.json", "{\"ink\": "),
    ]);
    for (f, want) in [
        ("loop.mermarch", "extends itself"),
        ("a.mermarch", "extends itself"),
        ("late.mermarch", "`extends` goes first"),
        ("out.mermarch", "outside the project"),
        ("shape.mermarch", "`a` needs a value"),
        ("grey.json", "contrast"),
        ("typo.json", "can't set `inc`"),
        ("half.json", "expected a value"),
    ] {
        expect(&wrong_with(&format!("a = app\ntheme \"{f}\""), "", &files), want, f);
    }
    let t = load("ok.mermarch", "", &files).unwrap();
    assert_eq!((t.glyph.as_str(), t.radius), ("#123456", 2.0));
    let t = load("old.json", "", &files).unwrap();
    assert_eq!((t.ink.as_str(), t.surfaces[1].as_str(), t.sans.as_str()), ("#111111", "#E8E8E8", "Foo, Arial"));
}

#[test]
fn a_brand_brings_its_fonts() {
    let mut files =
        Files::new(&[("brand/t.mermarch", "font sans \"Foo\" \"r.ttf\" \"s.ttf\" \"i.ttf\"\nfont mono \"Bar\" \"m.ttf\""), ("bad.mermarch", "font mono \"Bar\" \"bad.mermarch\"")]);
    for f in ["r", "s", "i", "m"] {
        files.0.insert(format!("brand/{f}.ttf"), [b"\0\x01\0\0", f.as_bytes()].concat());
    }
    let t = load("brand/t.mermarch", "", &files).unwrap();
    let last = |f: &Option<std::sync::Arc<Vec<u8>>>| f.as_ref().and_then(|b| b.last().copied());
    assert_eq!([last(&t.fonts[0]), last(&t.fonts[1]), last(&t.fonts[2]), last(&t.italic)], [Some(b'r'), Some(b's'), Some(b'm'), Some(b'i')]);
    assert_eq!((t.sans.as_str(), t.mono.as_str()), ("Foo", "Bar"));
    expect(&say(&load("bad.mermarch", "", &files).unwrap_err()), "isn't a TTF or OTF font", "");
    expect(&wrong_with("a = app\ntheme { font sans \"Foo\" \"r.ttf\" \"s.ttf\" }", "", &files), "test:2: can't read the font `r.ttf`", "");
}

#[test]
fn a_theme_on_the_command_line_wins() {
    let m = model("a = app\ntheme print { radius 9 }\ninteract { flow always }\nstyle app { look bar }\n");
    let t = theme::choose(&m, None, Some("dark"), &example).unwrap();
    assert_eq!((t.radius, t.ink.as_str(), t.rules.len()), (9.0, "#000000", 1));
    let t = theme::choose(&m, Some("dark"), None, &example).unwrap();
    assert_eq!((t.radius, t.ink.as_str(), t.rules.len()), (6.0, "#EEF3F7", 1));
    assert_eq!((t.interact.flow.as_str(), t.interact.tooltips.as_str(), t.on_badge.as_str()), ("always", "full", "#000000"));
    let t = theme::choose(&model("a = app"), None, Some("dark"), &example).unwrap();
    assert_eq!(t.ink, "#EEF3F7");
    // A theme named in an included file is found beside that file.
    let files = Files::new(&[("shared/look.mermarch", "theme \"brand.mermarch\""), ("shared/brand.mermarch", "radius 1")]);
    let c = compile("main.mermarch", "include \"shared/look.mermarch\"\na = app", &files);
    assert_eq!(theme::choose(&c.model, None, None, &files).unwrap().radius, 1.0);
}

#[test]
fn the_legend_explains_styles_in_use() {
    let (m, _) = dressed("a = app { tag \"x\" }\nstyle tag \"x\" { look solid; accent \"#B3261E\"; key \"Critical\" }\nstyle tag \"y\" { key \"Unused\" }", "");
    assert_eq!(m.keys.iter().map(|k| (k.label.as_str(), k.paint.fill.as_str(), k.paint.ink.as_str())).collect::<Vec<_>>(), [("Critical", "#B3261E", "#FFFFFF")]);
}

/// Words over a texture have to stay readable in every theme.
#[test]
fn textures_stay_readable() {
    for p in theme::presets() {
        for tx in &Texture::WORDS[1..] {
            for look in Look::WORDS {
                let (m, _) = dressed(&format!("a = app \"A\" \"Detail\"\nstyle app {{ look {look}; texture {tx}; opacity 0.5 }}"), p);
                let s = &at(&m, "a").paint;
                let (ink, muted) = (contrast(&s.ink, &s.mark), contrast(&s.muted, &s.mark));
                assert!(ink >= 4.5 && muted >= 4.4, "{p} {tx} {look}: {ink:.1} and {muted:.1}");
            }
        }
    }
}
