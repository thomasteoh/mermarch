//! PNG, JPEG and WebP. Each is read right through once, because a browser, a PNG
//! and a PDF would all show a damaged one differently. Notes a camera leaves in
//! a file, such as where it was, don't go into a drawing.

use crate::pictures::MOST_PIXELS;
use std::io::Cursor;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::options::DecoderOptions;

pub struct Raster {
    pub data: Vec<u8>,
    pub wide: usize,
    pub high: usize,
    pub turn: u8,
}

const DAMAGED: &str = "it's damaged";

pub fn read(media: &str, data: &[u8]) -> Result<Raster, String> {
    let kind = match data {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => return Err("it can't be read".into()),
    };
    if kind != media {
        return Err("its contents don't match its type".into());
    }
    match kind {
        "image/png" => png(data),
        "image/jpeg" => jpeg(data),
        _ => webp(data),
    }
}

fn fits(wide: usize, high: usize) -> Result<(), String> {
    if wide == 0 || high == 0 || wide.saturating_mul(high) > MOST_PIXELS {
        return Err(format!("it's {wide} by {high} pixels, and the most is {} million in all", MOST_PIXELS / 1_000_000));
    }
    Ok(())
}

fn png(data: &[u8]) -> Result<Raster, String> {
    let side = |at: usize| data.get(at..at + 4).and_then(|b| b.first_chunk()).map(|b| u32::from_be_bytes(*b) as usize).ok_or(DAMAGED);
    let (wide, high) = (side(16)?, side(20)?);
    fits(wide, high)?;
    // Eight bytes a pixel is the most a PNG has.
    let mut r = png::Decoder::new_with_limits(Cursor::new(data), png::Limits { bytes: 8 * MOST_PIXELS }).read_info().map_err(|_| DAMAGED)?;
    if r.info().animation_control.is_some() {
        return Err("it's animated".into());
    }
    let mut pixels = vec![0; r.output_buffer_size().ok_or(DAMAGED)?];
    r.next_frame(&mut pixels).map_err(|_| DAMAGED)?;
    r.finish().map_err(|_| DAMAGED)?;
    // A length, a name, the contents and a checksum.
    let mut out = data[..8].to_vec();
    let mut rest = &data[8..];
    while let Some((head, _)) = rest.split_first_chunk::<8>() {
        let long = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize + 12;
        let part = rest.get(..long).ok_or(DAMAGED)?;
        if ![b"eXIf", b"tEXt", b"zTXt", b"iTXt", b"tIME"].contains(&&[head[4], head[5], head[6], head[7]]) {
            out.extend(part);
        }
        rest = if &head[4..] == b"IEND" { &[] } else { &rest[long..] };
    }
    Ok(Raster { data: out, wide, high, turn: 1 })
}

fn jpeg(data: &[u8]) -> Result<Raster, String> {
    let o = DecoderOptions::default().set_strict_mode(true).set_max_width(usize::from(u16::MAX)).set_max_height(usize::from(u16::MAX));
    let mut d = JpegDecoder::new_with_options(ZCursor::new(data), o);
    d.decode_headers().map_err(|_| DAMAGED)?;
    let (wide, high) = d.dimensions().ok_or(DAMAGED)?;
    fits(wide, high)?;
    d.decode().map_err(|_| DAMAGED)?;
    let (mut out, mut turn) = (data[..2].to_vec(), 1);
    let mut rest = &data[2..];
    loop {
        let [0xff, mark, tail @ ..] = rest else { return Err(DAMAGED.into()) };
        match mark {
            0xff => {
                rest = &rest[1..]; // padding
                continue;
            }
            0xd9 => break,
            _ => {}
        }
        let [a, b, ..] = tail else { return Err(DAMAGED.into()) };
        let long = u16::from_be_bytes([*a, *b]) as usize;
        let mut end = 2 + long.max(2);
        let part = rest.get(4..end).ok_or(DAMAGED)?;
        if *mark == 0xe1
            && let Some(notes) = part.strip_prefix(b"Exif\0\0")
        {
            turn = turned(notes).unwrap_or(1);
        }
        if *mark == 0xda {
            // The pixels run to the next marker that isn't a restart.
            let next = rest[end..].windows(2).position(|w| w[0] == 0xff && !matches!(w[1], 0 | 0xd0..=0xd7 | 0xff));
            end += next.ok_or(DAMAGED)?;
        }
        // Colour profiles stay. Notes and comments don't.
        if !matches!(mark, 0xe1 | 0xec | 0xed | 0xfe) {
            out.extend(&rest[..end]);
        }
        rest = &rest[end..];
    }
    out.extend([0xff, 0xd9]);
    Ok(Raster { data: out, wide, high, turn })
}

/// Which way up a camera was held, from the notes in its picture.
fn turned(notes: &[u8]) -> Option<u8> {
    let big = notes.starts_with(b"MM");
    let short = |i: usize| -> Option<usize> {
        let b = notes.get(i..i.checked_add(2)?)?;
        Some(if big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) } as usize)
    };
    let long = |i: usize| Some(if big { short(i)? << 16 | short(i + 2)? } else { short(i + 2)? << 16 | short(i)? });
    let first = long(4)?;
    let tag = (0..short(first)?).map(|k| first + 2 + 12 * k).find(|&i| short(i) == Some(0x112))?;
    short(tag + 8).filter(|t| (1..=8).contains(t)).map(|t| t as u8)
}

fn webp(data: &[u8]) -> Result<Raster, String> {
    let mut d = image_webp::WebPDecoder::new(Cursor::new(data)).map_err(|_| DAMAGED)?;
    let (wide, high) = d.dimensions();
    let (wide, high) = (wide as usize, high as usize);
    fits(wide, high)?;
    if d.is_animated() {
        return Err("it's animated".into());
    }
    d.set_memory_limit(8 * MOST_PIXELS);
    let mut pixels = vec![0; d.output_buffer_size().ok_or(DAMAGED)?];
    d.read_image(&mut pixels).map_err(|_| DAMAGED)?;
    let mut out = data[..12].to_vec();
    let mut rest = &data[12..];
    while let Some((head, _)) = rest.split_first_chunk::<8>() {
        let long = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        // Parts start on even places.
        let end = 8usize.saturating_add(long).saturating_add(long % 2).min(rest.len());
        if !matches!(&head[..4], b"EXIF" | b"XMP ") {
            let at = out.len();
            out.extend(&rest[..end]);
            if &head[..4] == b"VP8X" && long > 0 {
                out[at + 8] &= !0b1100; // it no longer has either
            }
        }
        rest = &rest[end..];
    }
    let long = out.len() as u32 - 8;
    out[4..8].copy_from_slice(&long.to_le_bytes());
    Ok(Raster { data: out, wide, high, turn: 1 })
}
