//! Turns a model into a scene: every box, line and word with its position.

mod aside;
mod bare;
mod board;
mod card;
mod cells;
mod concepts;
mod doubt;
pub mod elk;
mod entities;
mod finish;
mod flow;
mod layers;
mod map;
mod matrix;
mod meanings;
mod near;
mod pack;
mod page;
mod pictures;
mod scene;
mod strands;
mod text;
mod trail;
mod transit;

pub use page::{Page, Sides, page};
pub use pictures::pictures;
pub use scene::*;

use mermarch_core::kinds::View;
use mermarch_core::{Model, Run};

/// The type scale. The renderer owns the fonts and says how wide text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// The title of a standalone drawing.
    Page,
    Title,
    Head,
    Text,
    Small,
    Mono,
    Badge,
}

/// Says how wide text is, in CSS pixels.
pub trait Fonts: Sync {
    fn width(&self, style: Style, text: &str) -> f64;
    /// The width of a styled stretch. Bold, code and raised letters differ.
    fn run(&self, style: Style, run: &Run) -> f64;
    /// How wide a picture is for its height. None when there's no such picture.
    fn picture(&self, _name: &str) -> Option<f64> {
        None
    }
}

pub type Measure<'a> = &'a dyn Fonts;

#[derive(Debug)]
pub struct Failed(pub String);

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "layout failed: {}", self.0)
    }
}
impl std::error::Error for Failed {}

/// Arranges what `mermarch_core::view::view` picked. The model isn't changed.
/// `compact` comes from the theme and makes cards smaller.
pub fn arrange(m: &Model, measure: Measure, compact: bool) -> Result<Scene, Failed> {
    let traces = trail::traces(m);
    let follow = m.ask.follow.as_ref().and_then(|n| traces.iter().find(|t| t.name == *n)).map_or(&[][..], |t| &t.steps);
    let all = m;
    let quiet = trail::quiet(m, measure, follow);
    let m = &*quiet;
    let mut s = match m.ask.view {
        Some(View::Layers) => layers::arrange(m, measure, compact),
        Some(View::Map) => map::arrange(m, measure),
        Some(View::Board) => board::arrange(m, measure),
        Some(View::Entities) => entities::arrange(m, measure, compact)?,
        Some(View::Concepts) => concepts::arrange(m, measure, compact)?,
        Some(View::Meaning) => meanings::arrange(m, measure, compact)?,
        Some(View::Matrix) => matrix::arrange(m, measure, trail::most(follow)),
        Some(View::Transit) => transit::arrange(m, measure, compact, &traces),
        Some(View::Flow) | None => flow::arrange(m, measure, compact)?,
    };
    trail::mark(&mut s, all, measure, follow);
    doubt::mark(&mut s, m, measure);
    aside::place(&mut s, m, measure);
    pictures::left_out(&mut s, m, measure);
    pictures::logo(&mut s, m, measure);
    pictures::describe(&mut s);
    Ok(s)
}
