// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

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
/// Room for the rest of a multipart form around a picture.
pub const FORM_ROOM: usize = 64 * 1024;
/// Random bytes in a picture's tag (shown as twice as many hex digits).
const TAG_BYTES: usize = 8;
/// The most memory one picture may take while it is decoded.
const MAX_DECODE_BYTES: u64 = 512 * 1024 * 1024;
/// The largest colour or alpha value.
const CHANNEL_MAX: u16 = u8::MAX as u16;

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
    crate::platform::crypto::random_bytes::<TAG_BYTES>()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn is_tag(tag: &str) -> bool {
    tag.len() == TAG_BYTES * 2
        && tag
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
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
    limits.max_alloc = Some(MAX_DECODE_BYTES);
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
    let (width, height) = (u64::from(picture.width()), u64::from(picture.height()));
    let (shape_width, shape_height) = (u64::from(shape.width), u64::from(shape.height));
    let (crop_width, crop_height) = if width * shape_height > height * shape_width {
        (height * shape_width / shape_height, height)
    } else {
        (width, width * shape_height / shape_width)
    };
    let (crop_width, crop_height) = (crop_width.max(1) as u32, crop_height.max(1) as u32);
    picture.crop_imm(
        (picture.width() - crop_width) / 2,
        (picture.height() - crop_height) / 2,
        crop_width,
        crop_height,
    )
}

/// The picture as a PNG, or as a JPEG laid on the page colour.
fn encode(picture: &DynamicImage, encoding: Encoding) -> Result<Vec<u8>, &'static str> {
    let mut result = Vec::new();
    match encoding {
        Encoding::Png => picture
            .to_rgba8()
            .write_to(&mut Cursor::new(&mut result), ImageFormat::Png)
            .map_err(|_| UNREADABLE)?,
        Encoding::Jpeg(quality) => {
            let rgba = picture.to_rgba8();
            let flat = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
                let [red, green, blue, alpha] = rgba.get_pixel(x, y).0;
                let over = |channel: u8, matte: u8| {
                    ((u16::from(channel) * u16::from(alpha)
                        + u16::from(matte) * (CHANNEL_MAX - u16::from(alpha)))
                        / CHANNEL_MAX) as u8
                };
                image::Rgb([
                    over(red, MATTE[0]),
                    over(green, MATTE[1]),
                    over(blue, MATTE[2]),
                ])
            });
            JpegEncoder::new_with_quality(&mut result, quality.clamp(1, 100))
                .encode_image(&flat)
                .map_err(|_| UNREADABLE)?;
        }
    }
    Ok(result)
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
        let result = image::load_from_memory_with_format(&jpg, ImageFormat::Jpeg)
            .unwrap()
            .to_rgb8();
        assert_eq!((result.width(), result.height()), (160, 90));
        for (x, y) in [(2, 2), (80, 45), (157, 87)] {
            let pixel = result.get_pixel(x, y).0;
            assert!(pixel[2] > 180 && pixel[0] < 80, "({x},{y}): {pixel:?}");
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
        let result =
            image::load_from_memory(&normalize(&encode(clear, ImageFormat::Png), shape).unwrap())
                .unwrap()
                .to_rgb8();
        let pixel = result.get_pixel(16, 16).0;
        assert!(pixel.iter().all(|&channel| channel < 30), "{pixel:?}");
    }

    #[test]
    fn tags() {
        let picture_tag = tag();
        assert!(is_tag(&picture_tag), "{picture_tag}");
        assert!(!is_tag("../../etc/passwd"));
        assert!(!is_tag("0123456789ABCDEF"));
    }
}
