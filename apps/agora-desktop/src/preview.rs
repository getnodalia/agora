// SPDX-License-Identifier: MIT OR Apache-2.0
//! Image previews in messages. An attached image is downloaded and decrypted on a background
//! task like any file, decoded here with hard limits (the bytes are hostile: the sender chose
//! them, and the media type they claim means nothing), and shrunk to a thumbnail the interface
//! draws in the message. The full file stays encrypted on the server and is saved on request.

use std::io::Cursor;

use image::{ImageDecoder, ImageReader, Limits};

/// The longest side a preview is drawn at, in pixels.
pub const THUMBNAIL_SIDE: u32 = 480;
/// Attachments larger than this are not previewed (they can still be saved).
pub const MAX_PREVIEW_BYTES: u64 = 12 * 1024 * 1024;
/// Decoded images wider or taller than this are refused: a small file can inflate to gigabytes.
const MAX_SIDE: u32 = 12_000;
/// What decoding may allocate, in bytes.
const MAX_ALLOC: u64 = 192 * 1024 * 1024;

/// Where an attachment's preview stands, kept in egui's temporary memory by [`id`].
#[derive(Clone)]
pub enum Preview {
    Loading,
    /// The texture and its size in pixels.
    Ready(egui::TextureHandle, [u32; 2]),
    Failed,
}

/// The memory slot of a file's preview.
pub fn id(file: i64) -> egui::Id {
    egui::Id::unique(("agora-preview", file))
}

/// A shrunk copy of an image: straight RGBA, `width * height * 4` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Thumbnail {
    pub fn color_image(&self) -> egui::ColorImage {
        egui::ColorImage::from_rgba_unmultiplied(
            [self.width as usize, self.height as usize],
            &self.rgba,
        )
    }
}

/// Whether an attachment is worth trying to preview: it says it is an image, and it is not huge.
pub fn wanted(mime: &str, size: u64) -> bool {
    size <= MAX_PREVIEW_BYTES
        && matches!(
            mime,
            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
        )
}

/// Decode `bytes` (PNG, JPEG, GIF or WebP, told apart by their content) within the limits above,
/// turned the way the camera held it. An animated GIF gives its first frame.
pub fn decode(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().ok();
    let mut image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Ok(image)
}

/// Decode `bytes` and shrink the picture so its longest side is at most `side`.
pub fn thumbnail(bytes: &[u8], side: u32) -> Result<Thumbnail, String> {
    let image = decode(bytes)?;
    let side = side.max(1);
    let image = if image.width() > side || image.height() > side {
        image.thumbnail(side, side)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Ok(Thumbnail {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])
        });
        let mut out = Cursor::new(Vec::new());
        image.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_big_image_shrinks_to_the_thumbnail_side_keeping_its_shape() {
        let t = thumbnail(&png(2000, 1000), 480).unwrap();
        assert_eq!((t.width, t.height), (480, 240));
        assert_eq!(t.rgba.len(), 480 * 240 * 4);
    }

    #[test]
    fn a_small_image_is_left_alone() {
        let t = thumbnail(&png(40, 30), 480).unwrap();
        assert_eq!((t.width, t.height), (40, 30));
        assert_eq!(t.color_image().size, [40, 30]);
    }

    #[test]
    fn what_is_not_an_image_is_refused_without_a_panic() {
        assert!(thumbnail(b"not an image at all", 480).is_err());
        assert!(thumbnail(&[], 480).is_err());
        let mut cut = png(64, 64);
        cut.truncate(cut.len() / 2);
        assert!(thumbnail(&cut, 480).is_err());
        let mut noise = png(64, 64);
        for (i, b) in noise.iter_mut().enumerate().skip(40) {
            *b ^= (i % 251) as u8;
        }
        let _ = thumbnail(&noise, 480);
    }

    #[test]
    fn an_image_claiming_enormous_dimensions_is_refused() {
        // A valid 1x1 PNG whose header (IHDR) says 60000 x 60000: the decoder must not allocate it.
        let mut bytes = png(1, 1);
        let ihdr = bytes
            .windows(4)
            .position(|w| w == b"IHDR")
            .expect("a PNG has a header chunk");
        let at = ihdr + 4;
        bytes[at..at + 4].copy_from_slice(&60_000u32.to_be_bytes());
        bytes[at + 4..at + 8].copy_from_slice(&60_000u32.to_be_bytes());
        assert!(thumbnail(&bytes, 480).is_err());
    }

    #[test]
    fn only_small_images_by_claimed_type_are_worth_trying() {
        assert!(wanted("image/png", 1_000));
        assert!(wanted("image/webp", MAX_PREVIEW_BYTES));
        assert!(!wanted("image/png", MAX_PREVIEW_BYTES + 1));
        assert!(!wanted("image/svg+xml", 1_000));
        assert!(!wanted("application/pdf", 1_000));
        assert!(!wanted("", 1_000));
    }
}
