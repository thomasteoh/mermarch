//! Draws a scene. Nothing here decides where anything goes.

mod colour;
mod draw;
/// The names of the icons that come with it, sorted.
pub fn icon_names() -> impl Iterator<Item = &'static str> {
    glyphs::GLYPHS.iter().map(|g| g.0)
}

pub mod fonts;
mod glyphs;
pub mod html;
pub mod many;
mod mermaid;
mod pictures;
#[cfg(feature = "pixels")]
pub mod pixels;
mod raster;
mod subset;
mod svg;

pub use draw::{Drawing, Options, draw, draw_at, shown};
pub use fonts::Faces;
pub use mermaid::mermaid;
pub use pictures::{Icons, NoIcons, Picture};
pub use svg::{Drawn, Missing, Setup, Sheet, stroke, svg};
