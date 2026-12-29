//! Cuts a TrueType or OpenType font down to the characters a drawing uses.
//!
//! Glyphs keep their numbers and unused outlines become empty. Kerning tables
//! go too, so text is exactly as wide as it was measured.

use std::collections::BTreeSet;
use std::ops::Range;
use ttf_parser::Face;

fn u16_at(d: &[u8], i: usize) -> usize {
    d.get(i..i + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize)
}
fn u32_at(d: &[u8], i: usize) -> usize {
    d.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

fn table<'a>(d: &'a [u8], tag: &[u8]) -> Option<&'a [u8]> {
    let n = u16_at(d, 4);
    (0..n).map(|i| 12 + i * 16).find(|&r| d.get(r..r + 4) == Some(tag)).and_then(|r| d.get(u32_at(d, r + 8)..u32_at(d, r + 8) + u32_at(d, r + 12)))
}

/// Returns None when the font is laid out in a way this doesn't know, so the
/// caller can use the whole file.
pub fn subset(data: &[u8], used: &BTreeSet<char>) -> Option<Vec<u8>> {
    let face = Face::parse(data, 0).ok()?;
    if let Some(cff) = table(data, b"CFF ") {
        return postscript(data, &face, cff, used);
    }
    let (head, loca, glyf) = (table(data, b"head")?, table(data, b"loca")?, table(data, b"glyf")?);
    let long = u16_at(head, 50) == 1;
    let at = |g: usize| if long { u32_at(loca, g * 4) } else { u16_at(loca, g * 2) * 2 };
    let map: Vec<(u32, u16)> = used.iter().filter_map(|&c| face.glyph_index(c).map(|g| (c as u32, g.0))).collect();
    let mut keep = BTreeSet::from([0usize]);
    let mut todo: Vec<usize> = map.iter().map(|m| m.1 as usize).chain([0]).collect::<BTreeSet<_>>().into_iter().collect();
    keep.extend(&todo);
    let mut total = 0;
    while let Some(g) = todo.pop() {
        keep.insert(g);
        let d = glyf.get(at(g)..at(g + 1))?;
        // Outlines never overlap in a real font. A made up one could ask for
        // the same bytes thousands of times.
        total += d.len();
        if total > glyf.len() {
            return None;
        }
        // An accented letter is made of other glyphs.
        if u16_at(d, 0) >= 0x8000 {
            let mut i = 10;
            loop {
                let (flags, part) = (u16_at(d, i), u16_at(d, i + 2));
                if keep.insert(part) {
                    todo.push(part);
                }
                i += 4 + if flags & 1 != 0 { 4 } else { 2 };
                i += if flags & 8 != 0 {
                    2
                } else if flags & 0x40 != 0 {
                    4
                } else if flags & 0x80 != 0 {
                    8
                } else {
                    0
                };
                if flags & 0x20 == 0 || i + 4 > d.len() {
                    break;
                }
            }
        }
    }
    let last = *keep.last()?;
    let (mut new_glyf, mut new_loca, mut hmtx) = (Vec::new(), Vec::new(), Vec::new());
    for g in 0..=last {
        new_loca.extend((new_glyf.len() as u32).to_be_bytes());
        let mut metric = [0u8; 4];
        if keep.contains(&g) {
            new_glyf.extend(glyf.get(at(g)..at(g + 1))?);
            while new_glyf.len() % 4 != 0 {
                new_glyf.push(0);
            }
            let id = ttf_parser::GlyphId(g as u16);
            metric[..2].copy_from_slice(&face.glyph_hor_advance(id).unwrap_or(0).to_be_bytes());
            metric[2..].copy_from_slice(&face.glyph_hor_side_bearing(id).unwrap_or(0).to_be_bytes());
        }
        hmtx.extend(metric);
    }
    new_loca.extend((new_glyf.len() as u32).to_be_bytes());
    let count = (last as u16 + 1).to_be_bytes();
    let edit = |tag: &[u8], at: usize, v: &[u8]| {
        let mut t = table(data, tag)?.to_vec();
        t.get_mut(at..at + v.len())?.copy_from_slice(v);
        Some(t)
    };
    let mut head = edit(b"head", 50, &[0, 1])?;
    head[8..12].fill(0);
    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"OS/2", table(data, b"OS/2")?.to_vec()),
        (b"cmap", cmap(&map)),
        (b"glyf", new_glyf),
        (b"head", head),
        (b"hhea", edit(b"hhea", 34, &count)?),
        (b"hmtx", hmtx),
        (b"loca", new_loca),
        (b"maxp", edit(b"maxp", 4, &count)?),
        (b"name", table(data, b"name")?.to_vec()),
        (b"post", post(data)?),
    ];
    for tag in [b"cvt ", b"fpgm", b"prep"] {
        if let Some(t) = table(data, tag) {
            tables.push((tag, t.to_vec()));
        }
    }
    tables.sort_by_key(|t| *t.0);
    Some(pack([0, 1, 0, 0], &tables))
}

/// The whole font without the tables that move letters closer or join them, as
/// nothing measures those.
pub fn unkerned(data: &[u8]) -> Vec<u8> {
    let n = u16_at(data, 4);
    // Tables that overlap would come out larger than the font.
    if (0..n).map(|i| u32_at(data, 12 + i * 16 + 12)).fold(0usize, usize::saturating_add) > data.len() {
        return data.to_vec();
    }
    let tables: Option<Vec<(&[u8; 4], Vec<u8>)>> = (0..n)
        .map(|i| {
            let r = 12 + i * 16;
            let tag = data.get(r..r + 4)?.first_chunk::<4>()?;
            let at = u32_at(data, r + 8);
            Some((tag, data.get(at..at.checked_add(u32_at(data, r + 12))?)?.to_vec()))
        })
        .collect();
    match (tables, data.first_chunk::<4>()) {
        (Some(mut t), Some(kind)) if t.iter().any(|t| t.0 == b"head" && t.1.len() > 12) => {
            t.retain(|t| ![b"GPOS", b"GSUB", b"kern", b"kerx", b"morx", b"mort"].contains(&t.0));
            pack(*kind, &t)
        }
        _ => data.to_vec(),
    }
}

/// The table of glyph names, without the names.
fn post(data: &[u8]) -> Option<Vec<u8>> {
    let mut post = table(data, b"post")?.get(..32)?.to_vec();
    post[..4].copy_from_slice(&[0, 3, 0, 0]);
    Some(post)
}

/// OpenType fonts keep outlines in one table with places written as numbers in
/// it. Unused outlines shrink to a single byte, and the numbers for whatever
/// came after them are lowered to match.
fn postscript(data: &[u8], face: &Face, cff: &[u8], used: &BTreeSet<char>) -> Option<Vec<u8>> {
    let map: Vec<(u32, u16)> = used.iter().filter_map(|&c| face.glyph_index(c).map(|g| (c as u32, g.0))).collect();
    let keep: BTreeSet<usize> = map.iter().map(|m| m.1 as usize).chain([0]).collect();
    let (_, names) = index(cff, *cff.get(2)? as usize)?;
    let (tops, _) = index(cff, names)?;
    let top = numbers(cff, tops.first()?.clone())?;
    let one = |list: &[Number], op: u16| list.iter().find(|n| n.op == op && n.last).cloned();
    let start = usize::try_from(one(&top, 17)?.value).ok()?;
    let (glyphs, end) = index(cff, start)?;

    let mut shapes: Vec<u8> = Vec::new();
    let mut ends = vec![1u32];
    for (g, r) in glyphs.iter().enumerate() {
        const END: u8 = 14;
        shapes.extend_from_slice(if keep.contains(&g) { cff.get(r.clone())? } else { &[END] });
        ends.push(shapes.len() as u32 + 1);
    }
    let mut list = (glyphs.len() as u16).to_be_bytes().to_vec();
    list.push(4);
    list.extend(ends.iter().flat_map(|e| e.to_be_bytes()));
    list.extend(shapes);
    let gone = (end - start).checked_sub(list.len())?;

    let mut out = cff.to_vec();
    let mut lower = |n: &Number| -> Option<()> {
        let v = usize::try_from(n.value).ok()?;
        if v < end {
            return (v <= start).then_some(());
        }
        rewrite(out.get_mut(n.at.clone())?, (v - gone) as i32)
    };
    // Settings for groups of glyphs are in dictionaries of their own.
    let mut dicts = vec![top.clone()];
    if let Some(n) = one(&top, FD_ARRAY) {
        let (parts, _) = index(cff, usize::try_from(n.value).ok()?)?;
        dicts.extend(parts.into_iter().map(|r| numbers(cff, r)).collect::<Option<Vec<_>>>()?);
    }
    for n in dicts.iter().flatten().filter(|n| n.last) {
        // 15 and 16 name a standard list when they're small.
        if matches!(n.op, 18 | FD_ARRAY | FD_SELECT) || matches!(n.op, 15 | 16) && n.value > 2 {
            lower(n)?;
        }
    }
    // A private dictionary finds its subroutines by distance.
    let mut total = 0;
    for d in &dicts {
        let Some(i) = d.iter().position(|n| n.op == 18 && n.last) else { continue };
        let (size, at) = (usize::try_from(d.get(i.checked_sub(1)?)?.value).ok()?, usize::try_from(d[i].value).ok()?);
        total += size;
        if total > 4 * cff.len() {
            return None;
        }
        if let Some(subrs) = one(&numbers(cff, at..at.checked_add(size)?)?, 19)
            && at < start
            && at.checked_add(usize::try_from(subrs.value).ok()?)? > start
        {
            return None;
        }
    }
    out.splice(start..end, list);

    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"CFF ", out), (b"cmap", cmap(&map)), (b"post", post(data)?)];
    for tag in [b"OS/2", b"head", b"hhea", b"hmtx", b"maxp", b"name"] {
        let mut t = table(data, tag)?.to_vec();
        if tag == b"head" {
            t.get_mut(8..12)?.fill(0);
        }
        tables.push((tag, t));
    }
    tables.sort_by_key(|t| *t.0);
    Some(pack(*b"OTTO", &tables))
}

const FD_ARRAY: u16 = 0x0c24;
const FD_SELECT: u16 = 0x0c25;

/// The items of a list, and where it ends.
fn index(d: &[u8], at: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let count = u16::from_be_bytes([*d.get(at)?, *d.get(at + 1)?]) as usize;
    if count == 0 {
        return Some((vec![], at + 2));
    }
    let wide = *d.get(at + 2)? as usize;
    if !(1..=4).contains(&wide) {
        return None;
    }
    let base = at + 2 + (count + 1) * wide;
    let place = |i: usize| Some(base + d.get(at + 3 + i * wide..at + 3 + (i + 1) * wide)?.iter().fold(0usize, |n, b| n << 8 | *b as usize));
    let mut items = Vec::with_capacity(count);
    let mut from = place(0)?;
    for i in 1..=count {
        let to = place(i)?;
        if to < from || to > d.len() {
            return None;
        }
        items.push(from..to);
        from = to;
    }
    Some((items, from))
}

/// One operand in a dictionary.
#[derive(Clone)]
struct Number {
    value: i32,
    at: Range<usize>,
    /// What it's for.
    op: u16,
    /// Whether it comes right before that.
    last: bool,
}

fn numbers(d: &[u8], r: Range<usize>) -> Option<Vec<Number>> {
    let mut out: Vec<Number> = Vec::new();
    let (mut i, mut open) = (r.start, 0);
    d.get(r.clone())?;
    let byte = |i: usize| d.get(i).copied().filter(|_| i < r.end).map(i32::from);
    while i < r.end {
        let b = byte(i)?;
        let (value, long) = match b {
            0..=21 => {
                let (op, long) = if b == 12 { (0x0c00 | byte(i + 1)? as u16, 2) } else { (b as u16, 1) };
                out[open..].iter_mut().for_each(|n| n.op = op);
                if let Some(n) = out[open..].last_mut() {
                    n.last = true;
                }
                open = out.len();
                i += long;
                continue;
            }
            28 => (((byte(i + 1)? << 8 | byte(i + 2)?) as i16) as i32, 3),
            29 => (byte(i + 1)? << 24 | byte(i + 2)? << 16 | byte(i + 3)? << 8 | byte(i + 4)?, 5),
            30 => {
                // A decimal, which is never a place.
                let mut j = i + 1;
                while byte(j)? & 15 != 15 {
                    j += 1;
                }
                (-1, j + 1 - i)
            }
            32..=246 => (b - 139, 1),
            247..=250 => ((b - 247) * 256 + byte(i + 1)? + 108, 2),
            251..=254 => (-(b - 251) * 256 - byte(i + 1)? - 108, 2),
            _ => return None,
        };
        out.push(Number { value, at: i..i + long, op: 0, last: false });
        i += long;
    }
    Some(out)
}

/// Writes a smaller number in the room of the old one.
fn rewrite(room: &mut [u8], v: i32) -> Option<()> {
    match room.len() {
        5 => room[1..].copy_from_slice(&v.to_be_bytes()),
        3 => room[1..].copy_from_slice(&i16::try_from(v).ok()?.to_be_bytes()),
        2 if (108..1132).contains(&v) => room.copy_from_slice(&[(247 + (v - 108) / 256) as u8, ((v - 108) % 256) as u8]),
        _ => return None,
    }
    Some(())
}

fn cmap(map: &[(u32, u16)]) -> Vec<u8> {
    let mut groups: Vec<[u32; 3]> = Vec::new();
    for &(c, g) in map {
        match groups.last_mut() {
            Some(l) if l[1] + 1 == c && l[2] + (c - l[0]) == g as u32 => l[1] = c,
            _ => groups.push([c, c, g as u32]),
        }
    }
    let mut out = vec![0, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12, 0, 12, 0, 0];
    out.extend((16 + 12 * groups.len() as u32).to_be_bytes());
    out.extend(0u32.to_be_bytes());
    out.extend((groups.len() as u32).to_be_bytes());
    out.extend(groups.iter().flatten().flat_map(|v| v.to_be_bytes()));
    out
}

fn sum(d: &[u8]) -> u32 {
    d.chunks(4).fold(0u32, |s, c| {
        let mut b = [0; 4];
        b[..c.len()].copy_from_slice(c);
        s.wrapping_add(u32::from_be_bytes(b))
    })
}

fn pack(kind: [u8; 4], tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let n = tables.len() as u16;
    let bits = n.ilog2() as u16;
    let range = (1 << bits) * 16;
    let mut out = kind.to_vec();
    for v in [n, range, bits, n * 16 - range] {
        out.extend(v.to_be_bytes());
    }
    let mut at = 12 + 16 * tables.len();
    let mut head = 0;
    for (tag, t) in tables {
        out.extend(*tag);
        out.extend(sum(t).to_be_bytes());
        out.extend((at as u32).to_be_bytes());
        out.extend((t.len() as u32).to_be_bytes());
        if *tag == b"head" {
            head = at;
        }
        at += t.len().next_multiple_of(4);
    }
    for (_, t) in tables {
        out.extend(t);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    let check = 0xB1B0_AFBAu32.wrapping_sub(sum(&out));
    out[head + 8..head + 12].copy_from_slice(&check.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small font can say that every letter is the whole file, which comes to
    /// more than memory.
    #[test]
    fn overlapping_outlines_are_not_copied() {
        let used: BTreeSet<char> = ('!'..='~').collect();
        let font = crate::fonts::SANS;
        let cut = subset(font, &used).unwrap();
        assert!(cut.len() < font.len());
        let place = |tag: &[u8]| (0..u16_at(font, 4)).map(|i| 12 + i * 16).find(|&r| font[r..r + 4] == *tag).map(|r| (r, u32_at(font, r + 8), u32_at(font, r + 12))).unwrap();
        let ((head, _, _), (_, loca, long), (_, _, glyf)) = (place(b"head"), place(b"loca"), place(b"glyf"));
        let mut bad = font.to_vec();
        bad[u32_at(font, head + 8) + 51] = 1;
        for (i, at) in (loca..loca + long / 4 * 4).step_by(4).enumerate() {
            bad[at..at + 4].copy_from_slice(&(if i % 2 == 0 { 0 } else { glyf as u32 }).to_be_bytes());
        }
        assert!(subset(&bad, &used).is_none());
        // Every table is the whole file.
        for i in 0..u16_at(font, 4) {
            let r = 12 + i * 16;
            bad[r + 8..r + 12].fill(0);
            bad[r + 12..r + 16].copy_from_slice(&(font.len() as u32).to_be_bytes());
        }
        assert_eq!(unkerned(&bad).len(), font.len());
    }
}
