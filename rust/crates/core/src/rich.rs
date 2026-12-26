//! Text that may hold bold, italics, code, raised letters and reference marks.

use crate::syntax::math_end;
use serde::{Serialize, Serializer};

/// A stretch of text in one style.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Run {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub code: bool,
    /// 1 for raised, -1 for lowered.
    #[serde(skip_serializing_if = "level")]
    pub raise: i8,
    /// The key of a cited reference. `text` is its letter once settled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cite: Option<String>,
}

fn level(r: &i8) -> bool {
    *r == 0
}

/// Reads as its plain words wherever a `&str` will do. `runs` is empty when
/// the text has no styling, which is nearly always. A `\n` is a line break.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rich {
    pub plain: String,
    pub runs: Vec<Run>,
}

impl Rich {
    /// Two texts as one, each keeping its styling.
    pub fn then(self, between: &str, next: Rich) -> Rich {
        if self.is_empty() || next.is_empty() {
            return if self.is_empty() { next } else { self };
        }
        let runs = |r: Rich| if r.runs.is_empty() { vec![Run { text: r.plain, ..Run::default() }] } else { r.runs };
        let plain = format!("{}{between}{}", self.plain, next.plain);
        if self.runs.is_empty() && next.runs.is_empty() {
            return plain.into();
        }
        let mut all = runs(self);
        all.push(Run { text: between.into(), ..Run::default() });
        all.extend(runs(next));
        Rich { plain, runs: all }
    }
}

impl std::ops::Deref for Rich {
    type Target = str;
    fn deref(&self) -> &str {
        &self.plain
    }
}
impl std::fmt::Display for Rich {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.plain)
    }
}
impl From<String> for Rich {
    fn from(plain: String) -> Self {
        Self { plain, runs: Vec::new() }
    }
}
impl From<&str> for Rich {
    fn from(s: &str) -> Self {
        s.to_string().into()
    }
}
impl Serialize for Rich {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.plain)
    }
}

/// Reads the Markdown that makes sense on a card: `**bold**`, `*italic*`,
/// `` `code` ``, `$maths$`, `<br>` and `[^reference]`. A backslash keeps a sign
/// as it is. Underscores are left alone, because resource names are full of
/// them. `marks` is false where a reference can't be cited.
pub fn read(s: String, marks: bool) -> Result<Rich, String> {
    if !s.contains(['*', '`', '$', '<', '\\', '[']) {
        return Ok(s.into());
    }
    let rs: Vec<char> = s.chars().collect();
    let mut out = Text::default();
    Reader { shut: [false, false, !marks] }.run(&rs, &Run::default(), 0, &mut out)?;
    Ok(out.rich())
}

/// Runs being built. Neighbours in one style join up.
#[derive(Default)]
struct Text(Vec<Run>);

impl Text {
    fn push(&mut self, c: char, style: &Run) {
        match self.0.last_mut() {
            Some(l) if same(l, style) => l.text.push(c),
            _ => self.0.push(Run { text: c.into(), ..style.clone() }),
        }
    }
    fn add(&mut self, s: &str, style: &Run) {
        s.chars().for_each(|c| self.push(c, style));
    }
    fn join(&mut self, runs: Vec<Run>) {
        for r in runs {
            match self.0.last_mut() {
                Some(l) if same(l, &r) => l.text += &r.text,
                _ => self.0.push(r),
            }
        }
    }
    /// Drops spaces from the end, so a break or a mark sits against its word.
    fn trim(&mut self) {
        while let Some(l) = self.0.last_mut().filter(|l| l.cite.is_none()) {
            l.text.truncate(l.text.trim_end_matches(' ').len());
            if !l.text.is_empty() {
                return;
            }
            self.0.pop();
        }
    }
    fn rich(self) -> Rich {
        if self.0.iter().all(|r| same(r, &Run::default())) {
            return self.0.into_iter().map(|r| r.text).collect::<String>().into();
        }
        Rich { plain: plain(&self.0), runs: self.0 }
    }
}

fn same(a: &Run, b: &Run) -> bool {
    (a.bold, a.italic, a.code, a.raise) == (b.bold, b.italic, b.code, b.raise) && a.cite.is_none() && b.cite.is_none()
}

/// The words alone, for search and formats without styling. Raised text of
/// more than one character gets brackets. Reference marks are left out.
fn plain(runs: &[Run]) -> String {
    let mut out = String::new();
    let runs: Vec<&Run> = runs.iter().filter(|r| r.cite.is_none()).collect();
    for part in runs.chunk_by(|a, b| a.raise == b.raise) {
        let text: String = part.iter().map(|r| r.text.as_str()).collect();
        let sign = match part[0].raise {
            0 => {
                out += &text;
                continue;
            }
            1.. => '^',
            _ => '_',
        };
        out.push(sign);
        out += &if text.chars().nth(1).is_some() { format!("({text})") } else { text };
    }
    let lines: Vec<String> = out.split('\n').map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    lines.join("\n")
}

/// Styles inside styles. Past this, a star is just a star.
const DEEPEST: usize = 8;

/// `shut` remembers which signs have no partner further on, so a long line of
/// them isn't searched again for each one. In order: `*`, `**` and `]`.
struct Reader {
    shut: [bool; 3],
}

impl Reader {
    fn run(&mut self, rs: &[char], style: &Run, depth: usize, out: &mut Text) -> Result<(), String> {
        let at = |i: usize| rs.get(i).copied().unwrap_or(' ');
        let mut code_shut = false;
        let mut i = 0;
        while i < rs.len() {
            let c = rs[i];
            match c {
                '\\' if "*`$<[".contains(at(i + 1)) => {
                    i += 1;
                    out.push(at(i), style);
                }
                '`' => {
                    let end = if code_shut { None } else { rs[i + 1..].iter().position(|c| *c == '`') };
                    code_shut |= end.is_none();
                    match end {
                        Some(n @ 1..) => {
                            let text: String = rs[i + 1..=i + n].iter().collect();
                            out.add(&text, &Run { code: true, ..style.clone() });
                            i += n + 1;
                        }
                        _ => out.push(c, style),
                    }
                }
                '$' => match math_end(rs, i) {
                    Some(end) => {
                        let src: String = rs[i + 1..end].iter().collect();
                        let runs = maths(&src)?;
                        out.join(runs.into_iter().map(|r| Run { bold: r.bold || style.bold, italic: r.italic || style.italic, ..r }).collect());
                        i = end;
                    }
                    None => out.push(c, style),
                },
                '*' => {
                    let wide = if at(i + 1) == '*' { 2 } else { 1 };
                    let opens = !at(i + wide).is_whitespace() && (wide == 2 || i == 0 || !rs[i - 1].is_alphanumeric()) && depth < DEEPEST;
                    let end = if opens && !self.shut[wide - 1] { star_end(rs, i + wide, wide) } else { None };
                    if opens && end.is_none() {
                        self.shut[wide - 1] = true;
                    }
                    match end {
                        Some(end) => {
                            let inner = Run { bold: style.bold || wide == 2, italic: style.italic || wide == 1, ..style.clone() };
                            Reader { shut: [false, false, self.shut[2]] }.run(&rs[i + wide..end], &inner, depth + 1, out)?;
                            i = end + wide - 1;
                        }
                        None => {
                            out.add(&"**"[..wide], style);
                            i += wide - 1;
                        }
                    }
                }
                '[' if at(i + 1) == '^' => {
                    let end = if self.shut[2] { None } else { rs[i + 2..].iter().position(|c| *c == ']') };
                    self.shut[2] |= end.is_none();
                    match end {
                        Some(n @ 1..) => {
                            out.trim();
                            out.0.push(Run { cite: Some(rs[i + 2..i + 2 + n].iter().collect()), ..Run::default() });
                            i += n + 2;
                        }
                        _ => out.push(c, style),
                    }
                }
                '<' => {
                    let tag: String = rs[i..].iter().take(6).collect::<String>().to_ascii_lowercase();
                    match ["<br>", "<br/>", "<br />"].iter().find(|t| tag.starts_with(**t)) {
                        Some(t) => {
                            out.trim();
                            out.push('\n', style);
                            i += t.len();
                            while at(i) == ' ' && i < rs.len() {
                                i += 1;
                            }
                            continue;
                        }
                        None => out.push(c, style),
                    }
                }
                _ => out.push(c, style),
            }
            i += 1;
        }
        Ok(())
    }
}

/// Finds the stars that close a style opened just before `from`.
fn star_end(rs: &[char], from: usize, wide: usize) -> Option<usize> {
    let mut i = from + 1;
    while i < rs.len() {
        let n = rs[i..].iter().take_while(|c| **c == '*').count();
        if n >= wide && (n == wide || n == 3) && !rs[i - 1].is_whitespace() {
            return Some(i + n - wide);
        }
        i += n.max(1);
    }
    None
}

/// The LaTeX signs the bundled font can draw.
const SIGNS: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("upsilon", "υ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("int", "∫"),
    ("partial", "∂"),
    ("infty", "∞"),
    ("ldots", "…"),
    ("dots", "…"),
    ("cdots", "…"),
    ("prime", "′"),
    ("%", "%"),
    ("$", "$"),
    ("_", "_"),
    ("&", "&"),
    ("#", "#"),
    ("{", "{"),
    ("}", "}"),
    (",", " "),
    (";", " "),
    (":", " "),
    (" ", " "),
    ("quad", " "),
    ("!", ""),
    ("left", ""),
    ("right", ""),
    ("log", "log"),
    ("ln", "ln"),
    ("exp", "exp"),
    ("min", "min"),
    ("max", "max"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
];

/// These get a space on each side.
const JOINS: &[(&str, &str)] = &[
    ("le", "≤"),
    ("leq", "≤"),
    ("ge", "≥"),
    ("geq", "≥"),
    ("ne", "≠"),
    ("neq", "≠"),
    ("approx", "≈"),
    ("times", "×"),
    ("pm", "±"),
    ("cdot", "·"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("leftarrow", "←"),
];

fn sign(list: &'static [(&str, &str)], name: &str) -> Option<&'static str> {
    list.iter().find(|s| s.0 == name).map(|s| s.1)
}

fn upright(s: &str) -> Vec<Run> {
    vec![Run { text: s.into(), ..Run::default() }]
}
fn slanted(s: &str) -> Vec<Run> {
    vec![Run { text: s.into(), italic: true, ..Run::default() }]
}

/// Turns one line of LaTeX into runs. Fractions become a/b. Anything it can't
/// draw is an error, so a formula is never quietly wrong.
fn maths(src: &str) -> Result<Vec<Run>, String> {
    let mut t = Tex { rs: src.chars().collect(), i: 0, depth: 0 };
    let runs = t.list(false, false).map_err(|why| {
        let short: String = src.chars().take(60).collect();
        let dots = if short.len() < src.len() { "..." } else { "" };
        format!("can't draw `${short}{dots}$` in a label: {why}")
    })?;
    // One space at most between parts, and none at the ends.
    let mut out = Text::default();
    let mut gap = true;
    for r in &runs {
        for c in r.text.chars() {
            if !(c == ' ' && gap) {
                out.push(c, r);
            }
            gap = c == ' ';
        }
    }
    out.trim();
    Ok(out.0)
}

struct Tex {
    rs: Vec<char>,
    i: usize,
    depth: usize,
}

type Tx = Result<Vec<Run>, String>;

impl Tex {
    fn here(&self) -> Option<char> {
        self.rs.get(self.i).copied()
    }

    fn list(&mut self, inside: bool, script: bool) -> Tx {
        if self.depth > 20 {
            return Err("it's nested too deeply".into());
        }
        self.depth += 1;
        let mut out = Text::default();
        loop {
            match self.here() {
                None if inside => return Err("a { is never closed".into()),
                Some('}') if !inside => return Err("there's an extra }".into()),
                None => break,
                Some('}') => {
                    self.i += 1;
                    break;
                }
                _ => {}
            }
            let start = self.i;
            let mut a = self.atom(script)?;
            let head: String = self.rs[start..].iter().take(6).collect();
            // 1/n beside anything else needs brackets to keep its meaning.
            if ["\\frac", "\\dfrac", "\\tfrac"].iter().any(|f| head.starts_with(f)) && !(stands(&out.0) && self.ends()) {
                a.insert(0, upright("(").remove(0));
                a.extend(upright(")"));
            }
            // A sign at the start, or after another, belongs to its number.
            if let [one] = &mut a[..]
                && matches!(one.text.as_str(), " − " | " + ")
                && (script || stands(&out.0))
            {
                one.text = one.text.trim().into();
            }
            out.join(a);
        }
        self.depth -= 1;
        Ok(out.0)
    }

    /// Whether the next thing stands apart from what came before.
    fn ends(&self) -> bool {
        let rest: String = self.rs[self.i..].iter().skip_while(|c| **c == ' ').take(16).collect();
        rest.is_empty()
            || rest.starts_with(|c| "+-=<>),]|}".contains(c))
            || JOINS
                .iter()
                .filter(|j| !matches!(j.0, "times" | "cdot"))
                .any(|j| rest.strip_prefix('\\').and_then(|r| r.strip_prefix(j.0)).is_some_and(|after| !after.starts_with(char::is_alphabetic)))
    }

    fn group(&mut self, script: bool) -> Tx {
        while self.here() == Some(' ') {
            self.i += 1;
        }
        match self.here() {
            None => Err("something is missing at the end".into()),
            Some('{') => {
                self.i += 1;
                self.list(true, script)
            }
            Some('}') => Err("something is missing before a }".into()),
            _ if self.depth > 20 => Err("it's nested too deeply".into()),
            _ => {
                self.depth += 1;
                let a = self.atom(script);
                self.depth -= 1;
                a
            }
        }
    }

    fn atom(&mut self, script: bool) -> Tx {
        let Some(c) = self.here() else { return Ok(vec![]) };
        self.i += 1;
        Ok(match c {
            ' ' => vec![],
            '{' => return self.list(true, script),
            '^' | '_' if script => return Err("raised or lowered text can't go inside more of it".into()),
            '^' | '_' => {
                let mut runs = self.group(true)?;
                for r in &mut runs {
                    r.text.retain(|c| c != ' ');
                    r.raise = if c == '^' { 1 } else { -1 };
                }
                runs.retain(|r| !r.text.is_empty());
                runs
            }
            '-' if script => upright("−"),
            '-' => upright(" − "),
            '+' | '=' | '<' | '>' if !script => upright(&format!(" {c} ")),
            '\'' => upright("′"),
            ',' => upright(", "),
            '&' | '~' => upright(" "),
            '\\' => return self.command(script),
            c if c.is_alphabetic() => slanted(&c.to_string()),
            c => upright(&c.to_string()),
        })
    }

    fn command(&mut self, script: bool) -> Tx {
        let from = self.i;
        while self.here().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        if self.i == from && self.i < self.rs.len() {
            self.i += 1;
        }
        let name: String = self.rs[from..self.i].iter().collect();
        if let Some(s) = sign(JOINS, &name) {
            return Ok(upright(&if script { s.to_string() } else { format!(" {s} ") }));
        }
        if let Some(s) = sign(SIGNS, &name) {
            let one = s.chars().next().filter(|_| s.chars().count() == 1);
            return Ok(match one {
                Some('α'..='ω') => slanted(s),
                None if !s.is_empty() && self.here() == Some(' ') => upright(&format!("{s} ")), // log x
                _ => upright(s),
            });
        }
        match name.as_str() {
            "text" | "mathrm" | "operatorname" | "mathbf" | "textbf" | "mathit" => {
                if self.here() != Some('{') {
                    return Err(format!("\\{name} needs {{...}}"));
                }
                let Some(n) = self.rs[self.i..].iter().position(|c| *c == '}') else { return Err("a { is never closed".into()) };
                let text = self.rs[self.i + 1..self.i + n].iter().filter(|c| **c != '\\').collect();
                self.i += n + 1;
                Ok(vec![Run { text, bold: name.ends_with("bf"), italic: name == "mathit", ..Run::default() }])
            }
            "frac" | "dfrac" | "tfrac" => {
                let (a, b) = (self.group(script)?, self.group(script)?);
                let mut out = bracket(a, " ");
                out.extend(upright("/"));
                out.extend(bracket(b, " ·/×"));
                Ok(out)
            }
            "sqrt" if self.here() == Some('[') => Err("only square roots work".into()),
            "sqrt" => {
                let a = tidy(self.group(script)?);
                let one = a.len() == 1 && a[0].text.chars().count() == 1;
                let mut out = upright(if one { "√" } else { "√(" });
                out.extend(a);
                if !one {
                    out.extend(upright(")"));
                }
                Ok(out)
            }
            _ => Err(format!("\\{name} isn't supported. Put bigger formulas in the text around the diagram")),
        }
    }
}

/// Whether what follows starts afresh, after nothing, a space or a bracket.
fn stands(before: &[Run]) -> bool {
    before.last().is_none_or(|r| r.text.ends_with([' ', '(', '[']))
}

fn tidy(runs: Vec<Run>) -> Vec<Run> {
    let mut t = Text::default();
    for (i, mut r) in runs.into_iter().enumerate() {
        if i == 0 {
            r.text = r.text.trim_start().into();
        }
        if !r.text.is_empty() {
            t.join(vec![r]);
        }
    }
    t.trim();
    t.0
}

/// Keeps a fraction's meaning once it's on one line.
fn bracket(runs: Vec<Run>, when: &str) -> Vec<Run> {
    let mut runs = tidy(runs);
    let letters = runs.iter().filter(|r| r.raise == 0).flat_map(|r| r.text.chars()).filter(|c| c.is_alphabetic()).count();
    let text = plain(&runs);
    let word = runs.len() == 1 && !runs[0].italic && text.chars().all(char::is_alphanumeric);
    if text.contains(|c| when.contains(c)) || (letters > 1 && !word) {
        runs.insert(0, upright("(").remove(0));
        runs.extend(upright(")"));
    }
    runs
}
