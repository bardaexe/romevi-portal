// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Pictures people upload: profile pictures and server pages. Whatever arrives is decoded and
//! drawn again at one fixed size per kind, so no metadata (camera, location) survives and every
//! picture of a kind costs the same to store and serve. Photos become JPEG; icons and avatars,
//! which may be transparent, PNG.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbImage};

/// The largest upload (it goes through the website's proxy, which takes 4.5 MB).
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Png,
    /// Quality 1-100.
    Jpeg(u8),
}

/// What a kind of picture becomes: cropped to this shape from the centre, then resized to it.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub width: u32,
    pub height: u32,
    pub encoding: Encoding,
}

impl Shape {
    pub fn extension(&self) -> &'static str {
        match self.encoding {
            Encoding::Png => "png",
            Encoding::Jpeg(_) => "jpg",
        }
    }

    pub fn content_type(&self) -> &'static str {
        match self.encoding {
            Encoding::Png => "image/png",
            Encoding::Jpeg(_) => "image/jpeg",
        }
    }
}

/// A fresh tag for a new picture (16 hex).
pub fn tag() -> String {
    crate::platform::crypto::random_bytes::<8>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn is_tag(tag: &str) -> bool {
    tag.len() == 16
        && tag
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The page colour transparent parts of a photo are laid on (JPEG has no transparency).
const MATTE: [u8; 3] = [0x0b, 0x09, 0x10];

const UNREADABLE: &str = "that file is not a picture we can read (use PNG, JPEG, WebP or GIF)";
const TOO_LARGE: &str = "that picture is too large (at most 8192 pixels a side)";

/// The picture in `shape`, turned upright (a phone photo's orientation). Err: why the file is
/// not a usable picture.
pub fn normalize(bytes: &[u8], shape: Shape) -> Result<Vec<u8>, &'static str> {
    let picture = decode(bytes)?;
    let resized =
        crop(&picture, shape).resize_exact(shape.width, shape.height, FilterType::Lanczos3);
    encode(&resized, shape.encoding)
}

/// The picture, upright, if it is a PNG, JPEG, WebP or GIF of at most [`MAX_SIDE`] a side.
fn decode(bytes: &[u8]) -> Result<DynamicImage, &'static str> {
    let format = image::guess_format(bytes).map_err(|_| UNREADABLE)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Gif
    ) {
        return Err(UNREADABLE);
    }
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
        .into_decoder()
        .map_err(|_| UNREADABLE)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(512 * 1024 * 1024);
    decoder.set_limits(limits).map_err(|_| TOO_LARGE)?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(TOO_LARGE);
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|_| UNREADABLE)?;
    picture.apply_orientation(orientation);
    Ok(picture)
}

/// The largest centred crop with the shape's aspect ratio.
fn crop(picture: &DynamicImage, shape: Shape) -> DynamicImage {
    let (w, h) = (u64::from(picture.width()), u64::from(picture.height()));
    let (sw, sh) = (u64::from(shape.width), u64::from(shape.height));
    let (cw, ch) = if w * sh > h * sw {
        (h * sw / sh, h)
    } else {
        (w, w * sh / sw)
    };
    let (cw, ch) = (cw.max(1) as u32, ch.max(1) as u32);
    picture.crop_imm(
        (picture.width() - cw) / 2,
        (picture.height() - ch) / 2,
        cw,
        ch,
    )
}

/// The picture as a PNG, or as a JPEG laid on the page colour.
fn encode(picture: &DynamicImage, encoding: Encoding) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::new();
    match encoding {
        Encoding::Png => picture
            .to_rgba8()
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .map_err(|_| UNREADABLE)?,
        Encoding::Jpeg(quality) => {
            let rgba = picture.to_rgba8();
            let flat = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
                let [r, g, b, a] = rgba.get_pixel(x, y).0;
                let over = |c: u8, m: u8| {
                    ((u16::from(c) * u16::from(a) + u16::from(m) * (255 - u16::from(a))) / 255)
                        as u8
                };
                image::Rgb([over(r, MATTE[0]), over(g, MATTE[1]), over(b, MATTE[2])])
            });
            JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100))
                .encode_image(&flat)
                .map_err(|_| UNREADABLE)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(picture: DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    }

    #[test]
    fn pictures_take_the_shape_from_their_centre() {
        // A tall picture, red at the top and bottom quarters, blue between.
        let tall = DynamicImage::ImageRgb8(image::RgbImage::from_fn(300, 600, |_, y| {
            if !(150..450).contains(&y) {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            }
        }));
        let wide = Shape {
            width: 160,
            height: 90,
            encoding: Encoding::Jpeg(80),
        };
        let jpg = normalize(&encode(tall, ImageFormat::Png), wide).unwrap();
        let out = image::load_from_memory_with_format(&jpg, ImageFormat::Jpeg)
            .unwrap()
            .to_rgb8();
        assert_eq!((out.width(), out.height()), (160, 90));
        for (x, y) in [(2, 2), (80, 45), (157, 87)] {
            let p = out.get_pixel(x, y).0;
            assert!(p[2] > 180 && p[0] < 80, "({x},{y}): {p:?}");
        }
    }

    #[test]
    fn transparency_is_laid_on_the_page_colour_in_photos() {
        let clear = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            64,
            64,
            image::Rgba([255, 255, 255, 0]),
        ));
        let shape = Shape {
            width: 32,
            height: 32,
            encoding: Encoding::Jpeg(90),
        };
        let out =
            image::load_from_memory(&normalize(&encode(clear, ImageFormat::Png), shape).unwrap())
                .unwrap()
                .to_rgb8();
        let p = out.get_pixel(16, 16).0;
        assert!(p.iter().all(|&c| c < 30), "{p:?}");
    }

    #[test]
    fn tags() {
        let t = tag();
        assert!(is_tag(&t), "{t}");
        assert!(!is_tag("../../etc/passwd"));
        assert!(!is_tag("0123456789ABCDEF"));
    }
}
