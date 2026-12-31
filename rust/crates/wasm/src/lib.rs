//! The inside of the browser package. `js/mermarch.js` is the way in.
//!
//! A request and its answer share one stretch of memory. The caller asks for
//! room, writes the request there, runs it, and reads the answer from `place`.
//! A request is the length of some JSON, the JSON, then the files it names.

use mermarch_core::kinds::View;
use mermarch_core::theme::choose;
use mermarch_core::{CompileOptions, Compiled, Diagnostic, Loader, Theme, compile, compile_with};
use mermarch_render::html::{Named, Page, html};
use mermarch_render::{Icons, Options, Picture, draw, mermaid};
use serde::Deserialize;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static SHARED: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn put(bytes: Vec<u8>) -> usize {
    let long = bytes.len();
    SHARED.set(bytes);
    long
}

/// Makes room for a request and says where it is.
#[unsafe(no_mangle)]
pub extern "C" fn room(len: usize) -> *const u8 {
    put(vec![0; len]);
    place()
}

#[unsafe(no_mangle)]
pub extern "C" fn place() -> *const u8 {
    SHARED.with_borrow(|s| s.as_ptr())
}

/// Answers the request, and gives the length of the answer.
#[unsafe(no_mangle)]
pub extern "C" fn run(len: usize) -> usize {
    std::panic::set_hook(Box::new(|p| {
        put(p.to_string().into_bytes());
    }));
    let all = SHARED.take();
    put(answer(&all[..len]).to_string().into_bytes())
}

/// The length of the last words of a module that stopped.
#[unsafe(no_mangle)]
pub extern "C" fn why() -> usize {
    SHARED.with_borrow(Vec::len)
}

/// The run of the layout engine that ended the module, or -1 if it was
/// something else.
#[unsafe(no_mangle)]
pub extern "C" fn fault() -> i32 {
    #[cfg(target_arch = "wasm32")]
    return mermarch_layout::elk::unfinished().map_or(-1, |n| n as i32);
    #[cfg(not(target_arch = "wasm32"))]
    -1
}

#[derive(Deserialize)]
struct Request<'a> {
    #[serde(rename = "do")]
    job: &'a str,
    name: String,
    source: String,
    theme: Option<String>,
    view: Option<String>,
    /// Adds the title, caption, footer and border.
    #[serde(default)]
    standalone: bool,
    /// Names, each with the length of its contents.
    files: Vec<(String, usize)>,
    /// Runs of the layout engine that ended an earlier module. See
    /// `mermarch_layout::elk`.
    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code, reason = "only a browser needs it"))]
    failed: Vec<u32>,
}

/// What the caller supplied, by path from the project's folder.
struct Files<'a>(BTreeMap<String, &'a [u8]>);

impl Loader for Files<'_> {
    fn load(&self, path: &str) -> Option<String> {
        String::from_utf8(self.bytes(path)?).ok()
    }
    fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).map(|b| b.to_vec())
    }
}

/// `./kiosk.png` is a file as named. `azure/Key-Vaults` is one of
/// `azure/Key-Vaults.svg`, `.png`, `.jpg`, `.jpeg` or `.webp`.
impl Icons for Files<'_> {
    fn picture(&self, name: &str) -> Option<Picture> {
        if let Some(file) = name.strip_prefix("./") {
            return Picture::named(file, self.bytes(file)?);
        }
        ["svg", "png", "jpg", "jpeg", "webp"].iter().find_map(|e| {
            let file = format!("{name}.{e}");
            Picture::named(&file, self.bytes(&file)?)
        })
    }
    fn has_pack(&self, pack: &str) -> bool {
        self.0.range(format!("{pack}/")..).next().is_some_and(|f| f.0.starts_with(&format!("{pack}/")))
    }
}

fn answer(all: &[u8]) -> Value {
    let wrong = |what: &str| json!({ "problems": [Diagnostic::error("E403", &Default::default(), what)] });
    let Some((head, rest)) = all.split_first_chunk::<4>() else { return wrong("the request is empty") };
    let Some((head, mut rest)) = rest.split_at_checked(u32::from_le_bytes(*head) as usize) else { return wrong("the request is cut short") };
    let r: Request = match serde_json::from_slice(head) {
        Ok(r) => r,
        Err(e) => return wrong(&format!("the request can't be read, {e}")),
    };
    let mut files = BTreeMap::new();
    for (name, long) in &r.files {
        let Some((one, more)) = rest.split_at_checked(*long) else { return wrong("the files are cut short") };
        files.insert(name.trim_start_matches("./").to_string(), one);
        rest = more;
    }
    let files = Files(files);
    #[cfg(target_arch = "wasm32")]
    mermarch_layout::elk::expect(r.failed.iter().copied());
    let mut c = compile(&r.name, &r.source, &files);
    if r.job == "model" {
        return json!({ "model": c.model, "problems": c.problems });
    }
    if let (Some(v), false) = (&r.view, c.failed())
        && let Err(e) = look(&mut c, &r, v, &files)
    {
        c.problems.push(e);
    }
    let mut out = picture(&r, &c, &files);
    let mut problems = c.problems;
    problems.append(&mut out.1);
    out.0["problems"] = json!(problems);
    out.0
}

/// Changes the view as if the source had asked for it, so the same rules hold.
fn look(c: &mut Compiled, r: &Request, view: &str, files: &Files) -> Result<(), Diagnostic> {
    if View::read(view).is_none() && view != "focus" {
        return Err(Diagnostic::error("E205", &Default::default(), format!("`view` can be {} or focus, not `{view}`", View::WORDS.join(", "))));
    }
    *c = compile_with(&r.name, &r.source, files, &CompileOptions { draws: Some(view.into()), ..CompileOptions::default() });
    // The line that asks for it isn't one the writer can go to.
    c.problems.iter_mut().filter(|p| p.at.file.is_empty()).for_each(|p| p.at = Default::default());
    Ok(())
}

fn picture(r: &Request, c: &Compiled, files: &Files) -> (Value, Vec<Diagnostic>) {
    let none = json!({});
    if c.failed() {
        return (none, vec![]);
    }
    let theme: Theme = match choose(&c.model, r.theme.as_deref(), None, files) {
        Ok(t) => t,
        Err(e) => return (none, e),
    };
    if r.job == "mermaid" {
        return (json!({ "text": mermaid(&shown(c, &theme), &theme) }), vec![]);
    }
    if r.job == "page" {
        return page(r, c, &theme, files).unwrap_or_else(|e| (none, e));
    }
    let page = r.standalone.then(|| mermarch_layout::Page { words: true, border: c.model.ask.border != Some(false), margin: theme.frame.margin, sides: None });
    match draw(c, &Options { page, ..Options::new(&theme, files) }) {
        Err(e) => (none, vec![e]),
        Ok(d) if r.job == "check" => (none, d.problems),
        Ok(d) => (json!({ "svg": d.svg, "width": d.scene.width, "height": d.scene.height }), d.problems),
    }
}

/// The interactive page, with every named view in the source.
fn page(r: &Request, c: &Compiled, theme: &Theme, files: &Files) -> Result<(Value, Vec<Diagnostic>), Vec<Diagnostic>> {
    let one = |v: &mermarch_core::NamedView| {
        let c = compile_with(&r.name, &r.source, files, &CompileOptions { view: Some(v.name.clone()), ..Default::default() });
        if c.failed() { Err(c.problems) } else { Ok(Named { name: v.name.clone(), label: v.label.clone(), model: c.model }) }
    };
    let named = c.model.views.iter().map(one).collect::<Result<Vec<_>, _>>()?;
    let (text, problems) = html(c, &Page { theme, icons: files, hops: 0, named: &named, opens: None }).map_err(|e| vec![e])?;
    Ok((json!({ "html": text }), problems))
}

/// The model as Mermaid sees it, cut down to what the view shows.
fn shown(c: &Compiled, theme: &Theme) -> mermarch_core::Model {
    let ask = &c.model.ask;
    let mut m = match ask.focus {
        Some(root) if ask.view.is_none() => mermarch_core::focus::focus(&c.model, root, ask.hops),
        _ => mermarch_core::view::view(&c.model, ask.depth),
    };
    mermarch_core::theme::dress(&mut m, theme);
    m
}
