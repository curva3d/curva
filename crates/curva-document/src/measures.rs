//! How an OPO object's numbers show in tags and schedules. OPO keeps lengths, areas and volumes in
//! metres, whatever the model's unit. A section's sizes (width, depth, thicknesses) show in
//! millimetres with no decimals; other lengths show in metres to three decimals; areas and volumes
//! in metres squared and cubed to two. A model in feet or inches shows its lengths and sizes as it
//! shows its own (`units::format_length`), and its areas and volumes in its unit squared and cubed.
//! Trailing zeros are dropped, and a whole number loses its point.

use crate::Unit;
use crate::units::{LengthDisplay, format_length};

/// What a parameter measures, by its name in OPO.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A section's size: a width, a depth, a thickness, a diameter.
    Section,
    /// A length along something: a height, a length, an extension, an elevation.
    Length,
    /// An area.
    Area,
    /// A volume.
    Volume,
    /// Anything else: a count, a ratio, an angle.
    Other,
}

/// What a parameter measures, from its name.
#[must_use]
pub fn kind_of(field: &str) -> Kind {
    let name = field.to_ascii_lowercase();
    if matches!(name.as_str(), "width" | "depth" | "diameter" | "thickness")
        || name.ends_with("_thickness")
    {
        Kind::Section
    } else if name.contains("volume") {
        Kind::Volume
    } else if name.contains("area") {
        Kind::Area
    } else if matches!(name.as_str(), "length" | "perimeter")
        || name.ends_with("height")
        || name.ends_with("elevation")
        || name.ends_with("extension")
    {
        Kind::Length
    } else {
        Kind::Other
    }
}

/// Whether the unit is metric: millimetres or metres.
fn metric(unit: Unit) -> bool {
    matches!(unit, Unit::Millimetres | Unit::Metres)
}

/// How much one of `unit` raised to `power` is in metres raised to `power`: 1 when the model is
/// metric, since its areas and volumes are then in metres.
fn scale(unit: Unit, power: i32) -> f64 {
    if metric(unit) {
        1.0
    } else {
        (unit.millimetres() / 1000.0).powi(power)
    }
}

/// Drops the zeros after a decimal point, and the point too if nothing follows it.
fn trimmed(text: String) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// An OPO number of `field` in the model's way. `value` is in metres, as OPO keeps it; the words
/// carry no unit (see [`suffix`]).
#[must_use]
pub fn number_words(value: f64, field: &str, unit: Unit, display: LengthDisplay) -> String {
    let millimetres = value * 1000.0;
    match kind_of(field) {
        Kind::Section if metric(unit) => format!("{millimetres:.0}"),
        Kind::Length if metric(unit) => trimmed(format!("{value:.3}")),
        Kind::Section | Kind::Length => {
            format_length(millimetres / unit.millimetres(), unit, display)
        }
        Kind::Area => trimmed(format!("{:.2}", value / scale(unit, 2))),
        Kind::Volume => trimmed(format!("{:.2}", value / scale(unit, 3))),
        Kind::Other => trimmed(format!("{value:.2}")),
    }
}

/// The unit a number of `field` is shown in, after it in a tag, or in a schedule's heading. Empty
/// where the number carries its own unit (feet and inches) or has none.
#[must_use]
pub fn suffix(field: &str, unit: Unit) -> String {
    match kind_of(field) {
        Kind::Section if metric(unit) => "mm".to_owned(),
        Kind::Length if metric(unit) => "m".to_owned(),
        Kind::Area if metric(unit) => "m²".to_owned(),
        Kind::Volume if metric(unit) => "m³".to_owned(),
        Kind::Area => format!("{}²", unit.symbol()),
        Kind::Volume => format!("{}³", unit.symbol()),
        Kind::Section | Kind::Length | Kind::Other => String::new(),
    }
}

/// A schedule's heading for `field`: its name, with its unit in brackets where it has one.
#[must_use]
pub fn heading(field: &str, unit: Unit) -> String {
    let unit = suffix(field, unit);
    if unit.is_empty() {
        field.to_owned()
    } else {
        format!("{field} ({unit})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STANDARD: LengthDisplay = LengthDisplay {
        decimals: false,
        denominator: 16,
    };

    #[test]
    fn a_section_shows_in_millimetres_without_decimals() {
        assert_eq!(
            number_words(0.125, "width", Unit::Millimetres, STANDARD),
            "125"
        );
        assert_eq!(
            number_words(0.125, "web_thickness", Unit::Metres, STANDARD),
            "125"
        );
    }

    #[test]
    fn a_length_shows_in_metres_to_three_decimals_without_trailing_zeros() {
        assert_eq!(
            number_words(3.0, "height", Unit::Millimetres, STANDARD),
            "3"
        );
        assert_eq!(
            number_words(3.25, "length", Unit::Millimetres, STANDARD),
            "3.25"
        );
        assert_eq!(
            number_words(2.8126, "height", Unit::Millimetres, STANDARD),
            "2.813"
        );
    }

    #[test]
    fn an_area_and_a_volume_show_to_two_decimals() {
        assert_eq!(
            number_words(69.28202, "slopes_area", Unit::Millimetres, STANDARD),
            "69.28"
        );
        assert_eq!(number_words(1.5, "volume", Unit::Metres, STANDARD), "1.5");
    }

    #[test]
    fn a_feet_model_follows_its_own_way_for_sizes_and_lengths() {
        // 125 mm is 0.41 ft, so 4 15/16 inches to the finest sixteenth.
        let shown = number_words(0.125, "width", Unit::Feet, STANDARD);
        assert!(shown.contains('"') || shown.contains('\''), "{shown}");
    }

    #[test]
    fn suffixes_follow_the_unit_and_feet_and_inches_carry_their_own() {
        assert_eq!(suffix("width", Unit::Millimetres), "mm");
        assert_eq!(suffix("height", Unit::Metres), "m");
        assert_eq!(suffix("slopes_area", Unit::Millimetres), "m²");
        assert_eq!(suffix("width", Unit::Feet), "");
        assert_eq!(suffix("slopes_area", Unit::Feet), "ft²");
        assert_eq!(suffix("slope", Unit::Millimetres), "");
    }

    #[test]
    fn a_heading_carries_its_unit_in_brackets() {
        assert_eq!(heading("width", Unit::Millimetres), "width (mm)");
        assert_eq!(heading("slope", Unit::Millimetres), "slope");
    }
}
