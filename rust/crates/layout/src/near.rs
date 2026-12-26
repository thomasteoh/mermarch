//! Looks things up by where they are, so nothing is compared with everything.

use crate::scene::Rect;

const CELL: f64 = 96.0;
/// A drawing far larger than this gets bigger squares, not more of them.
const MOST: usize = 1 << 16;

const END: u32 = u32::MAX;

pub struct Near {
    step: f64,
    cols: usize,
    rows: usize,
    /// The first and last link of each square's chain.
    cells: Vec<(u32, u32)>,
    /// A rectangle and the next link.
    links: Vec<(u32, u32)>,
    rects: Vec<Rect>,
}

impl Near {
    /// Covers a drawing of this size. Anything outside goes in the edge squares.
    pub fn new(w: f64, h: f64) -> Self {
        let (w, h) = (w.clamp(1.0, 1e9), h.clamp(1.0, 1e9));
        let step = CELL.max((w * h / MOST as f64).sqrt()).max(w.max(h) / MOST as f64);
        let (cols, rows) = ((w / step) as usize + 1, (h / step) as usize + 1);
        Self { step, cols, rows, cells: vec![(END, END); cols * rows], links: vec![], rects: vec![] }
    }

    fn reach(&self, r: &Rect) -> (usize, usize, usize, usize) {
        let at = |v: f64, most: usize| ((v / self.step).max(0.0) as usize).min(most - 1);
        (at(r.x, self.cols), at(r.right(), self.cols), at(r.y, self.rows), at(r.bottom(), self.rows))
    }

    pub fn add(&mut self, r: Rect) {
        let id = self.rects.len() as u32;
        let (x0, x1, y0, y1) = self.reach(&r);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (link, cell) = (self.links.len() as u32, &mut self.cells[y * self.cols + x]);
                if cell.0 == END {
                    cell.0 = link;
                } else {
                    self.links[cell.1 as usize].1 = link;
                }
                cell.1 = link;
                self.links.push((id, END));
            }
        }
        self.rects.push(r);
    }

    pub fn rect(&self, i: usize) -> &Rect {
        &self.rects[i]
    }

    /// Visits everything that comes within `by` of `r`, once each, until `see`
    /// says to stop.
    pub fn each(&self, r: &Rect, by: f64, mut see: impl FnMut(usize) -> bool) {
        let wide = Rect { x: r.x - by, y: r.y - by, w: r.w + 2.0 * by, h: r.h + 2.0 * by };
        let (x0, x1, y0, y1) = self.reach(&wide);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let mut at = self.cells[y * self.cols + x].0;
                while at != END {
                    let (i, next) = self.links[at as usize];
                    at = next;
                    let o = &self.rects[i as usize];
                    if !meets(r, o, by) {
                        continue;
                    }
                    // Something in several squares counts in the first one.
                    let (ox, _, oy, _) = self.reach(o);
                    if (x, y) == (ox.max(x0), oy.max(y0)) && !see(i as usize) {
                        return;
                    }
                }
            }
        }
    }
}

pub fn meets(a: &Rect, b: &Rect, by: f64) -> bool {
    a.x < b.right() + by && b.x < a.right() + by && a.y < b.bottom() + by && b.y < a.bottom() + by
}
