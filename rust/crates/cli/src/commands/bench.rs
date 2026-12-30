use super::{Command, Outcome};
use crate::args::Options;
use crate::draw::{named, shown};
use crate::project::Project;
use crate::report::Report;
use mermarch_core::{ROOT, theme::dress};
use mermarch_layout::arrange;
use mermarch_render::html::{Page, html};
use mermarch_render::{Faces, Setup, pixels, svg};
use serde_json::json;
use std::collections::BTreeMap;
use std::time::Instant;

pub const COMMAND: Command = Command { name: "bench", takes: "FILE", about: "time each step", run };

fn run(o: &Options) -> Outcome {
    let p = Project::open(o.file("bench")?, o)?;
    let c = p.compile();
    let mut report = Report::default();
    report.add(c.problems.clone());
    let theme = p.theme(&c.model).map_err(|bad| report.add(bad)).ok();
    if !report.tell(&p, o, "bench") {
        return Ok(false);
    }
    let Some(t) = theme else { return Ok(false) };
    let faces = Faces::new(&t);
    let setup = Setup::new(&t, &faces, &p);
    let mut v = shown(&c.model);
    dress(&mut v, &t);
    let s = arrange(&v, &faces, t.compact).map_err(|e| e.to_string())?;
    let d = svg(&s, &setup).svg;
    let views = named(&p, &c, &p.source, None).unwrap_or_default();
    let page = Page { theme: &t, icons: &p, hops: o.hops, named: &views, opens: o.view.as_deref() };
    let size = html(&c, &page).map_or(0, |h| h.0.len());
    let sizes = json!({ "elements": v.walk(ROOT).len(), "connections": v.edges.len(), "svg_bytes": d.len(), "html_bytes": size });
    let before = o.against.as_deref().map(saved).transpose()?;
    let mut slower = vec![];
    let mut times: Vec<(String, f64)> = vec![];
    let mut say = |what: &str, f: &mut dyn FnMut()| {
        let mut t = middle(f);
        if let Some(was) = before.as_ref().and_then(|b| b["ms"][what].as_f64()) {
            // Another program can slow one try, so a slow step gets more.
            for _ in 0..TRIES {
                if !too_slow(was, t) {
                    break;
                }
                t = t.min(middle(f));
            }
            if too_slow(was, t) {
                slower.push(format!("{what} takes {t:.3} ms, and it took {was:.3} ms"));
            }
        }
        times.push((what.into(), t));
    };
    say("compile", &mut || drop(p.compile()));
    say("view", &mut || drop(shown(&c.model)));
    say("arrange", &mut || drop(arrange(&v, &faces, t.compact)));
    say("svg", &mut || drop(svg(&s, &setup)));
    say("html", &mut || drop(html(&c, &page)));
    say("pdf", &mut || drop(pixels::pdf(&d, &pixels::Print { scale: 1.0, ..Default::default() })));
    if s.width * s.height < 4e6 {
        say("png", &mut || drop(pixels::png(&d, &pixels::Png::default())));
    }
    if o.facts {
        println!("{}", json!({ "sizes": sizes, "ms": times.into_iter().collect::<BTreeMap<_, _>>() }));
        return verdict(&slower);
    }
    println!("{} elements, {} connections, {} KB of SVG, {} KB of HTML", sizes["elements"], sizes["connections"], d.len() / 1024, size / 1024);
    times.iter().for_each(|(what, t)| println!("{what:8} {:9.3} ms", t));
    verdict(&slower)
}

const TRIES: usize = 4;

/// Over 10% slower, and by more than a clock and a busy machine can explain.
fn too_slow(was: f64, now: f64) -> bool {
    now > was * 1.1 && now - was > 0.05
}

fn saved(path: &std::path::Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    serde_json::from_str::<serde_json::Value>(&text).ok().filter(|v| v["ms"].is_object()).ok_or_else(|| format!("{} isn't a result saved from `bench --json`", path.display()))
}

fn verdict(slower: &[String]) -> Outcome {
    if slower.is_empty() { Ok(true) } else { Err(format!("over 10% slower: {}", slower.join("; "))) }
}

/// The middle of several runs, in milliseconds.
fn middle(f: &mut dyn FnMut()) -> f64 {
    let mut t: Vec<f64> = Vec::new();
    let start = Instant::now();
    while t.len() < 5 || (start.elapsed().as_millis() < 500 && t.len() < 500) {
        let s = Instant::now();
        f();
        t.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

#[cfg(test)]
mod tests {
    #[test]
    fn ten_per_cent_is_the_limit() {
        assert!(!super::too_slow(10.0, 10.9));
        assert!(super::too_slow(10.0, 11.1));
        assert!(!super::too_slow(0.1, 0.14));
    }
}
