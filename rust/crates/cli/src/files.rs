//! Reading inside a folder and nowhere else, and writing whole files.

use mermarch_core::Loader;
use mermarch_render::Picture;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Large enough for a font or a photograph.
const LARGEST: u64 = 32 << 20;

/// A folder that nothing outside of can be read through, even by a link.
#[derive(Clone, Debug)]
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(path: &Path) -> Result<Self, String> {
        let path = if path.as_os_str().is_empty() { Path::new(".") } else { path };
        path.canonicalize().map(Self).map_err(|e| say(path, &e))
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
    /// Where a file inside the folder really is.
    fn place(&self, path: &str) -> Option<PathBuf> {
        // Only plain names, so nothing depends on what `..` means after a link.
        if !Path::new(path).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
            return None;
        }
        let full = self.0.join(path).canonicalize().ok()?;
        (full.starts_with(&self.0) && full.is_file()).then_some(full)
    }
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let full = self.place(path)?;
        let mut out = Vec::new();
        std::fs::File::open(full).ok()?.take(LARGEST + 1).read_to_end(&mut out).ok()?;
        (out.len() as u64 <= LARGEST).then_some(out)
    }
}

/// A plain file as text, if it's inside this folder once links are followed.
pub fn text_in(folder: &Path, path: &Path) -> Option<String> {
    let (folder, full) = (Folder::new(folder).ok()?, path.canonicalize().ok()?);
    String::from_utf8(folder.read(full.strip_prefix(folder.path()).ok()?.to_str()?)?).ok()
}

/// Text an editor holds that isn't saved yet, by its full path.
pub type Unsaved = Arc<BTreeMap<PathBuf, String>>;

pub struct Files {
    /// Folders by the word their paths start with. The first has no word.
    pub folders: Vec<(&'static str, Folder)>,
    pub unsaved: Unsaved,
    /// Every file asked for, there or not, so a preview knows what to watch.
    pub asked: Mutex<BTreeSet<PathBuf>>,
}

impl Loader for Files {
    fn load(&self, path: &str) -> Option<String> {
        String::from_utf8(self.bytes(path)?).ok()
    }
    fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        let (word, rest) = path.split_once('/').unwrap_or(("", path));
        let (folder, path) = match self.folders.iter().find(|f| !f.0.is_empty() && f.0 == word) {
            Some((_, folder)) => (folder, rest),
            None => (&self.folders.first()?.1, path),
        };
        self.asked.lock().ok()?.insert(folder.0.join(path));
        // An editor can hold a file that isn't on the disk yet.
        let at = folder.place(path).unwrap_or_else(|| folder.0.join(path));
        match self.unsaved.get(&at) {
            Some(text) => Some(text.clone().into_bytes()),
            None => folder.read(path),
        }
    }
}

/// Folders of vendor icons, by the word before the `/` in `azure/Key-Vaults`.
#[derive(Default)]
pub struct Packs {
    packs: BTreeMap<String, (Folder, OnceLock<BTreeMap<String, String>>)>,
    read: Mutex<BTreeMap<String, Option<Picture>>>,
}

/// Icon packs hold a few thousand files. A pack pointed at a whole disk
/// shouldn't take all day.
const MOST_ICONS: usize = 100_000;

impl Packs {
    pub fn add(&mut self, name: &str, folder: Folder) {
        self.packs.insert(name.to_string(), (folder, OnceLock::new()));
    }

    pub fn has(&self, name: &str) -> bool {
        self.packs.contains_key(name)
    }

    /// The folders, and the files used from them so far.
    pub fn used(&self) -> Vec<PathBuf> {
        let icons: Vec<String> = self.read.lock().map(|r| r.keys().cloned().collect()).unwrap_or_default();
        let file = |icon: &String| {
            let (pack, name) = icon.split_once('/')?;
            let (folder, index) = self.packs.get(pack)?;
            Some(folder.0.join(index.get()?.get(&name.to_lowercase())?))
        };
        self.packs.values().map(|p| p.0.0.clone()).chain(icons.iter().filter_map(file)).collect()
    }

    /// The pack a folder is set up as.
    pub fn called(&self, folder: &Folder) -> Option<&str> {
        self.packs.iter().find(|p| p.1.0.0 == folder.0).map(|p| p.0.as_str())
    }

    pub fn find(&self, icon: &str) -> Option<Picture> {
        if let Some(done) = self.read.lock().ok()?.get(icon) {
            return done.clone();
        }
        let look = || {
            let (pack, name) = icon.split_once('/')?;
            let (folder, index) = self.packs.get(pack)?;
            let file = index.get_or_init(|| list(folder)).get(&name.to_lowercase())?;
            picture(file, folder.read(file)?)
        };
        let got = look();
        self.read.lock().ok()?.insert(icon.to_string(), got.clone());
        got
    }
}

/// Kinds of picture by the ending of their file. An SVG wins over the others.
const MEDIA: [(&str, &str); 5] = [("svg", "image/svg+xml"), ("png", "image/png"), ("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("webp", "image/webp")];

fn media(file: &str) -> Option<usize> {
    let ending = file.rsplit_once('.')?.1;
    MEDIA.iter().position(|m| m.0.eq_ignore_ascii_case(ending))
}

/// A file as a picture, judged by its name. The renderer checks what's in it.
pub fn picture(file: &str, data: Vec<u8>) -> Option<Picture> {
    Some(Picture { media: MEDIA[media(file)?].1.into(), data })
}

/// Every picture in a pack by the name people use. `00123-icon-service-Key-Vaults.svg`
/// is `key-vaults`. The first by path wins.
pub fn list(pack: &Folder) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let (mut todo, mut seen) = (vec![String::new()], 0);
    while let Some(dir) = todo.pop() {
        let Ok(items) = std::fs::read_dir(pack.0.join(&dir)) else { continue };
        for f in items.flatten() {
            seen += 1;
            if seen > MOST_ICONS {
                return out;
            }
            let Ok(name) = f.file_name().into_string() else { continue };
            let path = if dir.is_empty() { name.clone() } else { format!("{dir}/{name}") };
            // This doesn't follow links, so a loop of folders can't trap it.
            if f.file_type().is_ok_and(|t| t.is_dir()) {
                todo.push(path);
            } else if let Some(k) = media(&name) {
                let name = name.rsplit_once('.').map_or(name.as_str(), |n| n.0);
                let name = name.split_once("icon-service-").map_or(name, |n| n.1);
                let name = name.split('(').next().unwrap_or(name).to_lowercase();
                let first = out.entry(name).or_insert_with(|| path.clone());
                if (k, &path) < (media(first).unwrap_or(k), first) {
                    *first = path;
                }
            }
        }
    }
    out
}

pub const NOT_UTF8: &str = "isn't UTF-8 text. Save it again and choose UTF-8 as the encoding";

pub fn say(path: &Path, e: &std::io::Error) -> String {
    let path = show(path);
    match e.kind() {
        ErrorKind::NotFound => format!("there's no file or folder called `{path}`"),
        ErrorKind::PermissionDenied => format!("no permission for `{path}`"),
        ErrorKind::InvalidData => format!("`{path}` {NOT_UTF8}"),
        _ => format!("`{path}`: {e}"),
    }
}

/// A path for a message, with `/` on every system.
pub fn show(path: &Path) -> String {
    let s = path.display().to_string();
    if cfg!(windows) { plain(&s) } else { s }
}

/// A Windows path as people write it. One Windows has looked up starts `\\?\`.
fn plain(path: &str) -> String {
    let s = path.replace('\\', "/");
    match (s.strip_prefix("//?/UNC/"), s.strip_prefix("//?/")) {
        (Some(share), _) => format!("//{share}"),
        (_, Some(rest)) => rest.to_string(),
        _ => s,
    }
}

/// The one full path of a file. A file that isn't on the disk yet is found by
/// its folder, so it still matches a path that was looked up.
pub fn real(path: &Path) -> PathBuf {
    let beside = || {
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        Some(dir.canonicalize().ok()?.join(path.file_name()?))
    };
    path.canonicalize().ok().or_else(beside).unwrap_or_else(|| path.to_path_buf())
}

/// Standard output, which `-` names too, or a file that's either all there or as it was.
pub fn write(out: Option<&Path>, bytes: &[u8]) -> Result<(), String> {
    let Some(path) = out.filter(|p| *p != Path::new("-")) else {
        let mut o = std::io::stdout().lock();
        return match o.write_all(bytes).and_then(|_| o.flush()) {
            // Whoever was reading has seen enough.
            Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(()),
            r => r.map_err(|e| e.to_string()),
        };
    };
    // A link keeps pointing at the same file.
    let path = &path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let old = std::fs::metadata(path).ok();
    put(path, bytes, old)
}

/// Writes a file whose name came from a document. If there's a link by that
/// name, the file takes its place, so nothing outside the folder changes.
pub fn write_here(path: &Path, bytes: &[u8]) -> Result<(), String> {
    put(path, bytes, std::fs::symlink_metadata(path).ok().filter(|m| !m.is_symlink()))
}

fn put(path: &Path, bytes: &[u8], old: Option<std::fs::Metadata>) -> Result<(), String> {
    if old.as_ref().is_some_and(|m| m.is_dir()) {
        return Err(format!("`{}` is a folder", path.display()));
    }
    if old.as_ref().is_some_and(|m| !m.is_file()) {
        return std::fs::write(path, bytes).map_err(|e| say(path, &e)); // such as /dev/null
    }
    let name = path.file_name().ok_or_else(|| format!("`{}` isn't a file name", path.display()))?.to_string_lossy();
    let temp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let done = (|| {
        let mut how = std::fs::OpenOptions::new();
        how.write(true).create_new(true);
        // A file kept private stays so while it's being replaced.
        #[cfg(unix)]
        if old.is_some() {
            std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
        }
        let mut f = how.open(&temp)?;
        f.write_all(bytes)?;
        if let Some(m) = old {
            f.set_permissions(m.permissions())?;
        }
        drop(f);
        std::fs::rename(&temp, path)
    })();
    done.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        say(path, &e)
    })
}

/// The way from a folder to a file, with `/` on every system.
pub fn relative(from: &Path, to: &Path) -> String {
    let flat = |p: &Path| {
        let mut out: Vec<String> = Vec::new();
        // An empty path is this folder, which `absolute` won't take.
        for c in std::path::absolute(Path::new(".").join(p)).unwrap_or_else(|_| p.to_path_buf()).components() {
            match c {
                Component::ParentDir => drop(out.pop()),
                Component::CurDir => {}
                c => out.push(c.as_os_str().to_string_lossy().into_owned()),
            }
        }
        out
    };
    let (a, b) = (flat(from), flat(to));
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let up = std::iter::repeat_n("..".to_string(), a.len() - same);
    up.chain(b[same..].iter().cloned()).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_paths_read_as_written() {
        for (path, want) in [(r"sub\a.mermarch", "sub/a.mermarch"), (r"\\?\C:\w\a", "C:/w/a"), (r"\\?\UNC\host\w", "//host/w"), ("a/b", "a/b")] {
            assert_eq!(plain(path), want);
        }
    }

    #[test]
    fn files_not_saved_yet_have_a_full_path() {
        let here = Path::new(".").canonicalize().unwrap();
        for new in ["new.mermarch", "./new.mermarch", "src/../new.mermarch"] {
            assert_eq!(real(Path::new(new)), here.join("new.mermarch"));
        }
    }

    #[test]
    fn ways_between_folders() {
        for (from, to, want) in [("a/b", "a/c/x.svg", "../c/x.svg"), (".", "d/x", "d/x"), ("a/../b", "b/x", "x"), ("", "x", "x")] {
            assert_eq!(relative(Path::new(from), Path::new(to)), want);
        }
    }
}
