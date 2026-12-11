//! Profile pictures. Whatever is uploaded is decoded and drawn again as a 256×256 PNG: no
//! metadata (camera, location) and nothing else from the original file survives, and every
//! picture costs the same to store and serve.

use std::io::Cursor;

use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use uuid::Uuid;

/// The side of the square picture, in pixels.
pub const SIZE: u32 = 256;
/// The largest upload (it goes through the website's proxy, which takes 4.5 MB).
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;

/// A fresh tag for a new picture (16 hex).
pub fn tag() -> String {
    crate::crypto::random_bytes::<8>().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn is_tag(tag: &str) -> bool {
    tag.len() == 16 && tag.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Where the picture is kept.
pub fn key(user: Uuid, tag: &str) -> String {
    format!("avatars/{user}/{tag}.png")
}

/// The picture as a PNG of [`SIZE`]², cropped to the centre square and turned upright (a
/// phone photo's orientation). Err: why the file is not a usable picture.
pub fn normalize(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    const UNREADABLE: &str = "that file is not a picture we can read (use PNG, JPEG, WebP or GIF)";
    let format = image::guess_format(bytes).map_err(|_| UNREADABLE)?;
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Gif) {
        return Err(UNREADABLE);
    }
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
        .into_decoder()
        .map_err(|_| UNREADABLE)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(512 * 1024 * 1024);
    decoder.set_limits(limits).map_err(|_| "that picture is too large (at most 8192 pixels a side)")?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err("that picture is too large (at most 8192 pixels a side)");
    }
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|_| UNREADABLE)?;
    picture.apply_orientation(orientation);
    let side = picture.width().min(picture.height());
    let square = picture.crop_imm((picture.width() - side) / 2, (picture.height() - side) / 2, side, side);
    let resized = square.resize_exact(SIZE, SIZE, FilterType::Lanczos3).to_rgba8();
    let mut png = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|_| UNREADABLE)?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(picture: DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        picture.write_to(&mut Cursor::new(&mut bytes), format).unwrap();
        bytes
    }

    #[test]
    fn pictures_become_square_pngs() {
        let wide = DynamicImage::ImageRgb8(image::RgbImage::from_fn(600, 300, |x, _| {
            if !(150..450).contains(&x) { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) }
        }));
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Gif] {
            let png = normalize(&encode(wide.clone(), format)).unwrap();
            let out = image::load_from_memory_with_format(&png, ImageFormat::Png).unwrap();
            assert_eq!((out.width(), out.height()), (SIZE, SIZE), "{format:?}");
            // The centre square of the wide picture is the blue middle.
            let edge = out.to_rgba8().get_pixel(2, 128).0;
            assert!(edge[2] > 200 && edge[0] < 60, "{format:?}: {edge:?}");
        }
    }

    #[test]
    fn other_files_are_refused() {
        assert!(normalize(b"not a picture").is_err());
        assert!(normalize(b"%PDF-1.7\n").is_err());
        let png = encode(DynamicImage::new_rgb8(4, 4), ImageFormat::Png);
        assert!(normalize(&png[..png.len() / 2]).is_err(), "a cut-off file");
        let bmp = encode(DynamicImage::new_rgb8(4, 4), ImageFormat::Bmp);
        assert!(normalize(&bmp).is_err(), "formats beyond the four are refused");
    }

    #[test]
    fn tags() {
        let t = tag();
        assert!(is_tag(&t), "{t}");
        assert!(!is_tag("../../etc/passwd"));
        assert!(!is_tag("0123456789ABCDEF"));
        assert_eq!(key(Uuid::nil(), &t), format!("avatars/00000000-0000-0000-0000-000000000000/{t}.png"));
    }
}
