//! A source file with what belongs to it: its folder, `mermarch.json`, theme
//! files and icon packs.

use crate::args::Options;
use crate::draw::{Piece, look};
use crate::files::{Files, Folder, NOT_UTF8, Packs, Unsaved, picture, real, say, show};
use mermarch_core::theme::{Change, choose_with, load};
use mermarch_core::{CompileOptions, Compiled, Date, Diagnostic, Loader, Model, Span, Theme, compile_with, parts};
use mermarch_render::{Icons, Picture};
use std::io::Read;
use std::path::{Path, PathBuf};

/// The library sees one set of paths. These words keep a theme from the
/// configuration, or from the command line, apart from the drawing's folder.
const CONFIG: &str = "@config";
const ASKED: &str = "@theme";

pub struct Project {
    /// The file as the reader named it, for messages.
    pub shown: String,
    pub source: String,
    /// The name the library knows it by. Includes are found beside it.
    name: String,
    dir: PathBuf,
    files: Files,
    packs: Packs,
    theme: Option<String>,
    fallback: Option<String>,
    /// The `mermarch.json` in use.
    config: Option<PathBuf>,
    within: Option<PathBuf>,
    ask: Ask,
}

/// Which part of the design to look at.
struct Ask {
    view: Option<String>,
    env: Option<String>,
    today: Option<String>,
    strict: bool,
}

/// How a project differs from a file on the command line.
#[derive(Clone, Default)]
pub struct Setting {
    /// Nothing outside this folder is read, whatever a configuration names.
    pub within: Option<PathBuf>,
    pub unsaved: Unsaved,
}

impl Project {
    pub fn open(file: &str, o: &Options) -> Result<Self, String> {
        Self::open_in(file, o, Setting::default())
    }

    pub fn open_in(file: &str, o: &Options, s: Setting) -> Result<Self, String> {
        let path = Path::new(file);
        let (mut source, name, mut dir) = if file == "-" {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .map_err(|e| if e.kind() == std::io::ErrorKind::InvalidData { format!("standard input {NOT_UTF8}") } else { format!("standard input: {e}") })?;
            (text, o.name.clone().unwrap_or("input".into()), PathBuf::from("."))
        } else {
            let unsaved = s.unsaved.get(&real(path)).cloned();
            let text = unsaved.map_or_else(|| std::fs::read_to_string(path).map_err(|e| say(path, &e)), Ok)?;
            let name = path.file_name().map_or(file.into(), |n| n.to_string_lossy().into_owned());
            (text, name, path.parent().map(PathBuf::from).unwrap_or_default())
        };
        source.insert_str(0, &"\n".repeat(o.line.max(1) - 1));
        dir = o.dir.clone().unwrap_or(dir);
        let shown = if file == "-" { o.name.clone().unwrap_or("input".into()) } else { file.to_string() };
        let home = Folder::new(&dir)?;
        let files = Files { folders: vec![("", home.clone())], unsaved: s.unsaved, asked: Default::default() };
        let mut p = Project {
            shown,
            source,
            name,
            dir,
            files,
            packs: Packs::default(),
            theme: None,
            fallback: None,
            config: None,
            within: s.within,
            ask: Ask { view: o.view.clone(), env: o.env.clone(), today: o.today.clone(), strict: o.strict },
        };
        let inside = |d: &&Path| p.within.as_ref().is_none_or(|w| d.starts_with(w));
        if let Some(config) = home.path().ancestors().take_while(inside).find(|d| d.join("mermarch.json").is_file()) {
            p.configure(config)?;
        }
        p.theme = match o.theme.as_deref() {
            Some(t) if is_file(t) => Some(p.asked(Path::new(t))?),
            t => t.map(String::from),
        };
        Ok(p)
    }

    /// A folder something outside the drawing names, when it can be used.
    fn folder(&self, path: &Path) -> Result<Folder, String> {
        let f = Folder::new(path)?;
        match &self.within {
            Some(w) if !f.path().starts_with(w) => Err(format!("`{}` is outside the folder this was started in", path.display())),
            _ => Ok(f),
        }
    }

    /// Every file this has read or looked for so far, apart from the source.
    pub fn read(&self) -> Vec<PathBuf> {
        let asked = self.files.asked.lock().map(|a| a.iter().cloned().collect::<Vec<_>>()).unwrap_or_default();
        asked.into_iter().chain(self.config.clone()).chain(self.packs.used()).collect()
    }

    /// The name `mermarch.json` gives a pack.
    pub fn pack(&self, folder: &Folder) -> Option<&str> {
        self.packs.called(folder)
    }

    /// Reads `mermarch.json`. Paths in it start from its own folder.
    fn configure(&mut self, dir: &Path) -> Result<(), String> {
        let path = dir.join("mermarch.json");
        let text = std::fs::read_to_string(&path).map_err(|e| say(&path, &e))?;
        let bad = |what: &str| format!("`{}`: {what}", show(&path));
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| bad(&e.to_string()))?;
        let all = v.as_object().ok_or_else(|| bad("this should be `{ \"theme\": \"...\", \"icons\": { } }`"))?;
        self.config = Some(path.clone());
        self.files.folders.push((CONFIG, Folder::new(dir)?));
        if let Some(t) = all.get("theme") {
            let t = t.as_str().ok_or_else(|| bad("`theme` should be text, such as \"dark\" or \"brand.mermarch\""))?;
            self.fallback = Some(if is_file(t) { format!("{CONFIG}/{t}") } else { t.to_string() });
        }
        if let Some(icons) = all.get("icons") {
            let icons = icons.as_object().ok_or_else(|| bad("`icons` should name a folder for each pack, such as { \"azure\": \"icons/azure\" }"))?;
            for (pack, folder) in icons {
                let folder = folder.as_str().ok_or_else(|| bad(&format!("the icon pack `{pack}` should be a folder name")))?;
                // The configuration may point anywhere, as packs are often shared.
                // Nothing outside the pack itself is read.
                self.packs.add(pack, self.folder(&dir.join(folder)).map_err(|e| bad(&format!("icon pack `{pack}`: {e}")))?);
            }
        }
        Ok(())
    }

    /// A theme file named on the command line can be anywhere. One inside the
    /// project can use the project's other files, and any other only those
    /// beside it.
    fn asked(&mut self, file: &Path) -> Result<String, String> {
        let full = file.canonicalize().map_err(|e| say(file, &e))?;
        for (word, f) in self.files.folders.iter().rev() {
            if let Some(rest) = full.strip_prefix(f.path()).ok().and_then(Path::to_str) {
                return Ok(if word.is_empty() { rest.to_string() } else { format!("{word}/{rest}") });
            }
        }
        let name = full.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let folder = self.folder(full.parent().unwrap_or(&full))?;
        self.files.folders.push((ASKED, folder));
        Ok(format!("{ASKED}/{name}"))
    }

    pub fn compile(&self) -> Compiled {
        self.compile_part(&self.source, None)
    }

    /// The whole file, and the view asked for on the command line.
    pub fn whole(&self) -> Piece<'_> {
        Piece { source: &self.source, view: self.ask.view.as_deref() }
    }

    /// Compiles a stretch of the file, padded so line numbers still match.
    /// A block can name its own view.
    pub fn compile_part(&self, source: &str, view: Option<&str>) -> Compiled {
        compile_with(&self.name, source, &self.files, &options(&self.ask, view))
    }

    /// What's wrong in the named views, and in environments that aren't in use.
    pub fn others(&self, c: &Compiled) -> Vec<Diagnostic> {
        parts(&self.name, &self.source, &self.files, &options(&self.ask, None), c, &|m| look(self, m))
    }

    /// What's wrong with this file when it's read as a theme.
    pub fn as_theme(&self) -> Vec<Diagnostic> {
        load(&self.name, "", &self.files).err().unwrap_or_default()
    }

    pub fn strict(&self) -> bool {
        self.ask.strict
    }

    pub fn theme(&self, m: &Model) -> Result<Theme, Vec<Diagnostic>> {
        self.theme_with(m, &[])
    }

    /// The theme with changes from the command line.
    pub fn theme_with(&self, m: &Model, last: &[Change]) -> Result<Theme, Vec<Diagnostic>> {
        choose_with(m, self.theme.as_deref(), self.fallback.as_deref(), last, &self.files).map_err(|mut bad| {
            if !last.is_empty() && choose_with(m, self.theme.as_deref(), self.fallback.as_deref(), &[], &self.files).is_ok() {
                // The theme is fine without what the command line changed.
                bad.truncate(1);
                bad.iter_mut().for_each(|d| d.at = Span { file: "--background".into(), ..Span::default() });
                return bad;
            }
            // A name nobody has as a theme isn't a file to point into.
            for d in bad.iter_mut().filter(|d| !is_file(&d.at.file)) {
                let asked = self.theme.as_deref() == Some(&*d.at.file);
                if asked || self.fallback.as_deref() == Some(&*d.at.file) {
                    d.at = Span { file: if asked { "--theme".into() } else { format!("{CONFIG}/mermarch.json").into() }, ..Span::default() };
                }
            }
            bad
        })
    }

    /// The name of a file as the reader would write it.
    pub fn show(&self, file: &str) -> String {
        if file.is_empty() || file == self.name {
            return self.shown.clone();
        }
        let (word, rest) = file.split_once('/').unwrap_or(("", file));
        match self.files.folders.iter().find(|f| !f.0.is_empty() && f.0 == word) {
            Some((_, f)) => show(&f.path().join(rest)),
            None if file.contains('.') => show(&self.dir.join(file)),
            None => file.to_string(), // a preset theme
        }
    }

    /// Problems with files named as the reader would write them.
    pub fn told(&self, list: Vec<Diagnostic>) -> Vec<Diagnostic> {
        list.into_iter()
            .map(|mut d| {
                d.message = self.plain(&d.message);
                d.at.file = self.show(&d.at.file).into();
                d
            })
            .collect()
    }

    /// Takes the library's own words out of a message.
    pub fn plain(&self, message: &str) -> String {
        message.replace(&format!("{CONFIG}/"), "").replace(&format!("{ASKED}/"), "")
    }
}

/// The one place that hands the command line's choices to the language.
fn options(ask: &Ask, view: Option<&str>) -> CompileOptions {
    let view = view.or(ask.view.as_deref()).map(String::from);
    let today = ask.today.as_deref().map_or_else(today, Date::read);
    CompileOptions { env: ask.env.clone(), view, draws: None, strict: ask.strict, today }
}

/// The library never reads the clock, so this does. The day is the one in UTC.
fn today() -> Option<Date> {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(Date { days: (since.as_secs() / 86_400) as i64 })
}

/// `azure/Key-Vaults` is in a pack, and `./kiosk.png` is beside the drawing.
impl Icons for Project {
    fn picture(&self, name: &str) -> Option<Picture> {
        match name.strip_prefix("./") {
            Some(file) => picture(file, self.files.bytes(file)?),
            None => self.packs.find(name),
        }
    }
    fn has_pack(&self, pack: &str) -> bool {
        self.packs.has(pack)
    }
}

/// Themes are files or names. A name has no ending.
fn is_file(theme: &str) -> bool {
    Path::new(theme).extension().is_some()
}
