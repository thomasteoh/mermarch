//! Problems, as lines for people or one JSON list for tools.

use crate::args::Options;
use crate::project::Project;
use mermarch_core::{Diagnostic, Severity};

/// Something the drawing left out on purpose. Not a fault.
pub const NOTE: &str = "W405";

#[derive(Default)]
pub struct Report(Vec<Diagnostic>);

impl Report {
    pub fn add(&mut self, list: impl IntoIterator<Item = Diagnostic>) {
        for p in list {
            if !self.0.iter().rev().take(1000).any(|q| *q == p) {
                self.0.push(p);
            }
        }
    }

    /// Everything, with files named as the reader would write them.
    pub fn list(mut self, p: &Project) -> Vec<Diagnostic> {
        if p.strict() {
            self.0.iter_mut().filter(|d| d.code != NOTE).for_each(|d| d.severity = Severity::Error);
        }
        p.told(self.0)
    }

    /// Whether the source is sound enough to use, even when a rule is broken or
    /// a decision is open. `--strict` allows neither.
    pub fn usable(&self, p: &Project) -> bool {
        !self.0.iter().any(|d| d.blocks() || (p.strict() && d.code != NOTE))
    }

    /// Prints problems for a command that has another job. What the rules and
    /// open decisions say takes one line, because `check` is where to read it.
    /// True when the source is sound enough to use.
    pub fn tell(mut self, p: &Project, o: &Options, command: &str) -> bool {
        let fine = self.usable(p);
        if !o.json {
            let before = self.0.len();
            self.0.retain(|d| !d.governs());
            let n = before - self.0.len();
            self.finish(p, false);
            if n > 0 {
                let env = o.env.as_ref().map_or(String::new(), |e| format!(" --env {e}"));
                let file = if o.files.iter().any(|f| f == "-") { "-" } else { &p.shown };
                // `check` reads one drawing, and a document can hold many.
                let how = if command == "md" { format!("md {file} --problems json") } else { format!("check {file}") };
                eprintln!("{n} governance problem{}, run `mermarch {how}{env}` to see {}", if n == 1 { "" } else { "s" }, if n == 1 { "it" } else { "them" });
            }
        } else {
            self.finish(p, true);
        }
        fine
    }

    /// Prints everything to standard error. True when nothing was an error.
    pub fn finish(self, p: &Project, json: bool) -> bool {
        let list = self.list(p);
        let fine = list.iter().all(|d| d.severity == Severity::Warning);
        if json {
            eprintln!("{}", serde_json::to_string(&list).unwrap_or_default());
        } else {
            list.iter().for_each(|d| eprintln!("{}", line(d)));
        }
        fine
    }
}

pub fn line(d: &Diagnostic) -> String {
    let mut s = d.to_string();
    // Some problems are about a whole file, such as its size on paper.
    if d.at.line == 0 {
        s = s.replacen(&format!("{}:0:", d.at.file), &format!("{}:", d.at.file), 1);
    }
    if d.code == NOTE {
        s = s.replacen("warning: ", "note: ", 1);
    }
    s
}
