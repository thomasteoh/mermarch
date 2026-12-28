//! The whole language on one page, for an agent that has never seen it.

use super::{Command, Outcome};
use crate::args::Options;
use crate::files::write;
use mermarch_core::kinds::{KINDS, LAYERS, Line, RELATIONS, layer_of};
use mermarch_core::types::Kinds;

pub const COMMAND: Command = Command { name: "guide", takes: "[-o OUT]", about: "print the whole language on one page, for an AI agent or a quick read", run };

fn run(o: &Options) -> Outcome {
    write(o.out.as_deref(), guide().as_bytes()).map(|_| true)
}

/// The lists come from the program, so they can't fall behind it.
pub fn guide() -> String {
    let kinds = LAYERS.iter().map(|layer| {
        let of = KINDS.iter().filter(|k| layer_of(k.name) == *layer && !k.name.starts_with("azure."));
        format!("- {layer}: {}\n", of.map(|k| format!("`{}`", k.name)).collect::<Vec<_>>().join(", "))
    });
    let azure = KINDS.iter().filter(|k| k.name.starts_with("azure.")).map(|k| format!("`{}`", k.name)).collect::<Vec<_>>().join(", ");
    let relations = Line::ALL.map(|l| {
        let of = RELATIONS.iter().filter(|r| r.line == l && r.name != "addresses");
        let name = |n: &str| if n.is_empty() { "no word".into() } else { format!("`{n}`") };
        format!("- {}: {}\n", l.name().to_lowercase(), of.map(|r| name(r.name)).collect::<Vec<_>>().join(", "))
    });
    include_str!("../guide.md")
        .replace("@VERSION@", env!("CARGO_PKG_VERSION"))
        .replace("@KINDS@", &format!("{}- Azure: {azure}\n\nSome take more: {}.", kinds.collect::<String>(), more()))
        .replace("@RELATIONS@", relations.concat().trim_end())
}

/// Kinds with settings of their own, beyond those every kind has.
fn more() -> String {
    let all = Kinds::default();
    let common: Vec<&str> = all.props("any").iter().map(|p| p.name.as_str()).collect();
    let of = |kind: &str| all.props(kind).iter().map(|p| p.name.as_str()).filter(|n| !common.contains(n)).map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ");
    let kinds = KINDS.iter().filter(|k| !k.name.contains('.')).map(|k| (k.name, of(k.name)));
    kinds.filter(|k| !k.1.is_empty()).map(|(k, props)| format!("`{k}` ({props})")).collect::<Vec<_>>().join("; ")
}
