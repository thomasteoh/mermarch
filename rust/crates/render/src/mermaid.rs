use mermarch_core::kinds::{Direction, End, Line, Shape, Show, Status, View};
use mermarch_core::{Element, Id, Model, ROOT, Rich, Theme};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// Writes the diagram as a flowchart. Pictures, grids and the other views have
/// no equivalent there. Structure, labels, line styles and colours carry over.
///
/// It takes what `view` picked and `dress` painted.
pub fn mermaid(m: &Model, t: &Theme) -> String {
    let mut out = String::new();
    // `write!` to a String can't fail.
    macro_rules! say {
        ($($a:tt)*) => { let _ = writeln!(out, $($a)*); };
    }
    let down = m.ask.direction == Some(Direction::Down);
    say!(
        r##"%%{{init: {{"theme": "base", "themeVariables": {{"primaryColor": "{}", "primaryTextColor": "{}", "primaryBorderColor": "{}", "lineColor": "{}", "clusterBkg": "{}", "clusterBorder": "{}", "edgeLabelBackground": "{}"}}}}}}%%"##,
        t.card,
        t.ink,
        t.border,
        t.line(Line::Request).colour,
        t.surfaces[0],
        t.border,
        t.paper
    );
    say!("flowchart {}", if down { "TB" } else { "LR" });
    if !m.ask.title.is_empty() {
        say!("  accTitle: {}", comment(&m.ask.title));
    }
    let all = m.walk(ROOT);
    let ids: BTreeMap<Id, usize> = all.iter().enumerate().map(|(i, &e)| (e, i + 1)).collect();
    let letters: BTreeMap<&str, &str> = m.refs.iter().map(|r| (r.key.as_str(), r.letter.as_str())).collect();

    // Containers open and close as the walk goes in and out of them.
    let mut open: Vec<Id> = Vec::new();
    for &i in &all {
        while open.last().is_some_and(|&o| m[i].parent != Some(o)) {
            open.pop();
            say!("{:1$}end", "", 2 + 2 * open.len());
        }
        let (e, pad) = (&m[i], 2 + 2 * open.len());
        let label = label(m, e, &letters);
        if e.is_leaf() {
            let (l, r) = ends(e);
            say!("{:pad$}n{}{l}\"{label}\"{r}", "", ids[&i]);
        } else {
            say!("{:pad$}subgraph n{}[\"{label}\"]", "", ids[&i]);
            open.push(i);
        }
    }
    for depth in (0..open.len()).rev() {
        say!("{:1$}end", "", 2 + 2 * depth);
    }

    // An invisible link is the nearest Mermaid has to a row or column.
    let joined: BTreeSet<(Id, Id)> = m.edges.iter().flat_map(|e| [(e.from, e.to), (e.to, e.from)]).collect();
    let mut links = 0;
    for r in m.rules.iter().filter(|r| r.row != down) {
        for p in r.members.windows(2).filter(|p| !joined.contains(&(p[0], p[1]))) {
            if let (Some(a), Some(b)) = (ids.get(&p[0]), ids.get(&p[1])) {
                say!("  n{a} ~~~ n{b}");
                links += 1;
            }
        }
    }
    for &i in &all {
        let (e, p) = (&m[i], &m[i].paint);
        let usual = p.fill == t.card && p.border == t.border && p.ink == t.ink;
        if !p.ink.is_empty() && !usual && (e.is_leaf() || !p.fill.is_empty()) {
            say!("  style n{} fill:{},stroke:{},color:{}", ids[&i], if p.fill.is_empty() { "transparent" } else { &p.fill }, p.border, p.ink);
        }
    }
    let cited = cited(m, &all);
    for r in m.refs.iter().filter(|r| cited.contains(r.key.as_str())) {
        say!("  %% {}: {}", r.letter, comment(&format!("{} {}", r.label.plain, r.link)));
    }
    for &i in &all {
        // Mermaid allows one link each.
        let link = marks(&m[i].label).find_map(|k| m.refs.iter().find(|r| r.key == k && !r.link.is_empty()));
        if let Some(r) = link {
            say!("  click n{} \"{}\"", ids[&i], address(&r.link));
        }
    }

    let mut styled: [Vec<String>; 4] = Default::default();
    for e in &m.edges {
        let (Some(a), Some(b)) = (ids.get(&e.from), ids.get(&e.to)) else { continue };
        // Mermaid has arrow, circle and cross endings. Others become arrows.
        let end = |shape: End, arrow: &'static str| match shape {
            End::None => "",
            End::Circle => "o",
            End::Bar => "x",
            _ => arrow,
        };
        // The words on a line between ideas say how many.
        let ideas = m.ask.view == Some(View::Concepts);
        let (mut head, mut tail) = (end(e.head, ">"), if ideas { "" } else { end(e.tail, "<") });
        let body = match e.line {
            Line::Request => "--",
            Line::Data => "==",
            Line::Access | Line::Operations => "-.-",
        };
        if head.is_empty() {
            tail = ""; // a line can't have a tail alone
            if body != "-.-" {
                head = &body[..1];
            }
        }
        let mut words = noted(&e.label, &letters);
        if e.status == Some(Status::Unconfirmed) {
            words = format!("{words} (not confirmed)").trim().to_string();
        }
        let words = if words.is_empty() { words } else { format!("|\"{}\"|", safe(&words)) };
        say!("  n{a} {tail}{body}{head}{words} n{b}");
        styled[e.line as usize].push(links.to_string());
        links += 1;
    }
    for l in Line::ALL.into_iter().filter(|&l| l != Line::Request && !styled[l as usize].is_empty()) {
        say!("  linkStyle {} stroke:{}", styled[l as usize].join(","), t.line(l).colour);
    }
    out
}

fn label(m: &Model, e: &Element, letters: &BTreeMap<&str, &str>) -> String {
    let mut out = safe(&noted(&e.label, letters));
    let mut add = |s: &str| {
        if !s.is_empty() {
            out += "<br/>";
            out += &safe(s);
        }
    };
    if !e.paint.hides("meta") {
        add(&e.meta);
    }
    if !e.paint.hides("detail") {
        add(&noted(&e.under(), letters));
    }
    list(m, e).iter().for_each(|r| add(r));
    if e.status == Some(Status::Unconfirmed) {
        add("Not confirmed");
    }
    out
}

/// The columns or the formula a card shows.
fn list(m: &Model, e: &Element) -> Vec<String> {
    let shows = |s| m.ask.show.contains(&s);
    let mut out = Vec::new();
    if !e.is_leaf() {
        return out;
    }
    for f in e.fields.iter().filter(|f| shows(Show::Columns) || shows(Show::Keys) && (f.key || !f.entity.is_empty())) {
        let kind = f.kind.split('(').next().unwrap_or("").trim();
        let mut more = if f.key {
            ", key".into()
        } else if !f.entity.is_empty() {
            format!(" → {}", m.entity(&f.entity).map_or(&f.entity, |e| &e.label))
        } else if !f.unit.is_empty() {
            format!(", {}", f.unit)
        } else {
            String::new()
        };
        f.classes.iter().for_each(|c| more += &format!(", {}", c.class));
        out.push(format!("{}: {kind}{more}", f.name).trim_end_matches(": ").to_string());
    }
    if !e.formula.is_empty() && shows(Show::Formulas) {
        out.push(e.formula.clone());
        if !e.unit.is_empty() {
            out.push(format!("Unit: {}", e.unit));
        }
    }
    out
}

fn ends(e: &Element) -> (&'static str, &'static str) {
    match (e.paint.shape, e.glyph()) {
        (Shape::Cylinder, _) => ("[(", ")]"),
        (Shape::Round, _) => ("([", "])"),
        (Shape::Cut, _) => ("{{", "}}"),
        (Shape::Fold, _) => ("[", "]"),
        (_, "database" | "relational" | "storage" | "backup") => ("[(", ")]"),
        (_, "person" | "team") => ("([", "])"),
        (_, "queue" | "mail") => ("[[", "]]"),
        _ => ("[", "]"),
    }
}

/// Keys of the references a label cites.
fn marks(r: &Rich) -> impl Iterator<Item = &str> {
    r.runs.iter().filter_map(|r| r.cite.as_deref())
}

fn cited<'a>(m: &'a Model, all: &[Id]) -> BTreeSet<&'a str> {
    let mut out: BTreeSet<&str> = m.edges.iter().flat_map(|e| marks(&e.label)).collect();
    for &i in all {
        out.extend(marks(&m[i].label));
        if !m[i].paint.hides("detail") {
            out.extend(marks(&m[i].detail));
        }
    }
    out
}

/// A label's plain words, with reference letters in brackets.
fn noted(r: &Rich, letters: &BTreeMap<&str, &str>) -> String {
    let words = r.plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let marks: Vec<&str> = marks(r).filter_map(|k| letters.get(k).copied()).collect();
    if marks.is_empty() { words } else { format!("{words} [{}]", marks.join(", ")) }
}

/// Text inside a quoted label. Mermaid looks for settings, entities and lists
/// even there.
fn safe(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut before = ' ';
    for (i, c) in s.char_indices() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "#quot;",
            '`' => out += "#96;",
            '%' if before == '%' || s[i + 1..].starts_with('%') => out += "#37;",
            '#' if entity(&s[i + 1..]) => out += "#35;",
            '-' | '*' if i == 0 && s[1..].starts_with(' ') => {
                let _ = write!(out, "#{};", c as u32);
            }
            '.' if i > 0 && s[..i].bytes().all(|b| b.is_ascii_digit()) && s[i + 1..].starts_with(' ') => out += "#46;",
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
        before = c;
    }
    out
}

fn entity(rest: &str) -> bool {
    rest.find(|c: char| !c.is_alphanumeric()).is_some_and(|i| i > 0 && rest[i..].starts_with(';'))
}

/// One line that can't be read as a setting.
fn comment(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").replace("%%", "% %")
}

fn address(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace() && !c.is_control()).map(|c| if c == '"' { "%22".into() } else { c.to_string() }).collect::<String>().replace("%%", "%25%")
}
