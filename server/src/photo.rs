//! Turns an uploaded file into something safe to show. The upload itself is
//! never kept: only its hash, and a re-encoded copy with no location or camera
//! details in it.

use crate::{
    error::{Res, bad, broken},
    util::sha256,
};
use image::{DynamicImage, ImageDecoder, ImageReader, codecs::jpeg::JpegEncoder, imageops::FilterType};
use std::io::Cursor;

pub struct Photo {
    pub photo_sha: String,
    pub copy_sha: String,
    /// 64-bit fingerprint of what the picture looks like.
    pub look: u64,
    /// The date the camera wrote into the file, if any.
    pub taken_on: Option<String>,
    pub full: Vec<u8>,
    pub thumb: Vec<u8>,
}

pub fn read(data: &[u8]) -> Res<Photo> {
    let unreadable = || {
        bad(
            "That file could not be read as a photo. Use a JPEG, PNG or WebP. If it is an iPhone HEIC file, choose it from the Photos app, which converts it.",
        )
    };
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|_| unreadable())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_000);
    limits.max_image_height = Some(16_000);
    limits.max_alloc = Some(320 << 20);
    reader.limits(limits);
    if data.starts_with(&[0xFF, 0xD8]) && !whole_jpeg(data) {
        return Err(bad(
            "Part of that photo is missing. Choose it again, or take a new one.",
        ));
    }
    let mut decoder = reader.into_decoder().map_err(|_| unreadable())?;
    let (w, h) = decoder.dimensions();
    if w as u64 * h as u64 > 64_000_000 {
        return Err(bad(
            "That photo is over 64 megapixels. Take it at a normal size, or choose a smaller one.",
        ));
    }
    let turn = decoder.orientation().map_err(|_| unreadable())?;
    let img = DynamicImage::from_decoder(decoder).map_err(|_| unreadable())?;
    if img.width() < 200 || img.height() < 200 {
        return Err(bad(
            "That photo is too small to check. It needs to be at least 200 pixels on each side.",
        ));
    }
    // Smaller first, then turned: turning needs a second copy in memory.
    let mut img = shrink(img, 1600);
    img.apply_orientation(turn);
    let full = jpeg(&img, 84)?;
    Ok(Photo {
        photo_sha: sha256(data),
        copy_sha: sha256(&full),
        look: look(&img),
        taken_on: taken_on(data),
        thumb: jpeg(&shrink(img, 480), 78)?,
        full,
    })
}

/// Is the end there? The decoder fills in whatever is missing with grey. A small
/// preview inside the file has an end of its own, so only the main picture counts.
fn whole_jpeg(d: &[u8]) -> bool {
    let mut at = 2;
    while at + 4 <= d.len() && d[at] == 0xFF {
        let picture = d[at + 1] == 0xDA;
        at += if d[at + 1] == 0xFF {
            1
        } else {
            2 + u16::from_be_bytes([d[at + 2], d[at + 3]]) as usize
        };
        if picture {
            return d
                .get(at..)
                .is_some_and(|rest| rest.windows(2).any(|w| w == [0xFF, 0xD9]));
        }
    }
    false
}

fn shrink(img: DynamicImage, side: u32) -> DynamicImage {
    if img.width().max(img.height()) <= side {
        img
    } else {
        img.resize(side, side, FilterType::Triangle)
    }
}

fn jpeg(img: &DynamicImage, quality: u8) -> Res<Vec<u8>> {
    let mut out = Vec::new();
    img.to_rgb8()
        .write_with_encoder(JpegEncoder::new_with_quality(&mut out, quality))
        .map_err(broken)?;
    Ok(out)
}

/// Difference hash: is each spot brighter than the one to its right? It barely
/// moves when a photo is resized, recompressed or slightly recoloured.
fn look(img: &DynamicImage) -> u64 {
    let g = img.resize_exact(9, 8, FilterType::Triangle).to_luma8();
    let mut bits = 0;
    for y in 0..8 {
        for x in 0..8 {
            bits = bits << 1 | (g.get_pixel(x, y)[0] > g.get_pixel(x + 1, y)[0]) as u64;
        }
    }
    bits
}

pub fn looks_alike(a: u64, b: u64) -> bool {
    (a ^ b).count_ones() <= 6
}

fn taken_on(data: &[u8]) -> Option<String> {
    let exif = exif::Reader::new()
        .read_from_container(&mut Cursor::new(data))
        .ok()?;
    let field = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)?;
    let exif::Value::Ascii(v) = &field.value else {
        return None;
    };
    let d = exif::DateTime::from_ascii(v.first()?).ok()?;
    let s = format!("{:04}-{:02}-{:02}", d.year, d.month, d.day);
    crate::util::parse_date(&s).map(|_| s)
}
