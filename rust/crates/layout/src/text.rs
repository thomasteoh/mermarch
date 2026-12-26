//! Measuring, wrapping and cutting text, with or without styled runs.

use crate::{Measure, Style};
use mermarch_core::{Rich, Run};
use std::borrow::Cow;

/// Same style, ignoring the words.
fn alike(a: &Run, b: &Run) -> bool {
    (a.bold, a.italic, a.code, a.raise, &a.cite) == (b.bold, b.italic, b.code, b.raise, &b.cite)
}

fn is_plain(r: &Run) -> bool {
    !(r.bold || r.italic || r.code || r.raise != 0 || r.cite.is_some())
}

fn restyled(r: &Run, text: &str) -> Run {
    Run { text: text.into(), ..r.clone() }
}

fn one(m: Measure, style: Style, r: &Run) -> f64 {
    if is_plain(r) { m.width(style, &r.text) } else { m.run(style, r) }
}

fn all(m: Measure, style: Style, runs: &[Run]) -> f64 {
    runs.iter().map(|r| one(m, style, r)).sum()
}

/// The same text on one line, with a space at each break.
pub fn flat(s: &Rich) -> Cow<'_, Rich> {
    if !s.plain.contains('\n') {
        return Cow::Borrowed(s);
    }
    let runs = s.runs.iter().map(|r| restyled(r, &r.text.replace('\n', " "))).collect();
    Cow::Owned(Rich { plain: s.plain.replace('\n', " "), runs })
}

/// How wide the text is on one line.
pub fn width(m: Measure, style: Style, s: &Rich) -> f64 {
    let s = &*flat(s);
    if s.runs.is_empty() { m.width(style, &s.plain) } else { all(m, style, &s.runs) }
}

fn push(line: &mut Vec<Run>, r: Run) {
    match line.last_mut() {
        Some(last) if alike(last, &r) => last.text.push_str(&r.text),
        _ if r.text.is_empty() => {}
        _ => line.push(r),
    }
}

/// The words of some runs. Raised and lowered text keeps a sign, so `m³` can't
/// be read as `m3`. Reference marks are left out.
fn words(runs: &[Run]) -> String {
    let mut out = String::new();
    let mut last = 0;
    for r in runs.iter().filter(|r| r.cite.is_none()) {
        if r.raise != 0 && r.raise != last {
            out.push(if r.raise > 0 { '^' } else { '_' });
        }
        last = r.raise;
        out.push_str(&r.text);
    }
    out
}

fn line(runs: Vec<Run>) -> Rich {
    if runs.iter().all(is_plain) {
        return runs.into_iter().map(|r| r.text).collect::<String>().into();
    }
    Rich { plain: words(&runs), runs }
}

enum Token {
    /// A word, with the space before it.
    Word(Run, Vec<Run>),
    Break,
}

fn tokens(s: &Rich) -> Vec<Token> {
    let whole = [Run { text: s.plain.clone(), ..Run::default() }];
    let runs = if s.runs.is_empty() { &whole[..] } else { &s.runs };
    let mut out = Vec::new();
    let mut word: Vec<Run> = Vec::new();
    let mut space = Run::default();
    for r in runs {
        let mut from = 0;
        for (i, c) in r.text.char_indices().filter(|(_, c)| c.is_whitespace()) {
            push(&mut word, restyled(r, &r.text[from..i]));
            from = i + c.len_utf8();
            if !word.is_empty() {
                out.push(Token::Word(std::mem::take(&mut space), std::mem::take(&mut word)));
            }
            space = restyled(r, " ");
            if c == '\n' {
                out.push(Token::Break);
            }
        }
        push(&mut word, restyled(r, &r.text[from..]));
    }
    if !word.is_empty() {
        out.push(Token::Word(space, word));
    }
    out
}

/// Where to break a word that's too long, as a run and a place in it. None
/// means it fits. Names break after a separator or before a capital, and only
/// then anywhere.
fn cut(m: Measure, style: Style, word: &[Run], width: f64) -> Option<(usize, usize)> {
    let (mut fits, mut nice, mut before) = (None, None, None);
    let mut done = 0.0;
    for (k, r) in word.iter().enumerate() {
        let mut part = restyled(r, "");
        for (i, c) in r.text.char_indices() {
            part.text.push(c);
            if done + one(m, style, &part) > width {
                // A single wide letter still has to go somewhere.
                return nice.or(fits).or(Some((k, i + c.len_utf8())));
            }
            let end = (k, i + c.len_utf8());
            fits = Some(end);
            if "-_./".contains(c) {
                nice = Some(end);
            }
            if c.is_uppercase() && before.is_some_and(char::is_lowercase) {
                nice = Some((k, i));
            }
            before = Some(c);
        }
        done += one(m, style, &part);
    }
    None
}

fn split(word: Vec<Run>, (k, i): (usize, usize)) -> (Vec<Run>, Vec<Run>) {
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for (n, r) in word.into_iter().enumerate() {
        match n.cmp(&k) {
            std::cmp::Ordering::Less => push(&mut a, r),
            std::cmp::Ordering::Greater => push(&mut b, r),
            std::cmp::Ordering::Equal => {
                push(&mut a, restyled(&r, &r.text[..i]));
                push(&mut b, restyled(&r, &r.text[i..]));
            }
        }
    }
    (a, b)
}

/// Breaks text into lines no wider than `width`, and at each `\n`. A run that
/// spans two lines keeps its style on both. It stops one line after `most`,
/// which is enough to know that something was left over.
pub fn wrap(m: Measure, style: Style, s: &Rich, width: f64, most: usize) -> Vec<Rich> {
    let mut out: Vec<Rich> = Vec::new();
    let mut now: Vec<Run> = Vec::new();
    for t in tokens(s) {
        if out.len() > most {
            return out;
        }
        let Token::Word(space, mut w) = t else {
            if !now.is_empty() {
                out.push(line(std::mem::take(&mut now)));
            }
            continue;
        };
        while let Some(at) = cut(m, style, &w, width) {
            let (a, b) = split(w, at);
            w = b;
            if w.is_empty() {
                w = a;
                break;
            }
            if !now.is_empty() {
                out.push(line(std::mem::take(&mut now)));
            }
            out.push(line(a));
            if out.len() > most {
                return out;
            }
        }
        if now.is_empty() {
            now = w;
            continue;
        }
        // A space keeps the style around it, so code with a space in it stays
        // in one piece.
        let same = now.last().is_some_and(|a| alike(a, &space)) && w.first().is_some_and(|b| alike(b, &space));
        let mut joined = now.clone();
        push(&mut joined, if same { space } else { Run { text: " ".into(), ..Run::default() } });
        w.iter().for_each(|r| push(&mut joined, r.clone()));
        if all(m, style, &joined) > width {
            out.push(line(std::mem::replace(&mut now, w)));
        } else {
            now = joined;
        }
    }
    if !now.is_empty() {
        out.push(line(now));
    }
    out
}

/// Keeps the first lines, and says so when some are dropped.
pub fn clip(mut lines: Vec<Rich>, most: usize) -> (Vec<Rich>, bool) {
    let cut = lines.len() > most;
    if cut {
        lines.truncate(most);
        if let Some(l) = lines.last_mut() {
            l.plain.push('…');
            if !l.runs.is_empty() {
                l.runs.push(Run { text: "…".into(), ..Run::default() });
            }
        }
    }
    (lines, cut)
}

/// Wraps an identifier. One that's too long loses its middle, because the end
/// of a resource ID or a path is the part that says what it is.
pub fn wrap_id(m: Measure, style: Style, s: &str, width: f64, most: usize) -> (Vec<Rich>, bool) {
    let lines = wrap(m, style, &s.into(), width, most);
    if lines.len() <= most || s.trim().contains(char::is_whitespace) {
        return clip(lines, most);
    }
    let chars: Vec<char> = s.trim().chars().collect();
    let last = chars.iter().rposition(|&c| c == '/').map_or(0, |i| chars.len() - i);
    let short = |keep: usize| -> String {
        let back = keep.div_ceil(2).max(last.min(keep.saturating_sub(4)));
        chars[..keep - back].iter().chain(&['…']).chain(&chars[chars.len() - back..]).collect()
    };
    // Nothing near the full length can fit, so the search starts small.
    let (mut lo, mut hi) = (1, chars.len().min(400));
    let mut best = clip(lines, most).0;
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let l = wrap(m, style, &short(mid).into(), width, most);
        if l.len() <= most {
            (lo, best) = (mid, l);
        } else {
            hi = mid - 1;
        }
    }
    (best, true)
}

/// Shortens a web address the way a reader would, then cuts its middle.
pub fn shorten(m: Measure, style: Style, link: &str, width: f64) -> String {
    let s = link.split_once("://").map_or(link, |p| p.1);
    let s = s.strip_prefix("www.").unwrap_or(s);
    let s = s.strip_suffix('/').unwrap_or(s);
    one_line(m, style, s, width, true)
}

/// Fits plain text on one line, cutting the end or the middle.
pub fn one_line(m: Measure, style: Style, s: &str, width: f64, middle: bool) -> String {
    if s.len() < 2000 && m.width(style, s) <= width {
        return s.into();
    }
    let chars: Vec<char> = s.chars().collect();
    let short = |keep: usize| -> String {
        let back = if middle { keep / 2 } else { 0 };
        chars[..keep - back].iter().chain(&['…']).chain(&chars[chars.len() - back..]).collect()
    };
    let (mut lo, mut hi) = (0, chars.len().min(2000));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if m.width(style, &short(mid)) <= width { lo = mid } else { hi = mid - 1 }
    }
    short(lo)
}

/// Wraps to a few lines and says whether the end was cut.
pub fn fit(m: Measure, style: Style, s: &Rich, width: f64, most: usize) -> (Vec<Rich>, bool) {
    clip(wrap(m, style, s, width, most), most)
}

/// The widest of some lines.
pub fn widest(m: Measure, style: Style, lines: &[Rich]) -> f64 {
    lines.iter().fold(0.0, |w, l| w.max(width(m, style, l)))
}
