//! Sources that cards and lines cite. Each gets a small letter in the order of
//! first use, elements before lines, so every figure drawn from one file gives
//! a source the same letter.

use crate::diag::{Diagnostic, Result, Span, fail};
use crate::kinds::near;
use crate::model::{Model, Reference};
use crate::rich::{self, Rich, Run};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Refs {
    defs: BTreeMap<String, Reference>,
    order: Vec<(String, Span)>,
    /// Position in `order`.
    place: BTreeMap<String, usize>,
}

/// a, b, ... z, aa, ab.
fn letters(mut i: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from(b'a' + (i % 26) as u8));
        if i < 26 {
            return out.iter().rev().collect();
        }
        i = i / 26 - 1;
    }
}

fn web_address(s: &str) -> bool {
    let Some((scheme, rest)) = s.split_once("://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("");
    (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        && !host.is_empty()
        && !host.starts_with(':')
        && !s.contains(|c: char| c.is_whitespace() || c.is_control() || "\"<>\\".contains(c))
}

/// Turns `[@smith2024, p. 4]` into `smith2024, p. 4`. A document reads the
/// citation itself, and a drawing shows it this way.
fn uncited(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let Some(n) = rest[i..].find(']') else { break };
        let inner = &rest[i + 1..i + n];
        out += &rest[..i];
        // An email address has something in front of its `@`.
        let cites = |i: usize| inner[..i].chars().next_back().is_none_or(|c| c.is_whitespace() || ";-(".contains(c)) && !inner[i + 1..].starts_with(char::is_whitespace);
        let keys: Vec<usize> = inner.match_indices('@').map(|m| m.0).filter(|i| cites(*i)).collect();
        if !keys.is_empty() {
            out.extend(inner.char_indices().filter(|c| !keys.contains(&c.0)).map(|c| c.1));
        } else {
            out += &rest[i..=i + n];
        }
        rest = &rest[i + n + 1..];
    }
    out + rest
}

impl Refs {
    /// Gives a reference the next letter if it's new.
    pub fn cite(&mut self, key: &str, at: &Span) {
        if !self.place.contains_key(key) {
            self.place.insert(key.into(), self.order.len());
            self.order.push((key.into(), at.clone()));
        }
    }

    pub fn define(&mut self, v: &[String], block: bool, at: &Span) -> Result<()> {
        let (key, raw, link) = match v {
            [k, link] if web_address(link) => (k, "", link.as_str()),
            [k, raw] => (k, raw.as_str(), ""),
            [k, raw, link] => (k, raw.as_str(), link.as_str()),
            _ => return fail("E214", at, "write `ref name \"What it is\" \"https://...\"`. The address is optional"),
        };
        if block {
            return fail("E214", at, "write `ref name \"What it is\" \"https://...\"`, without a block");
        }
        if let Some(old) = self.defs.get(key) {
            return fail("E208", at, format!("the reference `{key}` is already defined at {}", old.at));
        }
        if !link.is_empty() && !web_address(link) {
            return fail("E214", at, format!("`{link}` isn't a web address, such as https://example.com/runbook"));
        }
        let label = rich::read(uncited(raw), false).or_else(|w| fail("E223", at, w))?;
        let r = Reference { key: key.clone(), letter: String::new(), label, raw: raw.into(), link: link.into(), at: at.clone() };
        self.defs.insert(key.clone(), r);
        Ok(())
    }

    /// Checks that every mark leads somewhere, and writes the letters into the
    /// labels that cite them.
    pub fn settle(self, m: &mut Model, hunts: &mut usize) -> Vec<Diagnostic> {
        let Refs { mut defs, order, place } = self;
        if order.is_empty() {
            return vec![];
        }
        let mut bad = Vec::new();
        for (i, (k, at)) in order.iter().enumerate() {
            if let Some(d) = defs.remove(k) {
                m.refs.push(Reference { letter: letters(i), ..d });
                continue;
            }
            let all = m.refs.iter().map(|r| r.key.as_str()).chain(defs.keys().map(String::as_str));
            let near = near(hunts, k, m.refs.len() + defs.len(), all);
            let hint = if near.is_none() { format!(". Add `ref {k} \"What it is\" \"https://...\"` at the top level") } else { String::new() };
            bad.push(Diagnostic::error("E217", at, format!("there's no reference called `{k}`{hint}")).suggest(near));
        }
        let mark = |r: &mut Run| {
            if let Some(&i) = r.cite.as_ref().and_then(|k| place.get(k)) {
                r.text = letters(i);
            }
        };
        let fill = |r: &mut Rich| r.runs.iter_mut().for_each(mark);
        for e in &mut m.elements {
            if !e.refs.is_empty() && e.label.runs.is_empty() {
                e.label.runs.push(Run { text: e.label.plain.clone(), ..Run::default() });
            }
            e.label.runs.extend(e.refs.iter().map(|k| Run { cite: Some(k.clone()), ..Run::default() }));
            [&mut e.label, &mut e.detail, &mut e.tip].into_iter().for_each(fill);
        }
        for e in &mut m.edges {
            [&mut e.label, &mut e.tip].into_iter().for_each(fill);
        }
        bad
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn letters_go_past_z() {
        let l = |i| super::letters(i);
        assert_eq!([l(0), l(25), l(26), l(51), l(52), l(701), l(702)], ["a", "z", "aa", "az", "ba", "zz", "aaa"]);
    }
}
