//! What the business's own things have to do with each other. The view has
//! already turned entities into cards, so this only explains the line ends.

use crate::finish::samples;
use crate::scene::*;
use crate::{Failed, Measure, flow};
use mermarch_core::kinds::*;
use mermarch_core::{Model, Span};

pub fn arrange(m: &Model, measure: Measure, small: bool) -> Result<Scene, Failed> {
    let mut s = flow::arrange(m, measure, small)?;
    let words = [(End::Many, "Many at this end"), (End::Bar, "One at this end")];
    let used = words.into_iter().filter(|w| m.edges.iter().any(|e| e.tail == w.0));
    samples(measure, &mut s, used.map(|(e, w)| (Line::Request, Part::End(e), w.to_string())).collect());
    if m.entities.is_empty() {
        let text = "there are no entities, so this view is empty. Define one with `entity customer \"Customer\" { means \"...\" }`".into();
        s.warnings.push(Warning { at: Span::default(), text });
    }
    Ok(s)
}
