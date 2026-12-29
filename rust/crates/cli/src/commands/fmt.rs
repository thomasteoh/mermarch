use super::{Command, Outcome};
use crate::args::Options;
use crate::files::{say, write};
use crate::format::format;
use serde_json::json;
use std::io::Read;
use std::path::Path;

pub const COMMAND: Command = Command { name: "fmt", takes: "FILE... [--check]", about: "lay out source the one way, in place", run };

fn run(o: &Options) -> Outcome {
    if o.files.is_empty() {
        return Err("`fmt` needs a file, or - to read standard input".into());
    }
    // Before anything is written. Laying out a Markdown file as if it were
    // Mermarch would wreck it.
    let ours = |f: &&String| *f == "-" || Path::new(f).extension().is_some_and(|e| e.eq_ignore_ascii_case("mermarch"));
    if let Some(f) = o.files.iter().find(|f| !ours(f) && Path::new(f).exists()) {
        return Err(format!("`fmt` lays out .mermarch files, and `{f}` isn't one, so nothing was changed. To lay out other text, pass it to `mermarch fmt -`"));
    }
    if o.out.is_some() && !o.check && o.files.len() > 1 {
        return Err("`fmt -o` takes one file. Without -o, each file is laid out in place".into());
    }
    let (mut fine, mut found) = (true, vec![]);
    let quiet = o.check && o.facts;
    for file in &o.files {
        let mut src = String::new();
        let path = Path::new(file);
        if file == "-" {
            std::io::stdin().read_to_string(&mut src).map_err(|e| format!("standard input: {e}"))?;
        } else {
            src = std::fs::read_to_string(path).map_err(|e| say(path, &e))?;
        }
        let shown = if file == "-" { o.name.as_deref().unwrap_or("input") } else { file };
        let done = match format(&src) {
            Ok(s) => s,
            Err((line, why)) => {
                let line = line as usize + o.line - 1;
                found.push(json!({ "file": shown, "formatted": false, "line": line, "problem": why }));
                if !quiet {
                    eprintln!("{shown}:{line}: {why}, so nothing was changed [E113]");
                }
                fine = false;
                continue;
            }
        };
        if o.check {
            found.push(json!({ "file": shown, "formatted": done == src }));
            if done != src {
                if !quiet {
                    eprintln!("{shown}: not formatted, run `mermarch fmt {shown}`");
                }
                fine = false;
            }
        } else if file == "-" || o.out.is_some() {
            write(o.out.as_deref(), done.as_bytes())?;
        } else if done != src {
            // A file that's already right keeps its modification time.
            write(Some(path), done.as_bytes())?;
        }
    }
    if quiet {
        write(o.out.as_deref(), (json!(found).to_string() + "\n").as_bytes())?;
    }
    Ok(fine)
}
