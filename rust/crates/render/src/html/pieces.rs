//! Drawings cut into parts that repeat. A page holds each part once, and a view
//! is a list of parts with positions.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write;

/// Positions go to the page in tenths of a pixel. Rounding down keeps a point
/// and its neighbour the same distance apart wherever they are.
pub fn tenths(v: f64) -> i64 {
    (v * 10.0 + 0.5).floor() as i64
}

/// Numbers as text, one to three characters for most. Each is a step from the
/// one `row` places before it, or as it is when `row` is 0. The characters are
/// `#` to `~` without `<` and `\\`, so JSON and HTML need no escapes.
pub fn numbers(list: impl IntoIterator<Item = i64>, row: usize) -> String {
    let (mut out, mut last) = (String::new(), vec![0; row]);
    for (i, n) in list.into_iter().enumerate() {
        let step = if row > 0 { n - std::mem::replace(&mut last[i % row], n) } else { n };
        // Signs go in the lowest bit.
        let mut v = if step < 0 { (step.unsigned_abs() - 1) * 2 + 1 } else { step as u64 * 2 };
        loop {
            let more = v >= 45;
            let mut c = (v % 45) as u8 + if more { 45 } else { 0 } + b'#';
            c += u8::from(c >= b'<');
            c += u8::from(c >= b'\\');
            out.push(c as char);
            if !more {
                break;
            }
            v /= 45;
        }
    }
    out
}

/// The outermost `<g>` elements of a drawing, with their class.
pub fn groups(svg: &str) -> Vec<(&str, &str)> {
    let (mut out, mut deep, mut start) = (Vec::new(), 0, 0);
    let mut at = 0;
    while let Some(i) = svg[at..].find('<').map(|i| at + i) {
        let end = svg[i..].find('>').map_or(svg.len(), |e| i + e + 1);
        let tag = &svg[i..end];
        if tag == "</g>" {
            deep -= 1;
            if deep == 0 {
                out.push((attr(&svg[start..], "class").unwrap_or(""), &svg[start..end]));
            }
        } else if (tag.starts_with("<g ") || tag == "<g>") && !tag.ends_with("/>") {
            if deep == 0 {
                start = i;
            }
            deep += 1;
        }
        at = end;
    }
    out
}

/// An attribute of the first element.
pub fn attr<'a>(item: &'a str, name: &str) -> Option<&'a str> {
    let (a, b) = place(item, name)?;
    Some(&item[a + name.len() + 3..b - 1])
}

/// Where ` name="value"` is in the first element.
fn place(item: &str, name: &str) -> Option<(usize, usize)> {
    let head = &item[..item.find('>')?];
    let from = head.find(&format!(" {name}=\""))?;
    let value = from + name.len() + 3;
    Some((from, value + head[value..].find('"')? + 1))
}

pub fn without(item: &str, names: &[&str]) -> String {
    let mut out = item.to_string();
    for n in names {
        if let Some((a, b)) = place(&out, n) {
            out.replace_range(a..b, "");
        }
    }
    out
}

/// Takes the lines out of a drawing. `~` marks where each one was.
pub fn lines(item: &str) -> (String, Vec<&str>) {
    let (mut rest, mut style, mut found) = (item, String::new(), Vec::new());
    while let Some(i) = rest.find(" d=\"").map(|i| i + 4) {
        let Some(end) = rest[i..].find('"').map(|e| i + e) else { break };
        style += &rest[..i];
        style.push('~');
        found.push(&rest[i..end]);
        rest = &rest[end..];
    }
    (style + rest, found)
}

/// Strings and parts, each held once. The maps are only for looking up, and
/// numbers go out in the order things were first seen.
#[derive(Default)]
pub struct Store {
    pub strings: Vec<String>,
    pub parts: Vec<Vec<usize>>,
    by_text: HashMap<String, usize>,
    by_part: HashMap<String, usize>,
}

impl Store {
    pub fn string(&mut self, s: &str) -> usize {
        if let Some(&i) = self.by_text.get(s) {
            return i;
        }
        self.strings.push(s.to_string());
        self.by_text.insert(s.to_string(), self.strings.len() - 1);
        self.strings.len() - 1
    }

    pub fn part(&mut self, svg: &str) -> usize {
        if let Some(&i) = self.by_part.get(svg) {
            return i;
        }
        let bits = split(svg).into_iter().map(|b| self.string(&quotes(b))).collect();
        self.parts.push(bits);
        self.by_part.insert(svg.to_string(), self.parts.len() - 1);
        self.parts.len() - 1
    }
}

/// JSON writes `"` as two characters, and markup can use either kind.
pub fn quotes(s: &str) -> Cow<'_, str> {
    if s.contains('\'') { s.into() } else { s.replace('"', "'").into() }
}

/// Cuts at each element and stretch of text, so cards that differ in a word
/// share the rest. A closing tag stays with what comes before it, or with the
/// next element when it follows text. Embedded pictures stand alone.
fn split(svg: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut from, mut at, mut closing) = (0, 0, true);
    let mut cut = |from: &mut usize, to: usize| {
        if *from < to && &svg[*from..to] != "\n" {
            out.push(&svg[*from..to]);
        }
        *from = to;
    };
    while at < svg.len() {
        let rest = &svg[at..];
        if rest.starts_with('<') {
            let end = at + rest.find('>').map_or(rest.len(), |e| e + 1);
            if !rest.starts_with("</") {
                if !closing {
                    cut(&mut from, at);
                }
                closing = false;
            }
            if let Some(i) = svg[at..end].find("=\"data:").map(|i| at + i + 2) {
                cut(&mut from, i);
                let stop = svg[i..end].find('"').map_or(end, |e| i + e);
                cut(&mut from, stop);
            }
            at = end;
        } else {
            let end = at + rest.find('<').unwrap_or(rest.len());
            if &svg[at..end] != "\n" {
                cut(&mut from, at);
                cut(&mut from, end);
                closing = true;
            }
            at = end;
        }
    }
    cut(&mut from, svg.len());
    out
}

/// Rewrites a line as steps in tenths of a pixel. Corners of the usual size
/// are one letter, A to H, and a hop over other lines is `P`, or `N` going
/// left, with a number that says which kinds of line it crosses. The page
/// leaves a hop out when those are hidden. Anything unfamiliar is kept whole,
/// after a `!`.
pub fn shorten(d: &str, crossed: &dyn Fn(f64, f64, f64) -> u8) -> String {
    steps(d, crossed).unwrap_or_else(|| format!("!{d}"))
}

/// The page has the same list.
const CORNERS: [[i64; 4]; 8] = [[60, 0, 60, 60], [60, 0, 60, -60], [-60, 0, -60, 60], [-60, 0, -60, -60], [0, 60, 60, 60], [0, 60, -60, 60], [0, -60, 60, -60], [0, -60, -60, -60]];

type Step = (char, Vec<f64>);

fn read(d: &str) -> Option<Vec<Step>> {
    let mut out: Vec<Step> = Vec::new();
    let mut rest = d.trim();
    while let Some(c) = rest.chars().next() {
        let need = match c {
            'M' | 'L' => 2,
            'Q' => 4,
            'A' => 7,
            _ => return None,
        };
        rest = &rest[1..];
        let end = rest.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let n: Vec<f64> = rest[..end].split([' ', ',']).filter(|s| !s.is_empty()).map(str::parse).collect::<Result<_, _>>().ok()?;
        if n.len() != need || n.iter().any(|v| !v.is_finite() || v.abs() > 1e9) {
            return None;
        }
        out.push((c, n));
        rest = &rest[end..];
    }
    Some(out)
}

fn steps(d: &str, crossed: &dyn Fn(f64, f64, f64) -> u8) -> Option<String> {
    let all = read(d)?;
    let mut out = String::new();
    let (mut x, mut y) = (0, 0);
    let mut i = 0;
    let line = |out: &mut String, dx: i64, dy: i64| {
        let _ = match (dx, dy) {
            (0, 0) => Ok(()),
            (_, 0) => write!(out, "h{dx}"),
            (0, _) => write!(out, "v{dy}"),
            _ => write!(out, "l{dx},{dy}"),
        };
    };
    while let Some((c, n)) = all.get(i) {
        let (ex, ey) = (tenths(n[n.len() - 2]), tenths(n[n.len() - 1]));
        i += 1;
        match c {
            'M' => {
                let _ = write!(out, "m{},{}", ex - x, ey - y);
            }
            'L' => line(&mut out, ex - x, ey - y),
            'Q' => {
                let q = [tenths(n[0]) - x, tenths(n[1]) - y, ex - x, ey - y];
                match CORNERS.iter().position(|c| *c == q) {
                    Some(k) => out.push(char::from(b'A' + k as u8)),
                    None => {
                        let _ = write!(out, "q{},{},{},{}", q[0], q[1], q[2], q[3]);
                    }
                }
            }
            'A' => {
                // Up, across, and down again is a hop.
                if let (Some(('L', across)), Some(('A', down))) = (all.get(i), all.get(i + 1))
                    && n[0] == 5.0
                    && (ex - x).abs() == 50
                    && ey - y == -50
                    && tenths(across[1]) == ey
                    && tenths(down[6]) == y
                    && tenths(down[5]) - tenths(across[0]) == ex - x
                {
                    let (left, long) = (ex < x, (tenths(across[0]) - ex).abs());
                    let over = crossed(n[5].min(across[0]), n[5].max(across[0]), n[6] + 5.0);
                    let _ = write!(out, "{}{over}", if left { 'N' } else { 'P' });
                    if long > 0 {
                        let _ = write!(out, ",{long}");
                    }
                    x = tenths(down[5]);
                    i += 2;
                    continue;
                }
                let _ = write!(out, "a{},{},{},{},{},{},{}", tenths(n[0]), tenths(n[1]), n[2], n[3], n[4], ex - x, ey - y);
            }
            _ => return None,
        }
        (x, y) = (ex, ey);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_join_back_into_the_drawing() {
        let svg = "<g class=\"el\">\n<rect x=\"1\"/>\n<image href=\"data:image/svg+xml;base64,AAAA\"/>\n<g><path d=\"M0 0\"/></g>\n<text x=\"4\">A &amp; b</text>\n<text x=\"5\"><tspan>c</tspan></text>\n</g>";
        let mut s = Store::default();
        let p = s.part(svg);
        assert_eq!(s.part(svg), p);
        let back: String = s.parts[p].iter().map(|&i| s.strings[i].as_str()).collect();
        assert_eq!(back.replace(['\n', '\''], ""), svg.replace(['\n', '"'], ""));
        assert!(s.strings.iter().any(|x| x == "A &amp; b") && s.strings.iter().any(|x| x == "data:image/svg+xml;base64,AAAA"));
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!(numbers([0, 1, -1, 22, 23], 0), "#%$PR$");
        assert_eq!(numbers([5, 100, 6, 90], 2), numbers([5, 100, 1, -10], 0));
        let all = numbers(-3000..3000, 0);
        assert!(!all.contains(['<', '\\', '"', ' ']) && all.is_ascii());
    }

    #[test]
    fn groups_are_the_outer_ones() {
        let svg = "<rect/><g class=\"el\" data-id=\"a\"><g x=\"1\"></g></g>\n<g class=\"ln tag\"></g>";
        let g = groups(svg);
        assert_eq!(g.iter().map(|g| g.0).collect::<Vec<_>>(), ["el", "ln tag"]);
        assert_eq!((attr(g[0].1, "data-id"), attr(g[0].1, "x")), (Some("a"), None));
        assert_eq!(without(g[0].1, &["data-id", "nope"]), "<g class=\"el\"><g x=\"1\"></g></g>");
    }

    #[test]
    fn lines_become_short_steps() {
        let over = |a: f64, b: f64, y: f64| if (a, b, y) == (150.0, 150.0, 20.0) { 5 } else { 2 };
        assert_eq!(shorten("M10 20L145 20A5 5 0 0 1 150 15L150 15A5 5 0 0 1 155 20L194 20Q200 20 200 26L200 90.25", &over), "m100,200h1350P5h390Av643");
        assert_eq!(shorten("M100 20L85 20A5 5 0 0 0 80 15L60 15A5 5 0 0 0 55 20", &over), "m1000,200h-150N2,200");
        assert_eq!(shorten("M0 0Q5 5 10 0", &over), "m0,0q50,50,100,0");
        assert_eq!(shorten("M0 0C1 1 2 2 3 3", &over), "!M0 0C1 1 2 2 3 3");
        assert_eq!(lines("<path d=\"M1 1\"/><path d=\"M2 2\" x=\"1\"/>"), ("<path d=\"~\"/><path d=\"~\" x=\"1\"/>".into(), vec!["M1 1", "M2 2"]));
    }
}
