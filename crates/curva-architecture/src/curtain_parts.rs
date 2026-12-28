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
