//! Sums on `#RRGGBB` colours.

fn parts(c: &str) -> [f64; 3] {
    let v = c.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0);
    [16, 8, 0].map(|s| (v >> s & 255) as f64)
}

fn light(c: &str) -> f64 {
    let [r, g, b] = parts(c).map(|v| {
        let s = v / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// 1 for the same colour, up to 21 for black on white.
pub fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (light(a), light(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Moves a colour part of the way towards another.
pub fn mix(a: &str, b: &str, part: f64) -> String {
    let (p, q) = (parts(a), parts(b));
    let [r, g, b] = [0, 1, 2].map(|i| (p[i] + (q[i] - p[i]) * part).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}
