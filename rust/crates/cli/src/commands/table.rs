use super::{Command, Outcome};
use crate::args::Options;
use crate::files::write;
use crate::project::Project;
use crate::report::Report;
use mermarch_core::register::table;
use serde_json::{Map, Value};

pub const COMMAND: Command = Command { name: "table", takes: "NAME FILE", about: "write a Markdown table: glossary, columns, elements and others", run };

fn run(o: &Options) -> Outcome {
    let [name, file] = &o.files[..] else {
        return Err("`table` takes a name and a file, such as `mermarch table glossary FILE`".into());
    };
    // A wrong name is wrong whatever the file says.
    table(&Default::default(), name)?;
    let p = Project::open(file, o)?;
    let c = p.compile();
    let mut report = Report::default();
    report.add(c.problems.clone());
    if !report.tell(&p, o, "table") {
        return Ok(false);
    }
    let text = table(&c.model, name)?;
    let text = if o.facts { rows(&text).to_string() + "\n" } else { text };
    write(o.out.as_deref(), text.as_bytes()).map(|_| true)
}

/// A table as a list of its rows, by the words at the top of each column. It
/// reads the Markdown, so every table has this without saying so itself.
fn rows(text: &str) -> Value {
    let mut lines = text.lines().filter(|l| l.starts_with('|'));
    let head = lines.next().map(cells).unwrap_or_default();
    let row = |l: &str| Value::Object(head.iter().cloned().zip(cells(l).into_iter().map(Value::String)).collect::<Map<_, _>>());
    lines.skip(1).map(row).collect()
}

fn cells(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut it = line.trim().trim_start_matches('|').chars();
    while let Some(c) = it.next() {
        match c {
            '|' => out.push(String::new()),
            '\\' => {
                let next = it.next().unwrap_or('\\');
                // Code keeps every backslash but the one before a bar.
                if next != '|' && out[out.len() - 1].contains('`') {
                    out.last_mut().unwrap_or(&mut String::new()).push('\\');
                }
                out.last_mut().unwrap_or(&mut String::new()).push(if next == '`' { '\u{0}' } else { next });
            }
            c => out.last_mut().unwrap_or(&mut String::new()).push(c),
        }
    }
    out.pop(); // after the last bar
    out.iter().map(|s| plain(s.trim())).collect()
}

/// Without the marks around code. An escaped backtick is held as a zero, so
/// it can't be taken for one.
fn plain(s: &str) -> String {
    let parts: Vec<&str> = s.split(", ").collect();
    let bare = |p: &str| {
        let n = p.len() - p.trim_start_matches('`').len();
        let fence = &p[..n];
        let inside = p.get(n..).and_then(|x| x.strip_suffix(fence)).filter(|_| n > 0);
        inside.map_or(p.to_string(), |x| if n > 1 { x.trim().into() } else { x.into() })
    };
    // One stretch of code can have commas of its own.
    let whole = bare(s);
    let out = if whole != s && !whole.contains('`') { whole } else { parts.iter().map(|p| bare(p)).collect::<Vec<_>>().join(", ") };
    if out == "-" { String::new() } else { out.replace('\u{0}', "`") }
}

#[test]
fn tables_as_rows() {
    let v = rows("| A | B | C |\n|---|---|---|\n| x\\|y \\`z\\` | `a\\|b, \\d` | - |\n| `p.q`, `r` | `` a`b `` | 5 |\n");
    assert_eq!(v, serde_json::json!([{ "A": "x|y `z`", "B": "a|b, \\d", "C": "" }, { "A": "p.q, r", "B": "a`b", "C": "5" }]));
}
