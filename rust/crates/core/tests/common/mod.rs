#![allow(dead_code)]
use mermarch_core::theme::{choose, dress};
use mermarch_core::{Compiled, Diagnostic, Element, Loader, Model, Theme, compile, focus, view};
use std::collections::BTreeMap;

pub fn example(p: &str) -> Option<String> {
    std::fs::read_to_string(format!("{}/../../../examples/{p}", env!("CARGO_MANIFEST_DIR"))).ok()
}

/// Files held in memory. Text files work as fonts too.
pub struct Files(pub BTreeMap<String, Vec<u8>>);

impl Files {
    pub fn new(list: &[(&str, &str)]) -> Self {
        Self(list.iter().map(|(k, v)| (k.to_string(), v.as_bytes().to_vec())).collect())
    }
}
impl Loader for Files {
    fn load(&self, p: &str) -> Option<String> {
        String::from_utf8(self.0.get(p)?.clone()).ok()
    }
    fn bytes(&self, p: &str) -> Option<Vec<u8>> {
        self.0.get(p).cloned()
    }
}

pub fn read(src: &str) -> Compiled {
    compile("test", src, &example)
}

pub fn model(src: &str) -> Model {
    let c = read(src);
    assert!(!c.failed(), "{:?}\n{src}", c.problems.iter().map(ToString::to_string).collect::<Vec<_>>());
    c.model
}

/// The part of the model a drawing shows.
pub fn shown(src: &str) -> Model {
    let m = model(src);
    match (m.ask.view, m.ask.focus) {
        (None, Some(f)) => focus::focus(&m, f, m.ask.hops),
        _ => view::view(&m, m.ask.depth),
    }
}

pub fn say(list: &[Diagnostic]) -> String {
    list.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
}

/// Everything wrong, from reading to looks.
pub fn wrong(src: &str, theme: &str) -> String {
    wrong_with(src, theme, &example)
}
pub fn wrong_with(src: &str, theme: &str, files: &dyn Loader) -> String {
    let mut c = compile("test", src, files);
    if !c.failed() {
        match choose(&c.model, Some(theme), None, files) {
            Ok(t) => {
                let mut v = view::view(&c.model, 0);
                c.problems.extend(dress(&mut v, &t));
            }
            Err(e) => c.problems.extend(e),
        }
    }
    say(&c.problems)
}

pub fn dressed(src: &str, theme: &str) -> (Model, Theme) {
    let mut m = shown(src);
    let t = choose(&m, Some(theme), None, &example).unwrap_or_else(|e| panic!("{}", say(&e)));
    let bad = dress(&mut m, &t);
    assert!(bad.iter().all(|b| b.severity == mermarch_core::Severity::Warning), "{}\n{src}", say(&bad));
    (m, t)
}

pub fn at<'a>(m: &'a Model, path: &str) -> &'a Element {
    &m[m.find(path).unwrap_or_else(|| panic!("no {path}"))]
}

pub fn expect(got: &str, want: &str, src: &str) {
    assert!(got.contains(want), "{src:?}\nwant {want:?}\ngot  {got}");
}

pub fn lines(m: &Model) -> Vec<String> {
    m.edges.iter().map(|e| format!("{}>{}", m[e.from].path, m[e.to].path)).collect()
}
