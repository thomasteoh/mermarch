//! Lines side by side in one gap, and the order that crosses them least.

/// One line, or several that share a trunk. `before` and `after` hold where it
/// leaves towards either side.
pub struct Strand {
    pub lo: f64,
    pub hi: f64,
    pub before: Vec<f64>,
    pub after: Vec<f64>,
    pub level: usize,
}

impl Default for Strand {
    fn default() -> Self {
        Self { lo: f64::INFINITY, hi: f64::NEG_INFINITY, before: vec![], after: vec![], level: 0 }
    }
}

impl Strand {
    pub fn join(&mut self, v: f64, before: bool) {
        (self.lo, self.hi) = (self.lo.min(v), self.hi.max(v));
        if before { self.before.push(v) } else { self.after.push(v) }
    }
}

/// How far apart two strands on one level have to be.
const APART: f64 = 10.0;

/// Orders strands to cross as little as possible, then lets strands that never
/// meet share a level. Returns the number of levels.
pub fn arrange(list: &mut [Strand]) -> usize {
    for s in list.iter_mut() {
        s.before.sort_by(f64::total_cmp);
        s.after.sort_by(f64::total_cmp);
    }
    // Strands that can't meet, even through others, are settled on their own.
    let mut along: Vec<usize> = (0..list.len()).collect();
    along.sort_by(|&a, &b| list[a].lo.total_cmp(&list[b].lo));
    let mut levels = 0;
    let mut group: Vec<usize> = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for i in along {
        if !group.is_empty() && list[i].lo >= end + APART {
            levels = levels.max(settle(list, std::mem::take(&mut group)));
            end = f64::NEG_INFINITY;
        }
        end = end.max(list[i].hi);
        group.push(i);
    }
    levels.max(settle(list, group))
}

fn settle(list: &mut [Strand], mut group: Vec<usize>) -> usize {
    group.sort_unstable();
    let k = group.len();
    let within = |v: &[f64], s: &Strand| {
        let (lo, hi) = (s.lo + 0.1, s.hi - 0.1);
        if v.len() <= 8 { v.iter().filter(|&&x| x > lo && x < hi).count() } else { v.partition_point(|&x| x < hi).saturating_sub(v.partition_point(|&x| x <= lo)) }
    };
    // How many more crossings there are with the first of a pair after the
    // second than before it.
    let mut gain = vec![0i32; k * k];
    for i in 0..k {
        for j in i + 1..k {
            let (a, b) = (&list[group[i]], &list[group[j]]);
            if a.lo < b.hi && b.lo < a.hi {
                let more = (within(&b.after, a) + within(&a.before, b)) as i32 - (within(&a.after, b) + within(&b.before, a)) as i32;
                gain[i * k + j] = more;
                gain[j * k + i] = -more;
            }
        }
    }
    let mut order: Vec<usize> = (0..k).collect();
    // A few passes are enough in practice. Huge groups get fewer, so time stays
    // in check.
    for _ in 0..(8_000_000 / (k * k).max(1)).clamp(1, 20) {
        let mut moved = false;
        for x in 0..k {
            let at = order.iter().position(|&o| o == x).unwrap_or(0);
            let row = &gain[x * k..(x + 1) * k];
            // Crossings, counted from what being first would give.
            let (mut sum, mut best, mut spot, mut here) = (0, i32::MAX, at, 0);
            let mut p = 0;
            for &o in &order {
                if o == x {
                    continue;
                }
                if p == at {
                    here = sum;
                }
                if sum < best {
                    (best, spot) = (sum, p);
                }
                sum += row[o];
                p += 1;
            }
            if p == at {
                here = sum;
            }
            if sum < best {
                (best, spot) = (sum, p);
            }
            if best < here {
                order.remove(at);
                order.insert(spot, x);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let mut levels = 0;
    for n in 0..k {
        let s = group[order[n]];
        let level = order[..n].iter().map(|&o| &list[group[o]]).filter(|o| o.lo < list[s].hi + APART && list[s].lo < o.hi + APART).map(|o| o.level + 1).max().unwrap_or(0);
        list[s].level = level;
        levels = levels.max(level + 1);
    }
    levels
}
