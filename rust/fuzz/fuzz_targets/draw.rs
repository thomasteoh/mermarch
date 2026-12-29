//! Any text, drawn in any view. It never stops the program, and the same text
//! always gives the same drawing.
#![no_main]

use libfuzzer_sys::fuzz_target;
use mermarch_core::{Theme, compile, diff::diff, meaning};
use mermarch_render::{NoIcons, Options, draw, mermaid, shown};

const VIEWS: [&str; 10] = ["flow", "board", "layers", "map", "concepts", "entities", "matrix", "transit", "meaning", ""];

fuzz_target!(|data: &[u8]| {
    let Some((pick, rest)) = data.split_first() else { return };
    let Ok(text) = std::str::from_utf8(rest) else { return };
    let view = VIEWS[*pick as usize % VIEWS.len()];
    let source = if view.is_empty() { text.to_string() } else { format!("{text}\nview {view}\n") };
    let none = |_: &str| -> Option<String> { None };
    let c = compile("f", &source, &none);
    if c.failed() {
        return;
    }
    assert!(diff(&c.model, &c.model).changes.is_empty(), "a model differs from itself");
    let _ = meaning::review(&c.model);
    // Large ones are slow with the checks a fuzzer adds, and say little more.
    if c.model.elements.len() > 60 || c.model.edges.len() > 90 {
        return;
    }
    let theme = Theme::default();
    let _ = mermaid(&shown(&c.model), &theme);
    let o = Options { theme: &theme, icons: &NoIcons };
    if let Ok(a) = draw(&c, &o) {
        assert!(!a.svg.contains("NaN") && !a.svg.contains("inf\""), "a place isn't a number");
        assert!(draw(&c, &o).is_ok_and(|b| a.svg == b.svg), "two drawings of one text differ");
    }
});
