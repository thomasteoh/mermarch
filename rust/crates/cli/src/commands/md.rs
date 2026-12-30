use super::{Command, Outcome};
use crate::args::Options;
use crate::draw::{Format, How, Piece, picture, shown};
use crate::files::{Folder, relative, write, write_here};
use crate::project::Project;
use crate::report::Report;
use mermarch_core::{Diagnostic, Span, kinds::closest, register, theme::dress};
use mermarch_markdown::{Block, Cited, Settings, frame, mermaid, picture as image, read, sources};
use mermarch_render::many::many;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const COMMAND: Command = Command { name: "md", takes: "FILE [-o OUT]", about: "replace mermarch blocks in Markdown", run };

/// What takes a block's place, and the files that go with it.
#[derive(Default)]
struct Done {
    text: String,
    files: Vec<(String, Vec<u8>)>,
    problems: Vec<Diagnostic>,
}

struct Job<'a> {
    p: &'a Project,
    o: &'a Options,
    format: Format,
    settings: Settings,
    /// The way to the pictures from the finished document.
    way: String,
}

fn run(o: &Options) -> Outcome {
    let p = Project::open(o.file("md")?, o)?;
    let settings = Settings::of(p.source.trim_start_matches('\n'));
    let format = Format::read(o.format.as_deref().or(settings.format.as_deref()).unwrap_or("svg"))?;
    let mut report = Report::default();
    let doc = match read(&p.source) {
        Ok(d) => d,
        Err(e) => {
            report.add([Diagnostic::error("E106", &Span { line: e.0 as u32, col: 1, ..Default::default() }, "this mermarch block is never closed")]);
            return Ok(report.finish(&p, o.json));
        }
    };
    let home = o.out.as_deref().and_then(Path::parent).map(PathBuf::from).unwrap_or_default();
    let assets = o.assets.clone().unwrap_or_else(|| home.join("diagrams"));
    let job = Job { p: &p, o, format, settings, way: relative(&home, &assets) };
    let names = names(&doc.blocks);
    let done = many(doc.blocks.len(), |i| job.block(&doc.blocks[i], &names[i]));

    let (mut answers, mut files) = (Vec::new(), Vec::new());
    for d in done {
        answers.push(d.text);
        files.extend(d.files);
        report.add(d.problems);
    }
    // Nothing is written until every block is right.
    if !report.tell(&p, o, "md") {
        return Ok(false);
    }
    if !files.is_empty() {
        std::fs::create_dir_all(&assets).map_err(|e| crate::files::say(&assets, &e))?;
        // Nobody named this folder, so it has to be where it looks to be.
        if o.assets.is_none() && !Folder::new(&assets)?.path().starts_with(Folder::new(&home)?.path()) {
            return Err(format!("`{}` is a link to another folder. If that's where the drawings go, name it with `--assets`", crate::files::show(&assets)));
        }
    }
    for (name, bytes) in files {
        write_here(&assets.join(name), &bytes)?;
    }
    // `--line` padded the source, and the document shouldn't keep that.
    write(o.out.as_deref(), &doc.fill(&answers).as_bytes()[o.line - 1..]).map(|_| true)
}

/// A file name for each block, from its id or its text. Two ids can come out
/// the same, so a later one gets a number.
fn names(blocks: &[Block]) -> Vec<String> {
    let mut seen: BTreeMap<String, Vec<&Block>> = BTreeMap::new();
    blocks
        .iter()
        .map(|b| {
            let name = if b.id.is_empty() { format!("diagram-{:012x}", mark(&b.source)) } else { b.id.replace([':', '/'], "-") };
            let same = seen.entry(name.clone()).or_default();
            let at = same.iter().position(|x| x.source == b.source && x.attr("view") == b.attr("view")).unwrap_or(same.len());
            if at == same.len() {
                same.push(b);
            }
            if at == 0 { name } else { format!("{name}-{}", at + 1) }
        })
        .collect()
}

/// The first 48 bits of an FNV-1a hash. It only has to stay the same from one
/// run to the next.
fn mark(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)) >> 16
}

impl Job<'_> {
    fn block(&self, b: &Block, name: &str) -> Done {
        // Blank lines in front, so a message gives the line in the document.
        let source = "\n".repeat(b.line - 1) + &b.source;
        let what = Piece { source: &source, view: b.attr("view") };
        let c = self.p.compile_part(what.source, what.view);
        let at = Span { line: b.line as u32 - 1, col: 1, ..Default::default() };
        // A problem with the block as a whole points at its first line.
        let above = |d: &Diagnostic| d.at.line == 0 || (d.at.line < at.line && self.p.show(&d.at.file) == self.p.shown);
        let place = |list: Vec<Diagnostic>| list.into_iter().map(|d| if above(&d) { Diagnostic { at: at.clone(), ..d } } else { d }).collect::<Vec<_>>();
        let mut out = Done { problems: place(c.problems.clone()), ..Default::default() };
        const KNOWN: [&str; 6] = ["caption", "width", "height", "view", "table", "interactive"];
        for name in b.attrs.keys().filter(|n| !KNOWN.contains(&n.as_str())) {
            // Other tools have attributes of their own.
            if let Some(near) = closest(name, KNOWN) {
                out.problems.push(Diagnostic::warning("W102", &at, format!("a block has no `{name}` attribute")).suggest(Some(near)));
            }
        }
        if c.failed() {
            return out;
        }
        if let Some(t) = b.attr("table").filter(|t| !t.is_empty()) {
            match register::table(&c.model, t) {
                Ok(s) => out.text = s,
                Err(e) => out.problems.push(Diagnostic::error("E205", &at, e)),
            }
            return out;
        }
        let how = How { format: self.format, hops: self.o.hops, no_refs: true, strict: false, output: None };
        let (bytes, bad) = picture(self.p, &c, what, how);
        out.problems.extend(place(bad));
        let Some(bytes) = bytes else { return out };
        let file = |ending: &str| format!("{name}.{ending}");
        let path = |f: &str| if self.way.is_empty() { f.to_string() } else { format!("{}/{f}", self.way) };
        let mine = file(self.format.ending());
        out.text = match self.format {
            Format::Mermaid => mermaid(b, &String::from_utf8_lossy(&bytes)),
            Format::Html => frame(b, &path(&mine)),
            _ => image(b, &path(&mine)),
        };
        if self.format != Format::Mermaid {
            out.files.push((mine, bytes));
        }
        if self.format == Format::Html {
            return out; // the page lists its own references
        }
        let mut m = shown(&c.model);
        if let Ok(t) = self.p.theme(&c.model) {
            dress(&mut m, &t);
        }
        out.text += &sources(&m.cited().iter().map(|r| Cited { mark: &r.letter, text: &r.raw, url: &r.link }).collect::<Vec<_>>());
        // Most places that show Markdown drop frames, so a still picture stays
        // and a link opens the page.
        if self.settings.live(b) && self.format != Format::Mermaid {
            let (page, bad) = picture(self.p, &c, what, How { format: Format::Html, ..how });
            out.problems.extend(place(bad));
            if let Some(page) = page {
                out.text += &format!("\n\n[Open the interactive version](<{}>)", path(&file("html")));
                out.files.push((file("html"), page));
            }
        }
        out
    }
}
