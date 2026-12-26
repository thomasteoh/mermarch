use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// The line of the file its source starts on, from 1.
    pub line: usize,
    pub source: String,
    pub id: String,
    /// `caption`, `width`, `height`, `table`, `interactive` and any others.
    pub attrs: BTreeMap<String, String>,
}

impl Block {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(String::as_str)
    }
}

/// A mermarch block with no end, by the line it starts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unclosed(pub usize);

impl fmt::Display for Unclosed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "line {}: this mermarch block is never closed", self.0)
    }
}
impl std::error::Error for Unclosed {}

/// A Markdown file with its mermarch blocks taken out.
#[derive(Debug, PartialEq, Eq)]
pub struct Document<'a> {
    pub blocks: Vec<Block>,
    /// What comes before, between and after the blocks. One more than those.
    text: Vec<&'a str>,
}

impl Document<'_> {
    /// Puts one answer in the place of each block. Everything else is returned
    /// exactly as it was.
    pub fn fill(&self, answers: &[String]) -> String {
        let mut out = String::new();
        for (i, t) in self.text.iter().enumerate() {
            out += t;
            if i + 1 < self.text.len() {
                out += answers.get(i).map_or("", |a| a.trim_end_matches('\n'));
            }
        }
        out
    }
}

/// An opening fence: its indent, its marks and what follows them.
fn fence(line: &str) -> Option<(usize, &str, &str)> {
    let rest = line.trim_start_matches(' ');
    let indent = line.len() - rest.len();
    let mark = rest.chars().next().filter(|c| "`~".contains(*c))?;
    let info = rest.trim_start_matches(mark);
    let marks = &rest[..rest.len() - info.len()];
    let info = info.trim();
    // Backticks later in the line make it inline code.
    (indent < 4 && marks.len() > 2 && !(mark == '`' && info.contains('`'))).then_some((indent, marks, info))
}

fn closes(line: &str, marks: &str) -> bool {
    let t = line.trim_end();
    let body = t.trim_start_matches(' ');
    t.len() - body.len() < 4 && body.len() >= marks.len() && body.chars().all(|c| marks.starts_with(c))
}

/// Reads `mermarch {#id caption="..."}` and pandoc's `{.mermarch ...}`. None
/// when the block belongs to another language.
fn info(s: &str) -> Option<Block> {
    let (word, rest) = match s.split_once('{') {
        Some((w, r)) => (w.trim(), Some(r)),
        None => (s.split_whitespace().next().unwrap_or(""), None),
    };
    let mut b = Block::default();
    let mut class = word.to_string();
    let mut rest = rest.unwrap_or("");
    while let Some(c) = rest.chars().next() {
        let name = |s: &str, more: &str| s.find(|c: char| !c.is_alphanumeric() && !more.contains(c)).unwrap_or(s.len());
        match c {
            '}' => break,
            '#' => {
                let end = 1 + name(&rest[1..], "_:.-");
                b.id = rest[1..end].to_string();
                rest = &rest[end..];
            }
            '.' => {
                let end = 1 + name(&rest[1..], "_-");
                if class.is_empty() {
                    class = rest[1..end].to_string();
                }
                rest = &rest[end..];
            }
            _ => {
                let end = name(rest, "_-");
                if end == 0 || !rest[end..].starts_with('=') {
                    rest = &rest[end.max(c.len_utf8())..];
                    continue;
                }
                let (key, after) = (&rest[..end], &rest[end + 1..]);
                let (v, used) = value(after);
                b.attrs.insert(key.to_string(), v);
                rest = &after[used..];
            }
        }
    }
    (class == "mermarch").then_some(b)
}

/// A value with or without quotes, and how much of the text it took.
fn value(s: &str) -> (String, usize) {
    let Some(quoted) = s.strip_prefix('"') else {
        let end = s.find(|c: char| c.is_whitespace() || c == '}').unwrap_or(s.len());
        return (s[..end].to_string(), end);
    };
    let mut out = String::new();
    let mut chars = quoted.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return (out, i + 2),
            '\\' => match chars.next() {
                Some((_, c @ ('"' | '\\'))) => out.push(c),
                Some((_, c)) => out.extend(['\\', c]),
                None => break,
            },
            c => out.push(c),
        }
    }
    (out, s.len())
}

/// Finds every mermarch block. Those inside other code blocks don't count.
pub fn read(source: &str) -> Result<Document<'_>, Unclosed> {
    let mut lines = Vec::new();
    let mut at = 0;
    for l in source.split_inclusive('\n') {
        lines.push((at, l));
        at += l.len();
    }
    let (mut blocks, mut text, mut from, mut i) = (Vec::new(), Vec::new(), 0, 0);
    while i < lines.len() {
        let (start, line) = lines[i];
        i += 1;
        let Some((indent, marks, about)) = fence(line.trim_end_matches(['\r', '\n'])) else { continue };
        let first = i;
        while i < lines.len() && !closes(lines[i].1, marks) {
            i += 1;
        }
        let closed = i < lines.len();
        let last = i;
        i += 1;
        let Some(mut b) = info(about) else { continue };
        if !closed {
            return Err(Unclosed(first));
        }
        b.line = first + 1;
        let pad = " ".repeat(indent);
        b.source = lines[first..last].iter().map(|l| l.1.strip_prefix(&pad).unwrap_or(l.1)).collect();
        blocks.push(b);
        text.push(&source[from..start]);
        // The line ending after the block stays.
        let (end, l) = lines[last];
        from = end + l.strip_suffix('\n').unwrap_or(l).len();
    }
    text.push(&source[from..]);
    Ok(Document { blocks, text })
}

/// Calls `f` for each block, in order, and puts what it gives in the block's
/// place. Stops at the first fault.
pub fn replace<E: From<Unclosed>>(source: &str, mut f: impl FnMut(&Block) -> Result<String, E>) -> Result<String, E> {
    let d = read(source)?;
    let answers = d.blocks.iter().map(&mut f).collect::<Result<Vec<_>, E>>()?;
    Ok(d.fill(&answers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mermarch_changes() {
        let src = "a\r\n\n````md\n```mermarch\nnot drawn\n```\n````\n\n~~~mermarch {caption=\"C [x]\" #f1}\nq -> r\n~~~\nend";
        let mut seen = vec![];
        let out = replace::<Unclosed>(src, |b| {
            seen.push(b.clone());
            Ok("DRAWN\n".into())
        });
        assert_eq!(out.unwrap(), "a\r\n\n````md\n```mermarch\nnot drawn\n```\n````\n\nDRAWN\nend");
        let want = Block { line: 10, source: "q -> r\n".into(), id: "f1".into(), attrs: [("caption".to_string(), "C [x]".to_string())].into() };
        assert_eq!(seen, [want]);
    }

    #[test]
    fn ways_to_open_a_block() {
        for (src, ours) in [
            ("```mermarch\n```", true),
            ("``` {.mermarch #a}\n```", true),
            ("   ```mermarch\n   x\n   ```", true),
            ("```mermarch title\n```", true),
            ("    ```mermarch\n    ```", false),
            ("```mermarchy\n```", false),
            ("```{.python .mermarch}\n```", false),
            ("```mermarch``` inline", false),
            ("``mermarch\n``", false),
        ] {
            assert_eq!(read(src).unwrap().blocks.len(), usize::from(ours), "{src}");
        }
        assert_eq!(read("   ```mermarch\n   x\n     y\n   ```").unwrap().blocks[0].source, "x\n  y\n");
    }

    #[test]
    fn values() {
        let d = read("```mermarch {#fig:a-1.b caption=\"Say \\\"hi\\\" \\\\ \\x {y}\" width=50% height=600}\n```").unwrap();
        let b = &d.blocks[0];
        assert_eq!((b.id.as_str(), b.attr("width"), b.attr("height")), ("fig:a-1.b", Some("50%"), Some("600")));
        assert_eq!(b.attr("caption"), Some("Say \"hi\" \\ \\x {y}"));
        for odd in ["{", "{=", "{a=", "{a=\"", "{a=\"\\", "{é=ü ñ}", "{.}", "{#}"] {
            let _ = read(&format!("```mermarch {odd}\n```"));
        }
    }

    #[test]
    fn a_block_with_no_end() {
        assert_eq!(read("a\n```mermarch\nb\n"), Err(Unclosed(2)));
        assert!(read("a\n```python\nb\n").is_ok(), "other languages aren't ours to judge");
    }

    #[test]
    fn a_longer_fence_closes_and_a_shorter_does_not() {
        assert_eq!(read("````mermarch\na\n```\nb\n`````\n").unwrap().blocks[0].source, "a\n```\nb\n");
    }
}
