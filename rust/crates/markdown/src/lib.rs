//! Finds mermarch blocks in Markdown and puts drawings in their place. The
//! caller does the drawing and keeps the files.

mod block;
mod write;

pub use block::{Block, Document, Unclosed, read, replace};
pub use write::{Cited, frame, mermaid, picture, sources};

/// What a document's own metadata asks for, from the `---` lines at its top.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// `mermarch-format: png`
    pub format: Option<String>,
    /// `mermarch-interactive: true`
    pub interactive: bool,
}

impl Settings {
    /// Reads the plain `name: value` lines. Other YAML is passed over.
    pub fn of(source: &str) -> Self {
        let mut out = Self::default();
        let mut lines = source.trim_start_matches('\u{feff}').lines();
        if lines.next().map(str::trim_end) != Some("---") {
            return out;
        }
        for l in lines {
            if matches!(l.trim_end(), "---" | "...") {
                return out;
            }
            let Some((name, value)) = l.split_once(':') else { continue };
            let value = value.split(" #").next().unwrap_or("").trim().trim_matches(['"', '\'']);
            match name {
                "mermarch-format" if !value.is_empty() => out.format = Some(value.to_string()),
                "mermarch-interactive" => out.interactive = value == "true",
                _ => {}
            }
        }
        // Never closed, so it wasn't metadata.
        Self::default()
    }

    /// Whether a block gets an interactive page. Its own word beats the document's.
    pub fn live(&self, b: &Block) -> bool {
        match b.attr("interactive") {
            Some(v) => v == "true",
            None => self.interactive,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata() {
        let s = Settings::of("---\ntitle: A\nmermarch-format: \"png\" # small\nmermarch-interactive: true\n---\n\nmermarch-format: svg\n");
        assert_eq!(s, Settings { format: Some("png".into()), interactive: true });
        assert_eq!(Settings::of("---\nmermarch-format: png\n"), Settings::default());
        assert_eq!(Settings::of("mermarch-format: png\n"), Settings::default());
    }

    #[test]
    fn a_block_decides_for_itself() {
        let d = read("```mermarch {interactive=false}\n```\n```mermarch\n```\n").unwrap();
        let on = Settings { interactive: true, ..Default::default() };
        assert_eq!((on.live(&d.blocks[0]), on.live(&d.blocks[1])), (false, true));
        assert!(!Settings::default().live(&d.blocks[1]));
    }
}
