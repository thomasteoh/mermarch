//! Source as words, signs, comments and line ends, each with its own text.
//! Core's tree leaves out comments and spacing, which `fmt` and the language
//! server need. This knows as little of the grammar as it can, so new
//! statements work without a change here.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Word,
    /// With its quotes.
    Text,
    Sign,
    Comment,
    Line,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    /// From 1, and in characters, like core's spans.
    pub line: u32,
    pub col: u32,
    /// Whether space came before it on its line.
    pub gap: bool,
}

impl Token<'_> {
    pub fn is(&self, sign: &str) -> bool {
        self.kind == Kind::Sign && self.text == sign
    }
    pub fn len(&self) -> u32 {
        self.text.chars().count() as u32
    }
    /// A name as it's written in a path, without quotes.
    pub fn name(&self) -> Option<String> {
        match self.kind {
            Kind::Word => Some(self.text.into()),
            Kind::Text => Some(inside(self.text).replace("\\\"", "\"").replace("\\\\", "\\")),
            _ => None,
        }
    }
    pub fn closed(&self) -> bool {
        self.kind != Kind::Text || inside(self.text).len() + 2 == self.text.len()
    }
}

fn inside(quoted: &str) -> &str {
    let s = quoted.strip_prefix('"').unwrap_or(quoted);
    let Some(body) = s.strip_suffix('"') else { return s };
    // An odd number of backslashes means the last quote is part of the text.
    let slashes = body.len() - body.trim_end_matches('\\').len();
    if slashes % 2 == 0 { body } else { s }
}

/// Longest first. A sign that isn't here stands alone as one character.
const SIGNS: &[&str] = &["<->", "]->", "<-[", "<-", "->", "--", "-[", "==", "!=", "<=", ">="];

pub fn tokens(src: &str) -> Vec<Token<'_>> {
    let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
    let mut out: Vec<Token> = Vec::new();
    // `]->` ends a relation, but in `web[e]->db` it's a bracket and an arrow.
    let mut open: Vec<&str> = Vec::new();
    let (mut i, mut line, mut col, mut gap) = (0, 1, 1, false);
    let word = mermarch_core::syntax::word_char;
    while let Some(c) = src[i..].chars().next() {
        let rest = &src[i..];
        let (kind, len) = match c {
            '\n' => (Kind::Line, 1),
            '\r' if !rest.starts_with("\r\n") => (Kind::Line, 1),
            ';' => (Kind::End, 1),
            c if c.is_whitespace() => {
                (i, col, gap) = (i + c.len_utf8(), col + 1, true);
                continue;
            }
            '#' => (Kind::Comment, upto(rest)),
            '/' if rest.starts_with("//") => (Kind::Comment, upto(rest)),
            '"' => (Kind::Text, text(rest)),
            c if word(c) => {
                let mut end = 0;
                let mut it = rest.char_indices().peekable();
                while let Some((k, c)) = it.next() {
                    if !(word(c) || (c == '-' && it.peek().is_some_and(|n| word(n.1)))) {
                        break;
                    }
                    end = k + c.len_utf8();
                }
                (Kind::Word, end)
            }
            _ => {
                let mut sign = SIGNS.iter().find(|s| rest.starts_with(**s)).map_or(&rest[..c.len_utf8()], |s| *s);
                if sign == "]->" && open.last() == Some(&"[") {
                    sign = "]";
                }
                match sign {
                    "[" | "-[" | "<-[" => open.push(if sign == "[" { "[" } else { "-[" }),
                    "]" | "]->" => drop(open.pop()),
                    _ => {}
                }
                (Kind::Sign, sign.len())
            }
        };
        let text = &rest[..len];
        let text = if kind == Kind::Comment { text.trim_end() } else { text };
        out.push(Token { kind, text, line, col, gap });
        i += len;
        col += rest[..len].chars().count() as u32;
        gap = false;
        if kind == Kind::Line {
            (line, col) = (line + 1, 1);
            open.clear();
        }
    }
    out
}

fn upto(s: &str) -> usize {
    s.char_indices().find(|(i, _)| ends_line(s, *i)).map_or(s.len(), |c| c.0)
}

/// Whether a line ends here. Old Macs use a return with nothing after it.
fn ends_line(s: &str, i: usize) -> bool {
    s[i..].starts_with('\n') || (s[i..].starts_with('\r') && !s[i..].starts_with("\r\n"))
}

/// Quoted text to its closing quote, or the end of the line without one.
fn text(s: &str) -> usize {
    let mut escaped = false;
    for (i, c) in s.char_indices().skip(1) {
        match c {
            '\n' | '\r' if ends_line(s, i) => return i,
            '"' if !escaped => return i + 1,
            _ => escaped = c == '\\' && !escaped,
        }
    }
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(s: &str) -> Vec<&str> {
        tokens(s).iter().map(|t| t.text).collect()
    }

    #[test]
    fn each_token_keeps_its_text() {
        assert_eq!(
            all("a-b -[data]-> c[e]->d \"x \\\" # y\" # note  \n1.5;"),
            ["a-b", "-[", "data", "]->", "c", "[", "e", "]", "->", "d", "\"x \\\" # y\"", "# note", "\n", "1", ".", "5", ";"]
        );
        assert_eq!(all("a--b<=c"), ["a", "--", "b", "<=", "c"]);
        let t = tokens("\u{FEFF}é \"a\\\\\" x\n  \"open\\\"");
        assert_eq!((t[2].col, t[2].line, t[2].gap), (9, 1, true));
        assert_eq!((t[1].name().unwrap().as_str(), t[1].closed(), t[4].closed()), ("a\\", true, false));
    }
}
