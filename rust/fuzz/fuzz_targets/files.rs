//! Any bytes as a picture or a font.
#![no_main]

use libfuzzer_sys::fuzz_target;
use mermarch_core::{Loader, compile, theme::choose};
use mermarch_render::{Options, Picture, draw, pixels};

struct Files<'a>(&'a [u8]);
impl Loader for Files<'_> {
    fn load(&self, _: &str) -> Option<String> {
        None
    }
    fn bytes(&self, _: &str) -> Option<Vec<u8>> {
        Some(self.0.to_vec())
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((pick, rest)) = data.split_first() else { return };
    let name = ["a.svg", "a.png", "a.jpg", "a.webp", "a.ttf"][*pick as usize % 5];
    let source = if name == "a.ttf" {
        "theme { font sans \"X\" \"a.ttf\" \"a.ttf\" }\na = app \"Words\"\n".to_string()
    } else {
        format!("a = app \"Words\" {{ picture \"./{name}\"; alt \"A\" }}\n")
    };
    let files = Files(rest);
    let c = compile("f", &source, &files);
    let Ok(theme) = choose(&c.model, None, None, &files) else { return };
    let icons = |n: &str| Picture::named(n, rest.to_vec());
    if let Ok(d) = draw(&c, &Options { theme: &theme, icons: &icons }) {
        let _ = pixels::png(&d.svg, 1.0, 1.0);
        let _ = pixels::pdf(&d.svg, 1.0);
    }
});
