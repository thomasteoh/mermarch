//! The name in a model's path, without quotes and loop keys, to match it with
//! what a source says.

use mermarch_core::kinds::closest;
use mermarch_core::{Id, Model, ROOT, Target};
use std::collections::BTreeMap;

/// `lake."a.b"[x].c` gives lake, a.b and c.
pub fn bare(path: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut deep) = (vec![], String::new(), false, 0);
    let mut it = path.chars();
    while let Some(c) = it.next() {
        match c {
            '\\' if quoted => word.extend(it.next()),
            '"' => quoted = !quoted,
            '[' if !quoted => deep += 1,
            ']' if !quoted => deep -= 1,
            '.' if !quoted && deep <= 0 => out.push(std::mem::take(&mut word)),
            _ if deep > 0 => {}
            c => word.push(c),
        }
    }
    out.push(word);
    // A quoted name keeps its key inside the quotes.
    out.iter_mut().for_each(|w| {
        if w.ends_with(']')
            && let Some(i) = w.find('[')
        {
            w.truncate(i)
        }
    });
    out
}

/// Elements by the name in the source. A loop makes several with one name.
pub fn by_name(m: &Model) -> BTreeMap<Vec<String>, Vec<Id>> {
    let mut out: BTreeMap<_, Vec<Id>> = BTreeMap::new();
    m.walk(ROOT).into_iter().for_each(|i| out.entry(bare(&m[i].path)).or_default().push(i));
    out
}

/// An element by its id, or by its name in the source when that's only one.
pub fn element(m: &Model, id: &str) -> Result<Id, String> {
    // `site["a b"]` is how the source writes `site[a b]`.
    let keyed = id.replace("[\"", "[").replace("\"]", "]");
    if let Some(i) = m.find_moved(id).or_else(|| m.find_moved(&keyed)) {
        return Ok(i);
    }
    if let (Some(env), true) = (&m.env, m.elements[1..].iter().any(|e| e.path == id)) {
        return Err(format!("the environment `{env}` leaves out `{id}`"));
    }
    let all = by_name(m);
    match all.get(&bare(id)).map(|v| &v[..]) {
        Some([one]) => Ok(*one),
        Some(many) => Err(format!("`{id}` could be {}", many.iter().take(10).map(|&i| format!("`{}`", m[i].path)).collect::<Vec<_>>().join(", "))),
        None => {
            // An entity is an idea, so nothing flows into it or reads it.
            if m.entities.iter().any(|n| n.name == id) {
                return Err(format!("`{id}` is an entity, and this takes an element. Try a table that holds it"));
            }
            let near = closest(id, m.elements[1..].iter().map(|e| e.path.as_str())).map_or(String::new(), |c| format!(", did you mean `{c}`?"));
            Err(format!("nothing here is called `{id}`{near}"))
        }
    }
}

/// An element, or one of its columns when the last name is a column.
pub fn target(m: &Model, id: &str) -> Result<Target, String> {
    let said = match element(m, id) {
        Ok(element) => return Ok(Target { element, column: None, path: m[element].path.clone() }),
        Err(e) => e,
    };
    let Some((holder, name)) = split_last(id) else { return Err(said) };
    let Ok(element) = element(m, holder) else { return Err(said) };
    let e = &m[element];
    match e.field(name) {
        Some(f) => Ok(Target { element, column: Some(f.name.clone()), path: format!("{}.{}", e.path, &id[holder.len() + 1..]) }),
        None if e.fields.is_empty() => Err(said),
        None => {
            let near = closest(name, e.fields.iter().map(|f| f.name.as_str())).map_or(String::new(), |c| format!(", did you mean `{c}`?"));
            Err(format!("`{}` has no column called `{name}`{near}", e.path))
        }
    }
}

/// `gold.sales."net amount"` as `gold.sales` and `net amount`.
fn split_last(id: &str) -> Option<(&str, &str)> {
    if let Some(rest) = id.strip_suffix('"') {
        let at = rest.rfind(".\"")?;
        return Some((&id[..at], &rest[at + 2..]));
    }
    id.rsplit_once('.')
}

#[test]
fn bare_names() {
    assert_eq!(bare("lake.\"a.\\\"b\".x[one.two].\"q r[k]\""), ["lake", "a.\"b", "x", "q r"]);
}

#[test]
fn columns_by_name() {
    assert_eq!(split_last("a.b.c"), Some(("a.b", "c")));
    assert_eq!(split_last("a.\"b.c\""), Some(("a", "b.c")));
    assert_eq!((split_last("a"), split_last("\"")), (None, None));
}
