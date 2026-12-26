use super::{Command, Outcome};
use crate::args::Options;
use crate::files::write;
use crate::project::Project;
use crate::report::Report;
use mermarch_render::{Options as Draw, draw};

pub const COMMAND: Command = Command { name: "scene", takes: "FILE", about: "write every box and line with its position as JSON", run };

fn run(o: &Options) -> Outcome {
    let p = Project::open(o.file("scene")?, o)?;
    let mut c = p.compile();
    if o.no_refs {
        c.model.refs.clear();
    }
    let mut report = Report::default();
    report.add(c.problems.clone());
    let mut scene = None;
    if !c.failed() {
        match p.theme(&c.model) {
            Ok(t) => match draw(&c, &Draw { theme: &t, icons: &p }) {
                Ok(d) => {
                    report.add(d.problems);
                    scene = Some(d.scene);
                }
                Err(e) => report.add([e]),
            },
            Err(bad) => report.add(bad),
        }
    }
    let fine = report.tell(&p, o, "scene");
    let Some(scene) = scene.filter(|_| fine) else { return Ok(false) };
    let json = serde_json::to_string_pretty(&scene).map_err(|e| e.to_string())?;
    write(o.out.as_deref(), (json + "\n").as_bytes()).map(|_| true)
}
