//! Draws a scene. Nothing here decides where anything goes.

mod colour;
mod draw;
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

pub use draw::{Drawing, Options, draw, shown};
pub use fonts::Faces;
pub use mermaid::mermaid;
pub use pictures::{Icons, NoIcons, Picture};
pub use svg::{Drawn, Missing, Setup, Sheet, stroke, svg};
