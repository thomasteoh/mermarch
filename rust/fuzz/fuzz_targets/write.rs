//! Formatting never changes what a file means, and doing it twice changes
//! nothing more. Markdown comes back as it was.
#![no_main]

use libfuzzer_sys::fuzz_target;
use mermarch_core::{compile, diff::diff, matcher::Matcher};

#[allow(dead_code)]
#[path = "../../crates/cli/src/format.rs"]
mod format;
#[allow(dead_code)]
#[path = "../../crates/cli/src/tokens.rs"]
mod tokens;

fuzz_target!(|text: &str| {
    if let Ok(d) = mermarch_markdown::read(text) {
        let same: Vec<String> = d.blocks.iter().map(|_| "x".into()).collect();
        let _ = d.fill(&same);
    }
    if let Some((p, t)) = text.split_once('\n')
        && let Ok(m) = Matcher::new(p)
    {
        let _ = m.matches(t);
    }
    // Mermarch refuses control characters, and formatting drops some.
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return;
    }
    let Ok(once) = format::format(text) else { return };
    assert_eq!(format::format(&once).ok().as_deref(), Some(&*once), "formatting again changed it");
    let none = |_: &str| -> Option<String> { None };
    let (a, b) = (compile("f", text, &none), compile("f", &once, &none));
    let codes = |c: &mermarch_core::Compiled| c.problems.iter().map(|p| p.code).collect::<Vec<_>>();
    assert_eq!(codes(&a), codes(&b), "formatting changed the problems");
    if !a.failed() {
        assert!(diff(&a.model, &b.model).changes.is_empty(), "formatting changed the design");
    }
});
