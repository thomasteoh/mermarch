//! One file for each command. To add one, write its file and put it in `ALL`.

mod access;
mod bench;
mod check;
mod diff;
mod eject;
mod explain;
mod fmt;
mod guide;
mod icons;
mod impact;
mod lsp;
mod mcp;
mod md;
mod model;
mod refs;
mod render;
mod scene;
mod serve;
mod table;
mod trace;
mod why;

use crate::args::{HELP, Options};
use mermarch_core::kinds::closest;

/// Ok says whether the source was fine. Err is for arguments and files.
pub type Outcome = Result<bool, String>;

pub struct Command {
    pub name: &'static str,
    /// What follows the name, for the help.
    pub takes: &'static str,
    pub about: &'static str,
    pub run: fn(&Options) -> Outcome,
}

/// In the order the help lists them.
const ALL: &[Command] = &[
    render::COMMAND,
    md::COMMAND,
    check::COMMAND,
    serve::COMMAND,
    diff::COMMAND,
    fmt::COMMAND,
    table::COMMAND,
    trace::COMMAND,
    impact::COMMAND,
    why::COMMAND,
    access::COMMAND,
    explain::COMMAND,
    eject::COMMAND,
    refs::COMMAND,
    icons::COMMAND,
    guide::COMMAND,
    model::COMMAND,
    scene::COMMAND,
    bench::COMMAND,
    lsp::COMMAND,
    mcp::COMMAND,
];

fn help() -> String {
    let mut s = String::from("mermarch draws architecture diagrams from text.\n\n");
    for c in ALL {
        s += &format!("  {:36} {}\n", format!("mermarch {} {}", c.name, c.takes), c.about);
    }
    s += "  mermarch version                     say which version this is\n";
    s + "\nUse - as FILE to read from standard input. Options:\n\n" + HELP
}

pub fn run(args: &[String]) -> Outcome {
    let wants_help = |a: &String| matches!(a.as_str(), "help" | "-h" | "--help" | "-help");
    let Some(name) = args.first() else {
        eprint!("{}", help());
        return Err("name a command, such as `mermarch render FILE`".into());
    };
    if wants_help(name) || args[1..].iter().take_while(|a| *a != "--").any(|a| a != "help" && wants_help(a)) {
        crate::files::write(None, help().as_bytes())?;
        return Ok(true);
    }
    if matches!(name.as_str(), "version" | "-V" | "--version") {
        crate::files::write(None, concat!("mermarch ", env!("CARGO_PKG_VERSION"), "\n").as_bytes())?;
        return Ok(true);
    }
    let Some(c) = ALL.iter().find(|c| c.name == name) else {
        let hint = closest(name, ALL.iter().map(|c| c.name)).map_or(". Run `mermarch help` for the list".into(), |c| format!(", did you mean `{c}`?"));
        return Err(format!("there's no command called `{name}`{hint}"));
    };
    let o = Options::read(&args[1..])?;
    if let Some(flag) = o.output.given.first().filter(|_| *name != "render") {
        return Err(format!("`--{flag}` is for `render`, and `{name}` doesn't use it"));
    }
    (c.run)(&o)
}
