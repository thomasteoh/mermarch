//! Text in, model and problems out. Nothing here touches files, the network,
//! the clock or standard error. The caller supplies included files.

pub mod access;
mod board;
pub mod checks;
mod columns;
pub mod concepts;
mod define;
pub mod defs;
pub mod diag;
pub mod diff;
pub mod eject;
pub mod eval;
pub mod explain;
mod expr;
pub mod focus;
mod generate;
mod govern;
pub mod kinds;
pub mod lineage;
pub mod matcher;
pub mod meaning;
pub mod model;
mod parts;
mod refs;
pub mod register;
pub mod rich;
pub mod stage;
pub mod syntax;
pub mod theme;
pub mod types;
pub mod values;
pub mod view;

pub use diag::{Diagnostic, Severity, Span};
pub use model::*;
pub use parts::parts;
pub use rich::{Rich, Run};
pub use stage::Stage;
pub use theme::{Paint, Theme};
pub use types::{KindDef, Kinds, PropDef, PropType};
pub use values::Date;

/// Gives the text of a file by its path inside the project, such as
/// `shared/network.mermarch`. Paths never start with `/` or hold `..`.
pub trait Loader {
    fn load(&self, path: &str) -> Option<String>;
    /// A font or picture. Without one, those are reported as missing.
    fn bytes(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
}

impl<F: Fn(&str) -> Option<String>> Loader for F {
    fn load(&self, path: &str) -> Option<String> {
        self(path)
    }
}

/// A model with everything that was wrong. The model is there even when there
/// were errors, so an editor can keep drawing.
pub struct Compiled {
    pub model: Model,
    pub problems: Vec<Diagnostic>,
}

impl Compiled {
    /// Whether the source is too wrong to draw. A broken rule or an open
    /// decision isn't, so a check has to look at each problem's `severity`.
    pub fn failed(&self) -> bool {
        self.problems.iter().any(Diagnostic::blocks)
    }
}

/// What a caller can ask for when compiling.
#[derive(Clone, Debug, Default)]
pub struct CompileOptions {
    /// The environment to apply. It wins over any `use` in the file.
    pub env: Option<String>,
    /// The named view to draw. Its settings become `Model::ask`, and its own
    /// `use` picks the environment.
    pub view: Option<String>,
    /// How to draw it, such as `layers`, whatever `view` the file has.
    pub draws: Option<String>,
    /// Every box needs a kind, every arrow one meaning, and warnings fail.
    pub strict: bool,
    /// The date to judge waivers by. Without one, none has expired.
    pub today: Option<Date>,
}

pub fn compile(name: &str, source: &str, loader: &dyn Loader) -> Compiled {
    compile_with(name, source, loader, &CompileOptions::default())
}

/// Compiles in the stages that `stage` describes.
pub fn compile_with(name: &str, source: &str, loader: &dyn Loader, options: &CompileOptions) -> Compiled {
    let mut s = Stage::start(name, source, loader, options);
    s.choose();
    s.resolve();
    lineage::infer(&mut s);
    s.govern(name);
    let mut c = s.finish();
    // One missing bracket can set off the same complaint many times.
    let mut seen = std::collections::BTreeSet::new();
    c.problems.retain(|p| seen.insert((p.at.clone(), p.message.clone())));
    // A line that couldn't be read says why, and the rest is guesswork.
    let line = |p: &Diagnostic| (p.at.file.clone(), p.at.line);
    let unread: std::collections::BTreeSet<_> = c.problems.iter().filter(|p| matches!(p.code, "E101" | "E102" | "E111")).map(line).collect();
    c.problems.retain(|p| !matches!(p.code, "E108" | "E202" | "E216" | "E217") || !unread.contains(&line(p)));
    // In the order they'd be read, this file before the ones it includes.
    c.problems.sort_by_cached_key(|p| (&*p.at.file != name, p.at.file.clone(), p.at.line));
    c
}
