use crate::Style;
use mermarch_core::kinds::{End, Line, Status, Tone};
use mermarch_core::rich::Run;
use mermarch_core::theme::Paint;
use serde::Serialize;

/// The shape of the scene as JSON.
pub const SCENE_FORMAT: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    /// The smallest one around both.
    pub fn with(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, w: self.right().max(o.right()) - x, h: self.bottom().max(o.bottom()) - y }
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn holds(&self, r: &Rect) -> bool {
        r.x >= self.x && r.y >= self.y && r.right() <= self.right() && r.bottom() <= self.bottom()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ink {
    Ink,
    Muted,
    Badge,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// One line of text, placed by its baseline.
#[derive(Clone, Debug, Serialize)]
pub struct Text {
    pub style: Style,
    pub ink: Ink,
    pub anchor: Anchor,
    pub x: f64,
    pub y: f64,
    /// Degrees it's turned about its own place, clockwise. 0 is level.
    #[serde(skip_serializing_if = "level")]
    pub turn: f64,
    pub text: String,
    /// The same text in styled stretches. Empty when it's all one style.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Run>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Icon {
    pub x: f64,
    pub y: f64,
    /// Its height.
    pub size: f64,
    /// Its width. A wide logo gets a wider slot, and keeps its shape in it.
    pub wide: f64,
    pub glyph: String,
    /// `azure/Key-Vaults`, for a renderer that has the pack.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub vendor: String,
}

/// A picture with a place of its own, which has its proportions.
#[derive(Clone, Debug, Serialize)]
pub struct Image {
    pub rect: Rect,
    pub name: String,
    /// What it shows, for people who can't see it.
    pub alt: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Box {
    pub id: String,
    pub rect: Rect,
    /// On a board or in layers, an outline round the cards of a container that
    /// has a line of its own.
    pub container: bool,
    /// How many containers it's inside.
    pub depth: usize,
    pub planned: bool,
    /// Nobody has checked it yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unconfirmed: bool,
    /// Off the trace that the drawing follows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub faint: bool,
    /// The centre of its question mark.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doubt: Option<Point>,
    pub paint: Paint,
    /// Radius, when it's a hexagon on the map, centred in `rect`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hex: Option<f64>,
    /// The mark of a station on a transit map. The card itself isn't drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<Rect>,
    /// Its territory on the map.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<usize>,
    /// The element a focus view is built around.
    pub root: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<(Tone, Point)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<Icon>,
    /// A large image above the words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<Image>,
    /// A line between the words and the columns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<(Point, f64)>,
    /// Room kept clear of lines behind a container's words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub patches: Vec<Rect>,
    pub texts: Vec<Text>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tip: String,
}

fn level(turn: &f64) -> bool {
    *turn == 0.0
}

/// A stretch that lifts over other lines.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Hop {
    pub segment: usize,
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Tag {
    pub rect: Rect,
    /// The container it sits on, by depth, or none on bare paper.
    pub on: Option<usize>,
    pub text: Text,
    /// Drawn as a numbered badge, with the words in the key.
    pub number: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Route {
    pub from: String,
    pub to: String,
    pub line: Line,
    pub head: End,
    pub tail: End,
    pub both: bool,
    pub weight: u8,
    /// Its volume against the largest in the drawing, 0 to 1.
    pub share: f64,
    pub status: Option<Status>,
    pub points: Vec<Point>,
    /// The middle point is a curve handle, not a corner. A curved line has no
    /// ends drawn: `marks` show its direction, and `head` and `tail` keep the facts.
    pub curved: bool,
    /// The size of the mark that stands for it in a matrix, where `points`
    /// holds only the mark's centre.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<f64>,
    /// The coloured line it belongs to on a transit map. It has no ends drawn,
    /// and can run at 45 degrees.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track: Option<usize>,
    /// The centre of a question mark, when nobody has confirmed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doubt: Option<Point>,
    /// Off the trace that the drawing follows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub faint: bool,
    pub hops: Vec<Hop>,
    /// Marks that repeat the direction, with an angle in degrees.
    pub marks: Vec<(Point, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<Tag>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tip: String,
}

/// What lies behind the cards, in drawing order.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Ground {
    /// A strip for a layer, coloured by the theme, or a neutral panel when
    /// `layer` is empty. The first text takes the layer's ink, the rest are muted.
    Band { rect: Rect, layer: String, texts: Vec<Text> },
    /// A landmass. `cells` are hexagon centres and `coast` its outside edges.
    Region { index: usize, name: String, radius: f64, cells: Vec<Point>, coast: Vec<[Point; 2]> },
    /// Column and territory names. `region` picks the ink.
    Title { text: Text, region: Option<usize> },
    /// Fine lines that guide the eye across a table.
    Rules { lines: Vec<[Point; 2]> },
}

/// A style explained in the legend.
#[derive(Clone, Debug, Serialize)]
pub struct Swatch {
    pub at: Point,
    pub paint: Paint,
    pub text: Text,
}

/// A source listed under the drawing.
#[derive(Clone, Debug, Serialize)]
pub struct Source {
    pub key: String,
    pub link: String,
    /// The letter, the description's lines, then the shortened link if it has one.
    pub texts: Vec<Text>,
}

/// The track that stands for every line with no colour of its own.
pub const OTHERS: usize = 99;

/// Which part of a line a sample explains.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind", content = "is")]
pub enum Part {
    /// The line with its usual arrowhead.
    #[default]
    Whole,
    /// What it ends with.
    End(End),
    /// The mark that stands for it in a matrix.
    Mark,
    /// A coloured line on a transit map.
    Track(usize),
    /// The dashed edge of a planned card or container.
    Card,
    /// The hollow dot of a planned place on a map.
    Place,
    /// The dashed edge of a planned station.
    Stop,
}

/// What the lines mean, under the drawing.
#[derive(Clone, Debug, Serialize)]
pub struct Sample {
    /// The status it explains, in place of the line style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    pub at: Point,
    pub line: Line,
    pub part: Part,
    pub share: f64,
    pub text: Text,
}

#[derive(Clone, Debug, Serialize)]
pub struct Badge {
    pub centre: Point,
    pub number: usize,
    pub texts: Vec<Text>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Warning {
    pub at: mermarch_core::Span,
    pub text: String,
}

/// What a standalone drawing has round it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Sheet {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Rect>,
    /// The line above the footer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<[Point; 2]>,
    pub texts: Vec<Text>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Scene {
    pub format: u32,
    pub title: String,
    pub description: String,
    pub width: f64,
    pub height: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<Image>,
    pub ground: Vec<Ground>,
    pub boxes: Vec<Box>,
    pub routes: Vec<Route>,
    pub key_rule: Option<f64>,
    /// Where the rule starts and ends, when it isn't the whole width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_sides: Option<[f64; 2]>,
    pub key: Vec<Badge>,
    /// The steps of a followed trace, as numbers on the lines.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Badge>,
    pub samples: Vec<Sample>,
    pub swatches: Vec<Swatch>,
    pub sources: Vec<Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Sheet>,
    /// How wide it is without its legend.
    #[serde(skip)]
    pub bare: f64,
    #[serde(skip)]
    pub warnings: Vec<Warning>,
}
