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

/// The pixel size of a PNG or JPEG, read from its header without decoding it, or `None` when the
/// bytes do not give one. A PNG's size is in its first chunk; a JPEG's in its first frame header.
#[must_use]
pub fn pixel_size(bytes: &[u8]) -> Option<(u32, u32)> {
    match PictureFormat::of(bytes)? {
        PictureFormat::Png => {
            let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
            let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
            Some((width, height))
        }
        PictureFormat::Jpeg => jpeg_size(bytes),
    }
}

/// A JPEG's size from its first start-of-frame marker: the markers that carry a frame, not the
/// Huffman, arithmetic or quantisation tables, which share the 0xC0 to 0xCF range.
fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    while at + 4 <= bytes.len() {
        if bytes[at] != 0xFF {
            return None;
        }
        let marker = bytes[at + 1];
        if marker == 0xFF {
            at += 1;
            continue;
        }
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        let frame = (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if frame {
            let height = u16::from_be_bytes(bytes.get(at + 5..at + 7)?.try_into().ok()?);
            let width = u16::from_be_bytes(bytes.get(at + 7..at + 9)?.try_into().ok()?);
            return Some((u32::from(width), u32::from(height)));
        }
        at += 2 + length;
    }
    None
}

impl crate::Document {
    /// Shows picture `data` on each of `ids`, at `transparency` (clamped to 0 to 100), or makes
    /// them ordinary surfaces again when `data` is `None`. Objects not in the model are skipped.
    pub fn set_picture(&mut self, ids: &[u64], picture: Option<PictureRef>) {
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                std::sync::Arc::make_mut(object).picture = picture;
            }
        }
    }

    /// The picture on object `id`, if it has one.
    #[must_use]
    pub fn picture_of(&self, id: u64) -> Option<PictureRef> {
        self.state().object(id).and_then(|object| object.picture)
    }
}

/// The scale that makes a picture's pixels true to size: the typed `true_mm` between two points
/// that are `pixels` apart on the picture, as millimetres per pixel. `None` when the points are the
/// same or the distance is not a positive number.
#[must_use]
pub fn scale_from_two_points(pixels: f64, true_mm: f64) -> Option<f64> {
    (pixels > 0.0 && true_mm > 0.0 && pixels.is_finite() && true_mm.is_finite())
        .then(|| true_mm / pixels)
}

/// The size from which a file warns that its pictures are large, in bytes of image data.
pub const PICTURE_WARN_BYTES: usize = 20 * 1024 * 1024;

impl crate::Document {
    /// The image data with `id`.
    #[must_use]
    pub fn picture_data(&self, id: u64) -> Option<&PictureData> {
        self.state()
            .pictures
            .iter()
            .find(|picture| picture.id == id)
    }

    /// Keeps `bytes` as a picture of `width_px` by `height_px` pixels and returns its id, or `None`
    /// when the bytes are not a PNG or a JPEG. The size comes from the caller, which reads it.
    pub fn add_picture(&mut self, bytes: Vec<u8>, width_px: u32, height_px: u32) -> Option<u64> {
        let format = PictureFormat::of(&bytes)?;
        let id = self
            .state()
            .pictures
            .iter()
            .map(|picture| picture.id)
            .max()
            .map_or(1, |largest| largest + 1);
        self.state.pictures.push(PictureData {
            id,
            format,
            bytes: std::sync::Arc::new(bytes),
            width_px,
            height_px,
        });
        Some(id)
    }

    /// Whether the pictures' image data, added up, is over [`PICTURE_WARN_BYTES`].
    #[must_use]
    pub fn pictures_over_limit(&self) -> bool {
        let total: usize = self
            .state()
            .pictures
            .iter()
            .map(|picture| picture.bytes.len())
            .sum();
        total > PICTURE_WARN_BYTES
    }
}

#[cfg(test)]
mod tests {
    use super::{PICTURE_WARN_BYTES, PictureFormat, PictureRef, pixel_size, scale_from_two_points};
    use crate::Document;

    const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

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

    #[test]
    fn a_picture_is_kept_once_under_its_id_and_its_bytes_are_unchanged() {
        let mut doc = Document::default();
        let mut bytes = PNG.to_vec();
        bytes.extend_from_slice(&[1, 2, 3]);
        let id = doc.add_picture(bytes.clone(), 640, 480).unwrap();
        let data = doc.picture_data(id).unwrap();
        assert_eq!(data.bytes.as_slice(), bytes.as_slice());
        assert_eq!((data.width_px, data.height_px), (640, 480));
        assert_eq!(data.format, PictureFormat::Png);
    }

    #[test]
    fn something_that_is_not_an_image_is_refused_and_second_pictures_get_new_ids() {
        let mut doc = Document::default();
        assert_eq!(doc.add_picture(b"GIF89a".to_vec(), 1, 1), None);
        let first = doc.add_picture(PNG.to_vec(), 1, 1).unwrap();
        let second = doc.add_picture(PNG.to_vec(), 1, 1).unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn pictures_over_twenty_megabytes_warn() {
        let mut doc = Document::default();
        let mut big = PNG.to_vec();
        big.resize(PICTURE_WARN_BYTES + 1, 0);
        doc.add_picture(big, 1, 1).unwrap();
        assert!(doc.pictures_over_limit());
    }

    #[test]
    fn a_png_and_a_jpeg_give_their_pixel_size_from_the_header() {
        let mut png = PNG.to_vec();
        png.extend_from_slice(&[0, 0, 0, 13]);
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&480u32.to_be_bytes());
        assert_eq!(pixel_size(&png), Some((640, 480)));
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        jpeg.extend_from_slice(&[0; 14]);
        jpeg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0xE0, 0x02, 0x80]);
        assert_eq!(pixel_size(&jpeg), Some((640, 480)));
    }

    #[test]
    fn a_picture_is_set_on_objects_and_taken_off_again() {
        use crate::Curve;
        let mut doc = Document::default();
        let id = doc.add_picture(PNG.to_vec(), 1, 1).unwrap();
        let wall = doc.add(Curve::line([0.0, 0.0, 0.0], [5.0, 0.0, 0.0]).unwrap());
        doc.set_picture(&[wall], Some(PictureRef::new(id, 150)));
        assert_eq!(
            doc.picture_of(wall),
            Some(PictureRef {
                data: id,
                transparency: 100
            })
        );
        doc.set_picture(&[wall], None);
        assert_eq!(doc.picture_of(wall), None);
    }

    #[test]
    fn two_points_and_a_true_distance_give_millimetres_per_pixel() {
        assert_eq!(scale_from_two_points(200.0, 1000.0), Some(5.0));
        assert_eq!(scale_from_two_points(0.0, 1000.0), None);
        assert_eq!(scale_from_two_points(200.0, -3.0), None);
    }

    #[test]
    fn a_truncated_picture_gives_no_size() {
        assert_eq!(pixel_size(&PNG), None);
        assert_eq!(pixel_size(&[0xFF, 0xD8, 0xFF, 0xE0]), None);
    }

    #[test]
    fn surfaces_that_copy_the_state_share_the_image_bytes() {
        let mut doc = Document::default();
        let id = doc.add_picture(PNG.to_vec(), 1, 1).unwrap();
        let copy = doc.state().clone();
        let shared = doc.picture_data(id).unwrap().bytes.clone();
        assert!(std::sync::Arc::ptr_eq(&copy.pictures[0].bytes, &shared));
    }

    #[test]
    fn pictures_survive_a_save_and_an_open() {
        let folder = std::env::temp_dir().join("curva-picture-test");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("picture.curva");
        let mut doc = Document::default();
        let id = doc.add_picture(PNG.to_vec(), 2, 3).unwrap();
        doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(
            opened.picture_data(id).map(|p| p.bytes.as_slice()),
            Some(&PNG[..])
        );
    }
}
