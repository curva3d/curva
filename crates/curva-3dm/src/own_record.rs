//! Curva's own data in a `.3dm` file, as one versioned record on the document and one on each
//! object that has data of its own (decision of 22 December 2026: Rhino keeps records of a class it
//! does not know, so this data survives a save in Rhino).
//!
//! A record is `CURV`, a format version, a fingerprint of the geometry it was made for, the body's
//! length, the body, and a CRC-32 of all of it. A reader that meets a newer version keeps the record
//! as it is. A damaged record is reported, and the rest of the file still opens.
//!
//! On the document, Rhino keeps the document's user text, so the record there is written as hex in
//! pieces, each piece named with its place and the count, so a piece Rhino lost shows.

use crate::archive::Uuid;

/// The class ID Curva owns for its records. Rhino does not know it, so it keeps the records as they are.
pub const CURVA_CLASS: Uuid = Uuid::parse("0b6f3d52-4a18-4c9e-9e27-3f5a8d1c6b40");

/// The class ID of an object's recipe record: how it was made from other objects.
pub const RECIPE_CLASS: Uuid = Uuid::parse("0b6f3d52-4a18-4c9e-9e27-3f5a8d1c6b41");

/// The record format this build writes.
pub const VERSION: u32 = 1;

const MAGIC: &[u8; 4] = b"CURV";
/// Magic, version, fingerprint, body length, and the checksum at the end.
const OVERHEAD: usize = 4 + 4 + 8 + 4 + 4;
/// Hex digits per piece of a record on the document.
const PIECE: usize = 120;
/// The name every piece's key starts with.
const KEY: &str = "curva.record.";
/// The name every piece of a record on the document starts with.
pub const PIECE_KEY: &str = KEY;
/// The tag that starts a levels record's body.
const LEVELS_TAG: &[u8] = b"levels:";

/// What a record holds, once read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decoded {
    /// A record of this format, read whole.
    Current {
        /// The fingerprint of the geometry it was made for.
        fingerprint: u64,
        /// Its body, as Curva wrote it.
        body: Vec<u8>,
    },
    /// A record of a newer format. It is kept as it is and not read.
    Newer {
        /// The format version it says it has.
        version: u32,
        /// The record's bytes, to write back unchanged.
        bytes: Vec<u8>,
    },
    /// A record that cannot be read, with the reason.
    Damaged(String),
}

/// A record of `body`, made for the geometry with `fingerprint`.
#[must_use]
pub fn encode(fingerprint: u64, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(OVERHEAD + body.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&fingerprint.to_le_bytes());
    let length = u32::try_from(body.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(body);
    let sum = crc32fast::hash(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    out
}

/// Reads a record, or says why it cannot be read. Never panics on any input.
#[must_use]
pub fn decode(bytes: &[u8]) -> Decoded {
    if bytes.len() < OVERHEAD {
        return Decoded::Damaged("shorter than a record".to_owned());
    }
    if bytes.get(..4) != Some(MAGIC.as_slice()) {
        return Decoded::Damaged("not a Curva record".to_owned());
    }
    let version = u32_at(bytes, 4);
    if version > VERSION {
        return Decoded::Newer {
            version,
            bytes: bytes.to_vec(),
        };
    }
    let (data, tail) = bytes.split_at(bytes.len() - 4);
    if crc32fast::hash(data).to_le_bytes().as_slice() != tail {
        return Decoded::Damaged("checksum does not match".to_owned());
    }
    let length = u32_at(data, 16) as usize;
    if data.len() != OVERHEAD - 4 + length {
        return Decoded::Damaged("length does not match".to_owned());
    }
    let fingerprint = u64::from_le_bytes(
        data.get(8..16)
            .and_then(|b| b.try_into().ok())
            .unwrap_or([0; 8]),
    );
    Decoded::Current {
        fingerprint,
        body: data[20..].to_vec(),
    }
}

/// A fingerprint of some bytes describing a geometry (FNV-1a, 64 bits): a record whose fingerprint
/// no longer matches its object's geometry has been left behind by an edit.
#[must_use]
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The record as document user text: its hex in pieces, each piece named with its place and the
/// count of pieces.
#[must_use]
pub fn document_text(record: &[u8]) -> Vec<(String, String)> {
    let hex: Vec<u8> = record
        .iter()
        .flat_map(|b| {
            let digit = |n: u8| b"0123456789abcdef"[usize::from(n)];
            [digit(b >> 4), digit(b & 0xf)]
        })
        .collect();
    let count = hex.len().div_ceil(PIECE);
    hex.chunks(PIECE)
        .enumerate()
        .map(|(place, piece)| {
            (
                format!("{KEY}{place}of{count}"),
                String::from_utf8_lossy(piece).into_owned(),
            )
        })
        .collect()
}

/// The record read back from the document's user text, or `None` when it has no pieces. A
/// missing piece, or a bad one, is reported as damage.
#[must_use]
pub fn from_document_text(pairs: &[(String, String)]) -> Option<Decoded> {
    let mut pieces: Vec<(usize, usize, &str)> = Vec::new();
    for (key, value) in pairs {
        let Some(rest) = key.strip_prefix(KEY) else {
            continue;
        };
        let Some((place, count)) = rest.split_once("of") else {
            return Some(Decoded::Damaged(format!("bad piece key {key}")));
        };
        match (place.parse::<usize>(), count.parse::<usize>()) {
            (Ok(place), Ok(count)) => pieces.push((place, count, value.as_str())),
            _ => return Some(Decoded::Damaged(format!("bad piece key {key}"))),
        }
    }
    let count = pieces.first()?.1;
    if pieces.iter().any(|(_, c, _)| *c != count) {
        return Some(Decoded::Damaged("pieces from different records".to_owned()));
    }
    pieces.sort_by_key(|(place, _, _)| *place);
    if pieces.len() != count || pieces.iter().enumerate().any(|(i, (p, _, _))| i != *p) {
        return Some(Decoded::Damaged(format!(
            "{} of {count} pieces kept",
            pieces.len()
        )));
    }
    let hex: String = pieces.iter().map(|(_, _, text)| *text).collect();
    let Some(bytes) = unhex(&hex) else {
        return Some(Decoded::Damaged("pieces are not hex".to_owned()));
    };
    Some(decode(&bytes))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map_or(0, u32::from_le_bytes)
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
            Some(digit(pair[0])? << 4 | digit(pair[1])?)
        })
        .collect()
}

/// A record body as tagged fields: one byte of tag, a length, then the bytes. A reader keeps the
/// tags it does not know, so a later field (such as an object's level) is added as one more tag
/// and an older build still carries it through a save.
pub fn fields_encode(fields: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (tag, bytes) in fields {
        out.push(*tag);
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
    }
    out
}

/// Reads tagged fields in their order. `None` when the body is cut short or a length runs past its end.
pub fn fields_decode(body: &[u8]) -> Option<Vec<(u8, Vec<u8>)>> {
    let mut out = Vec::new();
    let mut rest = body;
    while !rest.is_empty() {
        if rest.len() < 5 {
            return None;
        }
        let tag = rest[0];
        let len = u32::from_le_bytes([rest[1], rest[2], rest[3], rest[4]]) as usize;
        let end = 5usize.checked_add(len)?;
        if rest.len() < end {
            return None;
        }
        out.push((tag, rest[5..end].to_vec()));
        rest = &rest[end..];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_reads_back_with_its_fingerprint_and_body() {
        let bytes = encode(42, b"walls");
        assert_eq!(
            decode(&bytes),
            Decoded::Current {
                fingerprint: 42,
                body: b"walls".to_vec()
            }
        );
    }

    #[test]
    fn a_changed_byte_is_damage_not_a_panic() {
        let mut bytes = encode(7, b"doors");
        let last = bytes.len() - 6;
        bytes[last] ^= 1;
        assert!(matches!(decode(&bytes), Decoded::Damaged(_)));
        for cut in 0..bytes.len() {
            assert!(matches!(decode(&bytes[..cut]), Decoded::Damaged(_)));
        }
    }

    #[test]
    fn a_newer_version_is_kept_as_it_is() {
        let mut bytes = encode(1, b"later");
        bytes[4..8].copy_from_slice(&(VERSION + 1).to_le_bytes());
        assert_eq!(
            decode(&bytes),
            Decoded::Newer {
                version: VERSION + 1,
                bytes: bytes.clone()
            }
        );
    }

    #[test]
    fn a_record_in_document_text_comes_back_whole() {
        let record = encode(9, &[0u8; 300]);
        let text = document_text(&record);
        assert!(text.len() > 1);
        assert_eq!(from_document_text(&text), Some(decode(&record)));
    }

    #[test]
    fn a_lost_piece_of_document_text_shows() {
        let record = encode(9, &[1u8; 300]);
        let mut text = document_text(&record);
        text.remove(1);
        assert!(matches!(
            from_document_text(&text),
            Some(Decoded::Damaged(_))
        ));
    }

    #[test]
    fn no_pieces_means_no_record() {
        assert_eq!(
            from_document_text(&[("Other".to_owned(), "x".to_owned())]),
            None
        );
    }
}

/// A record's body for an object: the points the object had when it was saved (what the matching
/// in `record_match` compares), then the object's own data.
#[must_use]
pub fn shape_body(points: &[[f64; 3]], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + points.len() * 24 + data.len());
    let count = u32::try_from(points.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&count.to_le_bytes());
    for p in points {
        for v in p {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out.extend_from_slice(data);
    out
}

/// Reads a body made by `shape_body`: its points and its data. `None` when it is too short for
/// the points it says it has.
#[must_use]
pub fn read_shape_body(body: &[u8]) -> Option<(Vec<[f64; 3]>, Vec<u8>)> {
    let count = u32_at(body, 0) as usize;
    let end = 4usize.checked_add(count.checked_mul(24)?)?;
    let points = body
        .get(4..end)?
        .chunks(24)
        .map(|c| {
            std::array::from_fn(|i| {
                c.get(i * 8..i * 8 + 8)
                    .and_then(|b| b.try_into().ok())
                    .map_or(0.0, f64::from_le_bytes)
            })
        })
        .collect();
    Some((points, body.get(end..)?.to_vec()))
}

#[cfg(test)]
mod shape_tests {
    use super::*;

    #[test]
    fn a_shape_body_reads_back_its_points_and_data() {
        let points = vec![[1.0, 2.0, 3.0], [-4.5, 0.0, 9.25]];
        let body = shape_body(&points, b"wall type");
        assert_eq!(
            read_shape_body(&body),
            Some((points, b"wall type".to_vec()))
        );
    }

    #[test]
    fn a_short_shape_body_is_refused() {
        let body = shape_body(&[[1.0, 2.0, 3.0]], b"");
        assert_eq!(read_shape_body(&body[..10]), None);
        assert_eq!(read_shape_body(&[]), None);
    }
}

/// The body of a levels record: the levels as JSON, after a tag that says what they are.
#[must_use]
pub fn levels_body(levels: &curva_document::levels::Levels) -> Vec<u8> {
    let mut out = LEVELS_TAG.to_vec();
    out.extend(serde_json::to_vec(levels).unwrap_or_default());
    out
}

/// The levels a body made by `levels_body` holds, or `None` for another body or damaged JSON.
#[must_use]
pub fn levels_from_body(body: &[u8]) -> Option<curva_document::levels::Levels> {
    let json = body.strip_prefix(LEVELS_TAG)?;
    // The levels end where the custom parameters begin, if they do.
    let json = match position(json, CUSTOM_TAG) {
        Some(at) => &json[..at],
        None => json,
    };
    serde_json::from_slice(json).ok()
}

/// The body of a levels record with the document's custom parameter definitions after the levels,
/// behind a separator that JSON text never holds. Without definitions this is [`levels_body`], so
/// a file without them is written as before.
#[must_use]
pub fn levels_and_parameters_body(
    levels: &curva_document::levels::Levels,
    definitions: &[curva_document::parameters::CustomDef],
) -> Vec<u8> {
    let mut out = levels_body(levels);
    if !definitions.is_empty() {
        out.extend_from_slice(CUSTOM_TAG);
        out.extend(serde_json::to_vec(definitions).unwrap_or_default());
    }
    out
}

/// The custom parameter definitions a body holds, or none when it holds none or they are damaged.
#[must_use]
pub fn parameters_from_body(body: &[u8]) -> Vec<curva_document::parameters::CustomDef> {
    match position(body, CUSTOM_TAG) {
        Some(at) => serde_json::from_slice(&body[at + CUSTOM_TAG.len()..]).unwrap_or_default(),
        None => Vec::new(),
    }
}

/// Where `needle` first occurs in `haystack`.
fn position(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod parameter_body_tests {
    use super::*;
    use curva_document::levels::Levels;
    use curva_document::parameters::{ParamType, Parameter, define};

    #[test]
    fn definitions_come_back_with_the_levels_and_a_file_without_them_is_unchanged() {
        let levels = Levels::default();
        assert_eq!(
            levels_and_parameters_body(&levels, &[]),
            levels_body(&levels)
        );
        let mut defs = Vec::new();
        let p = Parameter::new(
            "Finish",
            ParamType::List(vec!["Glass".into(), "Timber".into()]),
            "timber",
        )
        .unwrap();
        define(&mut defs, "IfcWall", p).unwrap();
        let body = levels_and_parameters_body(&levels, &defs);
        assert_eq!(levels_from_body(&body), Some(levels));
        assert_eq!(parameters_from_body(&body), defs);
        assert!(parameters_from_body(&levels_body(&Levels::default())).is_empty());
    }
}

const CUSTOM_TAG: &[u8] = b"\x1ecustom:";

#[cfg(test)]
mod fields_tests {
    use super::*;

    #[test]
    fn fields_keep_their_order_and_the_tags_an_older_build_does_not_know() {
        let fields = vec![
            (1u8, b"level".to_vec()),
            (200u8, vec![7, 8, 9]),
            (2u8, Vec::new()),
        ];
        let body = fields_encode(&fields);
        assert_eq!(fields_decode(&body), Some(fields));
    }

    #[test]
    fn a_cut_short_field_is_refused_not_read() {
        let body = fields_encode(&[(1u8, b"level".to_vec())]);
        assert_eq!(fields_decode(&body[..body.len() - 1]), None);
        assert_eq!(fields_decode(&body[..3]), None);
    }
}
