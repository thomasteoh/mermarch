//! Fits blocks of different sizes into an area the shape of a page.

/// Widths to try. More would rarely find a better fit.
const TRIES: usize = 48;

/// The top left corner of each block. The tallest are placed first, and those
/// of one height stay in the order they came, so the same blocks always end up
/// in the same places.
pub fn pack(blocks: &[(f64, f64)], gap: f64, page: (f64, f64)) -> Vec<(f64, f64)> {
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by(|&a, &b| blocks[b].1.total_cmp(&blocks[a].1).then(a.cmp(&b)));
    let widest = blocks.iter().fold(0.0f64, |w, b| w.max(b.0));
    let all: f64 = blocks.iter().map(|b| b.0 + gap).sum::<f64>() - gap;
    // The width at which the area alone would be the shape of the page.
    let area: f64 = blocks.iter().map(|b| (b.0 + gap) * (b.1 + gap)).sum();
    let likely = (area * page.0 / page.1).sqrt();
    let most = all.min(likely * 2.0).max(widest);
    let mut best: Option<(f64, Vec<(f64, f64)>)> = None;
    for k in 0..=TRIES {
        let room = widest + (most - widest) * k as f64 / TRIES as f64;
        let (at, (w, h)) = shelve(blocks, &order, gap, room);
        let fit = (page.0 / w.max(1.0)).min(page.1 / h.max(1.0));
        if best.as_ref().is_none_or(|b| fit > b.0 * 1.001) {
            best = Some((fit, at));
        }
    }
    best.map_or_else(Vec::new, |b| b.1)
}

/// Puts each block as high as it goes within a width, then as far left.
fn shelve(blocks: &[(f64, f64)], order: &[usize], gap: f64, room: f64) -> (Vec<(f64, f64)>, (f64, f64)) {
    let mut at = vec![(0.0, 0.0); blocks.len()];
    let mut size = (0.0f64, 0.0f64);
    // Where the free space starts below each stretch: left, right, height.
    let mut line: Vec<(f64, f64, f64)> = vec![(0.0, room + gap, 0.0)];
    for &b in order {
        let (w, h) = (blocks[b].0 + gap, blocks[b].1 + gap);
        let mut spot = (f64::MAX, 0.0);
        for (i, s) in line.iter().enumerate() {
            if s.0 + w > room + gap + 0.01 {
                break;
            }
            let y = line[i..].iter().take_while(|t| t.0 < s.0 + w - 0.01).fold(0.0f64, |y, t| y.max(t.2));
            if y < spot.0 {
                spot = (y, s.0);
            }
        }
        let (y, x) = spot;
        at[b] = (x, y);
        size = (size.0.max(x + w - gap), size.1.max(y + h - gap));
        let mut next: Vec<(f64, f64, f64)> = Vec::with_capacity(line.len() + 2);
        next.extend(line.iter().filter(|s| s.0 < x).map(|s| (s.0, s.1.min(x), s.2)));
        next.push((x, x + w, y + h));
        next.extend(line.iter().filter(|s| s.1 > x + w).map(|s| (s.0.max(x + w), s.1, s.2)));
        line = next;
    }
    (at, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_fill_a_page_without_touching() {
        let blocks: Vec<(f64, f64)> = (0..60).map(|i| (100.0 + (i * 37 % 5) as f64 * 40.0, 60.0 + (i * 53 % 7) as f64 * 50.0)).collect();
        let at = pack(&blocks, 40.0, (600.0, 800.0));
        assert_eq!(at, pack(&blocks, 40.0, (600.0, 800.0)));
        let (mut w, mut h, mut area) = (0.0f64, 0.0f64, 0.0);
        for (i, (&(x, y), b)) in at.iter().zip(&blocks).enumerate() {
            (w, h, area) = (w.max(x + b.0), h.max(y + b.1), area + (b.0 + 40.0) * (b.1 + 40.0));
            for (&(u, v), c) in at[..i].iter().zip(&blocks) {
                assert!(x + b.0 + 39.9 < u || u + c.0 + 39.9 < x || y + b.1 + 39.9 < v || v + c.1 + 39.9 < y);
            }
        }
        assert!((0.6..0.95).contains(&(w / h)), "{w} by {h}");
        assert!(area / (w * h) > 0.8, "{}", area / (w * h));
        assert_eq!(pack(&[], 40.0, (600.0, 800.0)), []);
        assert_eq!(pack(&[(9.0, 9.0)], 40.0, (600.0, 800.0)), [(0.0, 0.0)]);
    }
}
