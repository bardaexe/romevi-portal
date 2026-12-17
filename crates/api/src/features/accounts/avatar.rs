// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Profile pictures. Whatever is uploaded is decoded and drawn again as a 256×256 PNG: no
//! metadata (camera, location) and nothing else from the original file survives, and every
//! picture costs the same to store and serve.

use uuid::Uuid;

use crate::platform::picture::{self, Encoding, Shape};

/// The side of the square picture, in pixels.
pub const SIZE: u32 = 256;
/// The largest upload.
pub const MAX_BYTES: usize = picture::MAX_BYTES;
const SHAPE: Shape = Shape {
    width: SIZE,
    height: SIZE,
    encoding: Encoding::Png,
};

pub use picture::{is_tag, tag};

/// Where the picture is kept.
pub fn key(user: Uuid, tag: &str) -> String {
    format!("avatars/{user}/{tag}.png")
}

/// The picture as a PNG of [`SIZE`]², cropped to the centre square and turned upright (a
/// phone photo's orientation). Err: why the file is not a usable picture.
pub fn normalize(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    picture::normalize(bytes, SHAPE)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{DynamicImage, ImageFormat};

    use super::*;

    fn encode(picture: DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    }

    #[test]
    fn pictures_become_square_pngs() {
        let wide = DynamicImage::ImageRgb8(image::RgbImage::from_fn(600, 300, |x, _| {
            if !(150..450).contains(&x) {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            }
        }));
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Gif] {
            let png = normalize(&encode(wide.clone(), format)).unwrap();
            let result = image::load_from_memory_with_format(&png, ImageFormat::Png).unwrap();
            assert_eq!(
                (result.width(), result.height()),
                (SIZE, SIZE),
                "{format:?}"
            );
            // The centre square of the wide picture is the blue middle.
            let edge = result.to_rgba8().get_pixel(2, 128).0;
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
        assert!(
            normalize(&bmp).is_err(),
            "formats beyond the four are refused"
        );
    }

    #[test]
    fn tags() {
        let picture_tag = tag();
        assert!(is_tag(&picture_tag), "{picture_tag}");
        assert!(!is_tag("../../etc/passwd"));
        assert!(!is_tag("0123456789ABCDEF"));
        assert_eq!(
            key(Uuid::nil(), &picture_tag),
            format!("avatars/00000000-0000-0000-0000-000000000000/{picture_tag}.png")
        );
    }
}
