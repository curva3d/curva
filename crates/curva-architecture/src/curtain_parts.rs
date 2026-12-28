//! The parts of a curtain wall style (VisualARQ's types 3 and 4): a wall split into parts one above
//! the other, or side by side, each with its own size. A part's size is a share of the whole as a
//! percentage, or a length in millimetres; the last part takes what is left when the sizes do not
//! add up to the whole. A style with no parts list has one part, the whole wall, so nothing changes
//! for a wall that has none.

use serde_json::{Map, Value, json};

/// The key of the parts list in a curtain wall's values.
pub const PARTS: &str = "parts";

/// How big one part is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PartSize {
    /// A share of the whole wall, in percent.
    Percent(f64),
    /// A length, in millimetres.
    Length(f64),
}

/// One part's place along the whole: where it starts and how long it is, in the same unit as the
/// whole it divides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// Where the part starts, from the wall's start.
    pub start: f64,
    /// How long the part is.
    pub length: f64,
}

/// Divides `whole` into bands for the given part sizes, in order. A part takes its size, and the
/// last part takes what is left (never less than nothing). With no sizes, the whole is one band.
#[must_use]
pub fn bands(whole: f64, sizes: &[PartSize]) -> Vec<Band> {
    if sizes.is_empty() {
        return vec![Band {
            start: 0.0,
            length: whole,
        }];
    }
    let mut out = Vec::with_capacity(sizes.len());
    let mut start = 0.0;
    for (index, size) in sizes.iter().enumerate() {
        let left = (whole - start).max(0.0);
        let length = if index + 1 == sizes.len() {
            left
        } else {
            match *size {
                PartSize::Percent(percent) => whole * percent / 100.0,
                PartSize::Length(length) => length,
            }
            .clamp(0.0, left)
        };
        out.push(Band { start, length });
        start += length;
    }
    out
}

/// The parts list as a value of a curtain wall: each part is `{"percent": n}` or `{"length": n}`.
#[must_use]
pub fn parts_value(sizes: &[PartSize]) -> Value {
    Value::Array(
        sizes
            .iter()
            .map(|size| match size {
                PartSize::Percent(percent) => json!({ "percent": percent }),
                PartSize::Length(length) => json!({ "length": length }),
            })
            .collect(),
    )
}

/// The parts of a curtain wall's values. A missing or unreadable list is one whole part, and a part
/// that is neither a percentage nor a length is left out.
#[must_use]
pub fn parts_of(values: &Map<String, Value>) -> Vec<PartSize> {
    let Some(list) = values.get(PARTS).and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|part| {
            if let Some(percent) = part.get("percent").and_then(Value::as_f64) {
                Some(PartSize::Percent(percent))
            } else {
                part.get("length")
                    .and_then(Value::as_f64)
                    .map(PartSize::Length)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_parts_is_one_band_for_the_whole() {
        assert_eq!(
            bands(3000.0, &[]),
            vec![Band {
                start: 0.0,
                length: 3000.0
            }]
        );
    }

    #[test]
    fn percentages_divide_the_whole_and_the_last_part_takes_the_rest() {
        let got = bands(3000.0, &[PartSize::Percent(30.0), PartSize::Percent(30.0)]);
        assert_eq!(got.len(), 2);
        assert!((got[0].length - 900.0).abs() < 1e-9);
        assert!((got[1].start - 900.0).abs() < 1e-9);
        assert!((got[1].length - 2100.0).abs() < 1e-9);
    }

    #[test]
    fn lengths_are_taken_as_they_are_and_a_part_past_the_end_is_cut_short() {
        let got = bands(
            2000.0,
            &[PartSize::Length(1500.0), PartSize::Length(1500.0)],
        );
        assert!((got[0].length - 1500.0).abs() < 1e-9);
        assert!((got[1].start - 1500.0).abs() < 1e-9);
        assert!((got[1].length - 500.0).abs() < 1e-9);
    }

    #[test]
    fn the_bands_always_add_up_to_the_whole() {
        for sizes in [
            vec![PartSize::Percent(10.0)],
            vec![PartSize::Percent(60.0), PartSize::Length(400.0)],
            vec![PartSize::Length(5000.0), PartSize::Percent(50.0)],
        ] {
            let got = bands(3000.0, &sizes);
            let total: f64 = got.iter().map(|b| b.length).sum();
            assert!((total - 3000.0).abs() < 1e-9, "{sizes:?} gave {got:?}");
        }
    }

    #[test]
    fn the_parts_list_round_trips_and_a_wall_without_one_has_none() {
        let sizes = vec![PartSize::Percent(25.0), PartSize::Length(1200.0)];
        let mut values = Map::new();
        values.insert(PARTS.to_owned(), parts_value(&sizes));
        assert_eq!(parts_of(&values), sizes);
        assert!(parts_of(&Map::new()).is_empty());
    }
}

/// How a wall's parts are arranged: one above the other (type 3), or side by side (type 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrangement {
    /// Parts one above the other.
    Stacked,
    /// Parts side by side.
    Side,
}

/// The key of the arrangement in a curtain wall's values.
pub const ARRANGEMENT: &str = "arrangement";

/// One part of a wall: its size, and its own division and spandrel where it has them. A field left
/// out is the wall's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// How big the part is.
    pub size: PartSize,
    /// Its own module across, in millimetres, if it has one.
    pub module: Option<f64>,
    /// Its own row height, in millimetres, if it has one.
    pub row: Option<f64>,
    /// Its own spandrel height, in millimetres, if it has one.
    pub spandrel: Option<f64>,
}

impl Part {
    /// A part of the given size with the wall's own division and spandrel.
    #[must_use]
    pub fn of(size: PartSize) -> Self {
        Self {
            size,
            module: None,
            row: None,
            spandrel: None,
        }
    }
}

/// Why a part list edit is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartError {
    /// There is no part at that index.
    NoSuchPart,
    /// The last part cannot be removed: a wall has at least one.
    LastPart,
}

/// Adds a part at `at` (or at the end when `at` is `None`), returning its index.
///
/// # Errors
///
/// [`PartError::NoSuchPart`] when `at` is past the end of the list.
pub fn add(parts: &mut Vec<Part>, at: Option<usize>, part: Part) -> Result<usize, PartError> {
    let index = at.unwrap_or(parts.len());
    if index > parts.len() {
        return Err(PartError::NoSuchPart);
    }
    parts.insert(index, part);
    Ok(index)
}

/// Removes the part at `index`. The last part stays, since a wall has at least one.
///
/// # Errors
///
/// [`PartError::NoSuchPart`] or [`PartError::LastPart`].
pub fn remove(parts: &mut Vec<Part>, index: usize) -> Result<Part, PartError> {
    if index >= parts.len() {
        return Err(PartError::NoSuchPart);
    }
    if parts.len() == 1 {
        return Err(PartError::LastPart);
    }
    Ok(parts.remove(index))
}

/// Moves the part at `from` so that it ends up at `to`, the others keeping their order.
///
/// # Errors
///
/// [`PartError::NoSuchPart`] when either index is out of range.
pub fn reorder(parts: &mut Vec<Part>, from: usize, to: usize) -> Result<(), PartError> {
    if from >= parts.len() || to >= parts.len() {
        return Err(PartError::NoSuchPart);
    }
    let part = parts.remove(from);
    parts.insert(to, part);
    Ok(())
}

/// The arrangement of a wall's parts; stacked when none is written.
#[must_use]
pub fn arrangement_of(values: &Map<String, Value>) -> Arrangement {
    match values.get(ARRANGEMENT).and_then(Value::as_str) {
        Some("side") => Arrangement::Side,
        _ => Arrangement::Stacked,
    }
}

/// Writes the arrangement of a wall's parts into its values.
pub fn set_arrangement(values: &mut Map<String, Value>, arrangement: Arrangement) {
    let name = match arrangement {
        Arrangement::Stacked => "stacked",
        Arrangement::Side => "side",
    };
    values.insert(ARRANGEMENT.to_owned(), Value::String(name.to_owned()));
}

/// The full parts of a wall's values, each with its own division and spandrel where it has them.
/// A part that is neither a percentage nor a length is left out.
#[must_use]
pub fn full_parts_of(values: &Map<String, Value>) -> Vec<Part> {
    let Some(list) = values.get(PARTS).and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| {
            let size = if let Some(percent) = entry.get("percent").and_then(Value::as_f64) {
                PartSize::Percent(percent)
            } else {
                PartSize::Length(entry.get("length").and_then(Value::as_f64)?)
            };
            let field = |name: &str| entry.get(name).and_then(Value::as_f64);
            Some(Part {
                size,
                module: field("module"),
                row: field("row"),
                spandrel: field("spandrel"),
            })
        })
        .collect()
}

/// Writes the full parts into a wall's values: each part keeps its size and whichever of its own
/// division and spandrel it has.
pub fn set_full_parts(values: &mut Map<String, Value>, parts: &[Part]) {
    let list: Vec<Value> = parts
        .iter()
        .map(|part| {
            let mut entry = match part.size {
                PartSize::Percent(percent) => json!({ "percent": percent }),
                PartSize::Length(length) => json!({ "length": length }),
            };
            for (name, value) in [
                ("module", part.module),
                ("row", part.row),
                ("spandrel", part.spandrel),
            ] {
                if let (Some(value), Some(object)) = (value, entry.as_object_mut()) {
                    object.insert(name.to_owned(), json!(value));
                }
            }
            entry
        })
        .collect();
    values.insert(PARTS.to_owned(), Value::Array(list));
}

#[cfg(test)]
mod edit_tests {
    use super::*;

    fn sizes(parts: &[Part]) -> Vec<PartSize> {
        parts.iter().map(|p| p.size).collect()
    }

    #[test]
    fn parts_are_added_at_a_place_or_at_the_end() {
        let mut parts = vec![Part::of(PartSize::Percent(50.0))];
        add(&mut parts, None, Part::of(PartSize::Length(900.0))).unwrap();
        add(&mut parts, Some(0), Part::of(PartSize::Percent(10.0))).unwrap();
        assert_eq!(
            sizes(&parts),
            [
                PartSize::Percent(10.0),
                PartSize::Percent(50.0),
                PartSize::Length(900.0)
            ]
        );
        assert_eq!(
            add(&mut parts, Some(9), Part::of(PartSize::Percent(1.0))),
            Err(PartError::NoSuchPart)
        );
    }

    #[test]
    fn the_last_part_cannot_be_removed() {
        let mut parts = vec![
            Part::of(PartSize::Percent(50.0)),
            Part::of(PartSize::Percent(50.0)),
        ];
        assert!(remove(&mut parts, 0).is_ok());
        assert_eq!(remove(&mut parts, 0), Err(PartError::LastPart));
        assert_eq!(remove(&mut parts, 3), Err(PartError::NoSuchPart));
    }

    #[test]
    fn a_part_is_moved_and_the_others_keep_their_order() {
        let mut parts = vec![
            Part::of(PartSize::Percent(10.0)),
            Part::of(PartSize::Percent(20.0)),
            Part::of(PartSize::Percent(30.0)),
        ];
        reorder(&mut parts, 0, 2).unwrap();
        assert_eq!(
            sizes(&parts),
            [
                PartSize::Percent(20.0),
                PartSize::Percent(30.0),
                PartSize::Percent(10.0)
            ]
        );
    }

    #[test]
    fn the_arrangement_and_each_parts_own_division_round_trip() {
        let mut values = Map::new();
        assert_eq!(arrangement_of(&values), Arrangement::Stacked);
        set_arrangement(&mut values, Arrangement::Side);
        assert_eq!(arrangement_of(&values), Arrangement::Side);
        let mut own = Part::of(PartSize::Length(1200.0));
        own.module = Some(900.0);
        own.spandrel = Some(600.0);
        set_full_parts(&mut values, &[own, Part::of(PartSize::Percent(50.0))]);
        let back = full_parts_of(&values);
        assert_eq!(back, vec![own, Part::of(PartSize::Percent(50.0))]);
        assert_eq!(bands(3000.0, &sizes(&back))[1].length, 1800.0);
    }
}
