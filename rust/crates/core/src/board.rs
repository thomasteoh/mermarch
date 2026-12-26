//! Finds the column and band each element belongs in.

use crate::diag::{Diagnostic, Span};
use crate::kinds::{View, near};
use crate::model::{Id, Model, ROOT};
use std::collections::BTreeMap;

/// What the source says about a board, before it's settled.
#[derive(Default)]
pub(crate) struct Seats {
    /// The names given with `at`.
    pub at: BTreeMap<Id, (Vec<String>, Span)>,
    pub bands: Span,
    pub view: Span,
}

/// Seats every element. A name says whether it's a column or a band, so no
/// name can be both.
pub(crate) fn seat(m: &mut Model, s: &Seats, hunts: &mut usize) -> Vec<Diagnostic> {
    let mut bad = Vec::new();
    let place = |list: &[String]| list.iter().enumerate().map(|(i, c)| (c.clone(), i)).collect::<BTreeMap<_, _>>();
    let (columns, bands) = (place(&m.ask.columns), place(&m.ask.bands));
    for c in m.ask.columns.iter().filter(|c| bands.contains_key(*c)) {
        bad.push(Diagnostic::error("E221", &s.bands, format!("`{c}` is both a column and a band")));
    }
    if m.ask.view == Some(View::Board) && columns.is_empty() {
        bad.push(Diagnostic::error("E214", &s.view, "`view board` needs `columns`, such as `columns \"Sources\", \"Storage\", \"Reports\"`"));
    }
    if columns.is_empty() && bands.is_empty() && s.at.is_empty() {
        return bad;
    }
    let mut lost = Vec::new();
    for id in m.walk(ROOT) {
        // Whatever an element doesn't say comes from its container.
        let (mut column, mut band) = m[id].parent.map_or((None, None), |p| (m[p].column, m[p].band));
        if let Some((names, at)) = s.at.get(&id) {
            let (mut cols, mut rows) = (0, 0);
            for a in names {
                if let Some(&i) = columns.get(a) {
                    column = Some(i);
                    cols += 1;
                } else if let Some(&i) = bands.get(a) {
                    band = Some(i);
                    rows += 1;
                } else {
                    let near = near(hunts, a, m.ask.columns.len() + m.ask.bands.len(), m.ask.columns.iter().chain(&m.ask.bands).map(String::as_str));
                    bad.push(Diagnostic::error("E217", at, format!("there's no column or band called `{a}`")).suggest(near));
                }
            }
            if cols > 1 || rows > 1 {
                bad.push(Diagnostic::error("E221", at, format!("`{}` can be in one column and one band", m[id].path)));
            }
        }
        (m[id].column, m[id].band) = (column, band);
        if band.is_none() {
            lost.push(id);
        }
    }
    if columns.is_empty() {
        return bad;
    }
    if bands.is_empty() {
        lost.into_iter().for_each(|i| m[i].band = Some(0));
        return bad;
    }
    let leaves = lost.iter().filter(|&&i| m[i].is_leaf()).count();
    if leaves > 0 {
        let other = bands.get("Other").copied().unwrap_or_else(|| {
            m.ask.bands.push("Other".into());
            m.ask.bands.len() - 1
        });
        lost.into_iter().for_each(|i| m[i].band = Some(other));
        let say = if leaves == 1 { "1 element has no band, so it's under Other".into() } else { format!("{leaves} elements have no band, so they're under Other") };
        bad.push(Diagnostic::warning("W202", &s.bands, say));
    }
    bad
}
