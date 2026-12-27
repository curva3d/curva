//! A picture: an image attached to a flat rectangular surface (spec `pictures.md`). The image's
//! bytes are kept once in the document, as they were given (PNG or JPEG, not re-encoded), and a
//! surface refers to them by id with its transparency. Without a picture a surface is an ordinary
//! one, so nothing else has to know about pictures.

use serde::{Deserialize, Serialize};

/// The formats a picture can be, found from the bytes themselves, never from a file name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PictureFormat {
    Png,
    Jpeg,
}

impl PictureFormat {
    /// The format of `bytes`, from their first bytes, or `None` for anything else.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else {
            None
        }
    }
}

/// The image data of one picture, kept once in the document under `id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PictureData {
    /// The id the surfaces refer to.
    pub id: u64,
    pub format: PictureFormat,
    /// The file's bytes, exactly as they were given.
    pub bytes: std::sync::Arc<Vec<u8>>,
    /// The image's size in pixels.
    pub width_px: u32,
    pub height_px: u32,
}

/// A surface's picture: which image it shows, and how see-through it is, 0 for opaque to 100 for
/// invisible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureRef {
    pub data: u64,
    pub transparency: u8,
}

impl PictureRef {
    /// A picture shown opaque, or with `transparency` clamped to 0 to 100.
    #[must_use]
    pub fn new(data: u64, transparency: u8) -> Self {
        Self {
            data,
            transparency: transparency.min(100),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PictureFormat, PictureRef};

    #[test]
    fn a_png_and_a_jpeg_are_found_from_their_first_bytes() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        assert_eq!(PictureFormat::of(&png), Some(PictureFormat::Png));
        assert_eq!(
            PictureFormat::of(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(PictureFormat::Jpeg)
        );
    }

    #[test]
    fn anything_else_is_not_a_picture() {
        assert_eq!(PictureFormat::of(b"GIF89a"), None);
        assert_eq!(PictureFormat::of(&[]), None);
    }

    #[test]
    fn transparency_is_kept_between_zero_and_a_hundred() {
        assert_eq!(PictureRef::new(3, 40).transparency, 40);
        assert_eq!(PictureRef::new(3, 250).transparency, 100);
    }
}
