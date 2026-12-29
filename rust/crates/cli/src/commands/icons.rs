//! What's in a folder of vendor icons, and which of the names a drawing uses
//! aren't. It downloads nothing, so accepting a vendor's terms stays with you.

use super::{Command, Outcome};
use crate::args::Options;
use crate::files::{Folder, list, write};
use crate::project::Project;
use crate::report::Report;
use mermarch_core::kinds::{closest, kind};
use mermarch_core::{Diagnostic, Element, ROOT};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

pub const COMMAND: Command = Command { name: "icons", takes: "[FOLDER [FILE...]]", about: "list the built-in icons, an icon pack, or the icons a pack lacks for these files", run };

fn run(o: &Options) -> Outcome {
    let Some((folder, files)) = o.files.split_first() else {
        let names: Vec<&str> = mermarch_render::icon_names().collect();
        let text = if o.facts { json!(names).to_string() + "\n" } else { names.join("\n") + "\n" };
        return write(o.out.as_deref(), text.as_bytes()).map(|_| true);
    };
    let folder = Folder::new(Path::new(folder))?;
    if !folder.path().is_dir() {
        return Err(format!("`{}` isn't a folder", folder.path().display()));
    }
    let icons = list(&folder);
    if files.is_empty() {
        if o.facts {
            let list: Vec<&String> = icons.keys().collect();
            return write(o.out.as_deref(), (json!(list).to_string() + "\n").as_bytes()).map(|_| true);
        }
        write(o.out.as_deref(), icons.keys().map(|k| format!("{k}\n")).collect::<String>().as_bytes())?;
        return Ok(true);
    }
    let (mut fine, mut found) = (true, vec![]);
    for f in files {
        // The name here is the pack's, not one for standard input.
        let p = Project::open(f, o)?;
        let base = folder.path().file_name().unwrap_or_default().to_string_lossy();
        let pack = o.name.as_deref().or(p.pack(&folder)).unwrap_or(&base);
        let c = p.compile();
        let mut used: BTreeMap<String, &Element> = BTreeMap::new();
        for i in c.model.walk(ROOT) {
            if let Some(name) = icon(&c.model[i]).and_then(|n| Some(n.strip_prefix(pack)?.strip_prefix('/')?.to_string())) {
                used.entry(name).or_insert(&c.model[i]);
            }
        }
        let lacks: Vec<Diagnostic> = used
            .iter()
            .filter(|(name, _)| !icons.contains_key(&name.to_lowercase()))
            .map(|(name, e)| {
                let near = closest(&name.to_lowercase(), icons.keys().map(String::as_str)).map(|n| format!("{pack}/{n}"));
                Diagnostic::error("E402", &e.at, format!("the pack `{pack}` has no icon `{name}`")).suggest(near)
            })
            .collect();
        let tail = if used.is_empty() { ", use `--name` if the pack is called something else".into() } else { format!(" and {} of them aren't in the pack", lacks.len()) };
        let missing: Vec<&str> = used.keys().map(String::as_str).filter(|n| !icons.contains_key(&n.to_lowercase())).collect();
        found.push(json!({ "file": p.shown, "pack": pack, "used": used.keys().collect::<Vec<_>>(), "missing": missing }));
        if !o.facts {
            println!("{}: uses {} icon{} from `{pack}`{tail}", p.shown, used.len(), if used.len() == 1 { "" } else { "s" });
        }
        let mut report = Report::default();
        report.add(c.problems.iter().cloned().chain(lacks));
        fine &= report.tell(&p, o, "icons");
    }
    if o.facts {
        write(o.out.as_deref(), (json!(found).to_string() + "\n").as_bytes())?;
    }
    Ok(fine)
}

/// The picture an element asks for, by name or through its kind.
fn icon(e: &Element) -> Option<String> {
    if !e.icon.is_empty() {
        return e.icon.contains('/').then(|| e.icon.clone());
    }
    let vendor = kind(&e.kind)?.vendor;
    let pack = e.kind.split_once('.')?.0;
    (!vendor.is_empty()).then(|| format!("{pack}/{vendor}"))
}
