//! Options, which any command takes and can come before or after the files.

use crate::output::{self, Output};
use mermarch_core::kinds::closest;
use std::path::PathBuf;

pub const HELP: &str = "  -o OUT             output file, standard output if not set
  --format F         svg, png, pdf, html or mermaid, taken from -o if not set
  --theme T          clean, dark, print, blueprint, soft or a theme file, wins over the drawing's own
  --dir D            folder that includes are read from, the file's folder if not set
  --assets D         md only, folder for images, `diagrams` beside the output if not set
  --name N           name shown in error messages when reading standard input
  --line N           line number of the first line, for error messages
  --hops N           html only, how many steps a focus view shows, 3 if not set
  --no-refs          leave the list of references off, for a document that prints its own
  --view NAME        draw this named view of the file
  --env NAME         draw this environment of the design
  --standalone       render only, add the title, caption, footer and a border
  --border B         on or off, for a standalone picture
  --legend L         render only, bottom, top, left, right or none
  --background B     render only, none for see-through, paper, or a colour such as \"#F4F6F8\"
  --size S           render only, a4, a3-landscape, 1600, 1600x900, 160mm or 160x90mm
  --density N        png only, dots per inch, 300 for a size on paper if not set
  --text T           pdf only, letters you can select, or outlines
  --today DATE       the date to judge due dates by, such as 2026-12-25
  --strict           treat warnings as errors
  --against FILE     bench only, fail if a step is over 10% slower than in this saved --json
  --check            fmt only, say whether files are formatted and change nothing
  --port N           serve only, a free port is picked if not set
  --json             print what a command finds as JSON, and its problems too
  --problems json    report problems as one JSON list, for tools
";

/// A bigger number than any file has. It becomes blank lines.
const MOST_LINES: usize = 1_000_000;

#[derive(Clone, Default, Debug)]
pub struct Options {
    pub files: Vec<String>,
    pub out: Option<PathBuf>,
    pub format: Option<String>,
    pub theme: Option<String>,
    pub against: Option<PathBuf>,
    pub dir: Option<PathBuf>,
    pub assets: Option<PathBuf>,
    pub name: Option<String>,
    pub line: usize,
    pub hops: usize,
    pub no_refs: bool,
    /// Problems as JSON.
    pub json: bool,
    /// Everything else a command prints as JSON as well.
    pub facts: bool,
    pub view: Option<String>,
    pub env: Option<String>,
    pub today: Option<String>,
    pub strict: bool,
    pub check: bool,
    pub port: u16,
    pub output: Output,
}

impl Options {
    /// Takes `--name value`, `--name=value` and the same with one dash.
    pub fn read(args: &[String]) -> Result<Self, String> {
        let mut o = Options { line: 1, ..Default::default() };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if a == "--" {
                o.files.extend(it.cloned());
                break;
            }
            let Some(flag) = a.strip_prefix("--").or(a.strip_prefix('-')).filter(|f| !f.is_empty()) else {
                o.files.push(a.clone()); // `-` is standard input
                continue;
            };
            let (flag, given) = flag.split_once('=').map_or((flag, None), |(f, v)| (f, Some(v.to_string())));
            let switch = match flag {
                "no-refs" => Some(&mut o.no_refs),
                "strict" => Some(&mut o.strict),
                "json" => Some(&mut o.facts),
                "check" => Some(&mut o.check),
                "standalone" => {
                    o.output.set("standalone", given.as_deref().unwrap_or("true"))?;
                    continue;
                }
                _ => None,
            };
            if let Some(switch) = switch {
                *switch = given.is_none_or(|v| v != "false");
                continue;
            }
            const FLAGS: [&str; 18] =
                ["o", "format", "theme", "dir", "assets", "name", "line", "hops", "problems", "no-refs", "view", "env", "today", "strict", "check", "port", "json", "against"];
            let page = output::FLAGS.into_iter().find(|f| *f == flag);
            if !FLAGS.contains(&flag) && page.is_none() {
                let hint = closest(flag, FLAGS.into_iter().chain(output::FLAGS).filter(|f| f.len() > 1)).map_or(String::new(), |c| format!(", did you mean `--{c}`?"));
                return Err(format!("there's no option called `{a}`{hint}"));
            }
            let v = given.or_else(|| it.next().cloned()).ok_or_else(|| format!("`{a}` needs a value after it"))?;
            if let Some(page) = page {
                o.output.set(page, &v)?;
                continue;
            }
            let number = |most: usize| v.parse::<usize>().ok().filter(|n| *n <= most).ok_or_else(|| format!("`{a}` needs a whole number, not `{v}`"));
            match flag {
                "o" => o.out = Some(v.into()),
                "format" => o.format = Some(v),
                "theme" => o.theme = Some(v),
                "dir" => o.dir = Some(v.into()),
                "assets" => o.assets = Some(v.into()),
                "name" => o.name = Some(v),
                "line" => o.line = number(MOST_LINES)?.max(1),
                "hops" => o.hops = number(1000)?,
                "view" => o.view = Some(v),
                "against" => o.against = Some(v.into()),
                "env" => o.env = Some(v),
                "today" if is_date(&v) => o.today = Some(v),
                "today" => return Err(format!("`{a}` needs a date such as 2026-12-25, not `{v}`")),
                "port" => o.port = number(65535)? as u16,
                _ => o.json = v == "json" || (v != "text" && return Err(format!("`--problems` can be json or text, not `{v}`"))),
            }
        }
        o.json |= o.facts;
        Ok(o)
    }

    /// The one file a command works on.
    pub fn file(&self, command: &str) -> Result<&str, String> {
        match &self.files[..] {
            [f] => Ok(f),
            [] => Err(format!("`{command}` needs a file, or - to read standard input")),
            _ => Err(format!("`{command}` takes one file")),
        }
    }
}

/// Year, month and day, with a day that the month has.
fn is_date(s: &str) -> bool {
    let n: Vec<u32> = s.split('-').filter_map(|p| p.parse().ok()).collect();
    let [y, m, d] = n[..] else { return false };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    s.len() == 10 && s.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() }) && (1..=days).contains(&d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> Result<Options, String> {
        Options::read(&s.split(' ').map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn options_go_anywhere() {
        let o = read("a.mermarch -o b.svg --theme=dark -hops 2 --no-refs --problems json -").unwrap();
        assert_eq!((o.files, o.out, o.theme.as_deref(), o.hops, o.no_refs, o.json), (vec!["a.mermarch".into(), "-".into()], Some("b.svg".into()), Some("dark"), 2, true, true));
        assert_eq!(read("-- --theme").unwrap().files, ["--theme"]);
    }

    #[test]
    fn faults_say_what_to_do() {
        for (args, want) in [
            ("--them dark", "did you mean `--theme`?"),
            ("-o", "needs a value"),
            ("--line x", "whole number"),
            ("--line 99999999", "whole number"),
            ("--problems xml", "json or text"),
            ("--today 2026-02-29", "a date such as"),
            ("--today 26-1-1", "a date such as"),
            ("--port 70000", "whole number"),
            ("--legend rihgt", "did you mean `right`?"),
            ("--border yes", "on or off"),
            ("--background white", "a colour such as"),
            ("--density 5", "from 30 to 1200"),
            ("--density nan", "from 30 to 1200"),
            ("--text curves", "letters or outlines"),
            ("--sized a4", "did you mean `--size`?"),
        ] {
            assert!(read(args).unwrap_err().contains(want), "{args}");
        }
    }
}
