//! Showing and reading lengths in a model's unit (spec `feedback-0.4.2.md` §3): millimetres and
//! metres as decimals; feet as architectural feet-and-inches (`5'-3 1/2"`) and inches as inches
//! and fractions (`63 1/2"`), or either as decimals. Typing accepts any of these forms in any
//! unit, and a typed unit is converted to the model's.

use crate::Unit;
use serde::{Deserialize, Serialize};

/// How a model shows feet and inches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LengthDisplay {
    /// Decimals (`5.29'`, `63.5"`) instead of fractions.
    pub decimals: bool,
    /// The finest fraction of an inch shown: 2, 4, 8, 16, 32 or 64.
    pub denominator: u32,
    /// Decimal places in a metric length, or in feet and inches as decimals: 0 to 6. Files saved
    /// before it was kept show three.
    #[serde(default = "default_precision")]
    pub precision: u32,
}

/// The decimal places a length shows when a file says none: three, as before.
fn default_precision() -> u32 {
    3
}

impl Default for LengthDisplay {
    fn default() -> Self {
        Self {
            decimals: false,
            denominator: 16,
            precision: default_precision(),
        }
    }
}

impl LengthDisplay {
    /// The fractions on offer, from coarsest to finest.
    pub const DENOMINATORS: [u32; 6] = [2, 4, 8, 16, 32, 64];

    /// Whether it is the usual display, which files leave out.
    #[must_use]
    pub fn is_standard(&self) -> bool {
        *self == Self::default()
    }
}

/// The grid's usual snap step in `unit`: 100 mm, 0.1 m, an inch in inches, and an inch in feet.
#[must_use]
pub fn snap_step_of(unit: Unit) -> f64 {
    match unit {
        Unit::Millimetres => 100.0,
        Unit::Metres => 0.1,
        Unit::Feet => 1.0 / 12.0,
        Unit::Inches => 1.0,
    }
}

/// A length in `unit`, as the model shows it.
#[must_use]
pub fn format_length(value: f64, unit: Unit, display: LengthDisplay) -> String {
    match unit {
        Unit::Millimetres | Unit::Metres => format!(
            "{value:.prec$} {}",
            unit.symbol(),
            prec = display.precision.min(6) as usize
        ),
        Unit::Feet if display.decimals => format!("{}'", decimals(value, display.precision)),
        Unit::Inches if display.decimals => format!("{}\"", decimals(value, display.precision)),
        Unit::Feet => feet_and_inches(value * 12.0, display.denominator),
        Unit::Inches => inches(value, display.denominator),
    }
}

/// An area in `unit` squared.
#[must_use]
pub fn format_area(value: f64, unit: Unit) -> String {
    format!("{value:.3} {}²", unit.symbol())
}

/// A volume in `unit` cubed.
#[must_use]
pub fn format_volume(value: f64, unit: Unit) -> String {
    format!("{value:.3} {}³", unit.symbol())
}

/// Up to `precision` decimals, without trailing zeros.
fn decimals(value: f64, precision: u32) -> String {
    let text = format!("{value:.prec$}", prec = precision.min(6) as usize);
    // Zeros are trimmed only after a decimal point: with no decimals, 100 stays 100.
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text.as_str()
    };
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// Whole units and a reduced fraction of `1/denominator`, rounded to the nearest; the sign, the
/// whole part and the fraction's numerator and denominator.
fn split(value: f64, denominator: u32) -> (bool, u64, u64, u64) {
    let denominator = u64::from(denominator.max(1));
    // Lengths are far below 2^53 sixty-fourths, so the rounding is exact enough.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let steps = (value.abs() * denominator as f64).round() as u64;
    let negative = value < 0.0 && steps > 0;
    let (whole, mut top) = (steps / denominator, steps % denominator);
    let mut bottom = denominator;
    while top > 0 && top % 2 == 0 && bottom % 2 == 0 {
        top /= 2;
        bottom /= 2;
    }
    (negative, whole, top, bottom)
}

fn fraction(whole: u64, top: u64, bottom: u64, leave_zero: bool) -> String {
    match (whole, top) {
        (0, 0) if leave_zero => String::new(),
        (w, 0) => w.to_string(),
        (0, t) => format!("{t}/{bottom}"),
        (w, t) => format!("{w} {t}/{bottom}"),
    }
}

/// `63 1/2"`.
fn inches(value: f64, denominator: u32) -> String {
    let (negative, whole, top, bottom) = split(value, denominator);
    let sign = if negative { "-" } else { "" };
    format!("{sign}{}\"", fraction(whole, top, bottom, false))
}

/// `5'-3 1/2"` from a length in inches.
fn feet_and_inches(total_inches: f64, denominator: u32) -> String {
    let (negative, whole, top, bottom) = split(total_inches, denominator);
    let sign = if negative { "-" } else { "" };
    let (feet, inches) = (whole / 12, whole % 12);
    format!("{sign}{feet}'-{}\"", fraction(inches, top, bottom, false))
}

/// A typed length in `unit`: a plain number is already in it; a number with a unit (`20mm`,
/// `1.6m`, `5ft`, `63in`, `5'`, `3/8"`), or feet and inches together (`5'3"`, `5'-3 1/2"`,
/// `5ft 3in`), is converted to it. Fractions (`1/2`, `3 1/2`) work anywhere a number does.
#[must_use]
pub fn parse_length(text: &str, unit: Unit) -> Option<f64> {
    let text = text.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    if let Ok(value) = text.parse::<f64>() {
        return value.is_finite().then_some(value);
    }
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(&text)),
    };
    let mut parts = Parser { rest: rest.trim() };
    let mut millimetres = 0.0;
    let mut any_unit = false;
    let mut after_feet = false;
    let mut plain = None;
    while !parts.rest.is_empty() {
        let amount = parts.amount()?;
        match parts.unit() {
            Some(found) => {
                millimetres += amount * found;
                any_unit = true;
                after_feet = found == FOOT;
                // A dash may join feet to the inches after them: `5'-3"`.
                if after_feet {
                    parts.rest = parts.rest.trim_start();
                    if let Some(rest) = parts.rest.strip_prefix('-') {
                        parts.rest = rest;
                    }
                }
            }
            // A bare number after feet is inches (`5' 3`); otherwise it must stand alone.
            None if after_feet => {
                millimetres += amount * INCH;
                after_feet = false;
            }
            None if !any_unit && plain.is_none() => plain = Some(amount),
            None => return None,
        }
        parts.rest = parts.rest.trim_start();
    }
    let value = match (plain, any_unit) {
        (Some(_), true) => return None,
        (Some(amount), false) => amount,
        (None, true) => millimetres / unit.millimetres(),
        (None, false) => return None,
    };
    let value = if negative { -value } else { value };
    value.is_finite().then_some(value)
}

const INCH: f64 = 25.4;
const FOOT: f64 = 304.8;

/// What is left of a typed length.
struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    /// A number, a fraction (`3/8`) or a whole and a fraction (`3 1/2`).
    fn amount(&mut self) -> Option<f64> {
        let first = self.number()?;
        if let Some(rest) = self.rest.strip_prefix('/') {
            self.rest = rest;
            let bottom = self.number()?;
            return (bottom != 0.0).then(|| first / bottom);
        }
        // `3 1/2`: a whole number, a space, then a fraction.
        let saved = self.rest;
        let spaced = self.rest.trim_start();
        if spaced.len() < self.rest.len() {
            self.rest = spaced;
            if let Some(top) = self.number()
                && let Some(rest) = self.rest.strip_prefix('/')
            {
                self.rest = rest;
                if let Some(bottom) = self.number().filter(|b| *b != 0.0) {
                    return Some(first + top / bottom);
                }
            }
            self.rest = saved;
        }
        Some(first)
    }

    fn number(&mut self) -> Option<f64> {
        let end = self
            .rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(self.rest.len());
        let (digits, rest) = self.rest.split_at(end);
        let value = digits.parse::<f64>().ok()?;
        self.rest = rest;
        Some(value)
    }

    /// A unit right after a number, perhaps after a space: its size in millimetres.
    fn unit(&mut self) -> Option<f64> {
        let trimmed = self.rest.trim_start();
        for (names, size) in UNITS {
            for name in names {
                if let Some(rest) = trimmed.strip_prefix(name) {
                    // A unit word must end there, so `m` is not read from `mm`.
                    let ends = !rest.starts_with(|c: char| c.is_ascii_alphabetic());
                    if ends {
                        self.rest = rest;
                        return Some(size);
                    }
                }
            }
        }
        None
    }
}

/// Units that can be typed, longest names first.
const UNITS: [(&[&str], f64); 6] = [
    (&["millimetres", "millimeters", "mm"], 1.0),
    (&["centimetres", "centimeters", "cm"], 10.0),
    (&["metres", "meters", "m"], 1000.0),
    (&["feet", "foot", "ft", "'", "′"], FOOT),
    (&["inches", "inch", "in", "\"", "″"], INCH),
    (&["kilometres", "kilometers", "km"], 1_000_000.0),
];

impl crate::Document {
    /// The grid's snap step in the model's unit: the file's, or the unit's usual one.
    #[must_use]
    pub fn grid_snap_step(&self) -> f64 {
        // A file that keeps no grid step snaps as it always did: one unit of the model's numbers.
        self.state.grid_snap.unwrap_or(1.0)
    }

    /// Sets the grid's snap step, spacing and major-line count; `None` takes the unit's usual value
    /// (spacing `None` is spaced by distance, as before).
    pub fn set_grid(&mut self, snap: Option<f64>, spacing: Option<f64>, major: Option<i32>) {
        self.state.grid_snap = snap.filter(|s| s.is_finite() && *s > 0.0);
        self.state.grid_spacing = spacing.filter(|s| s.is_finite() && *s > 0.0);
        self.state.grid_major = major.filter(|m| *m >= 1);
    }

    /// Changes the model's unit. With `scale`, everything is resized about the origin to keep
    /// its real size, as Rhino offers; otherwise the numbers stay as they are.
    pub fn set_unit(&mut self, unit: Unit, scale: bool) {
        let factor = self.state.unit.millimetres() / unit.millimetres();
        if scale && (factor - 1.0).abs() > f64::EPSILON {
            let ids: Vec<u64> = self.state.objects.iter().map(|o| o.id).collect();
            self.transform(&ids, &curva_kernel::Similarity::scaling([0.0; 3], factor));
            self.scale_levels(factor);
            // A tolerance the file set is a length in the model's unit, so it scales with the model.
            self.state.tolerance = self.state.tolerance.map(|t| t * factor);
        }
        // A grid step still at the new-model value follows the unit it is now measured in.
        if self.state.grid_snap == Some(snap_step_of(self.state.unit)) {
            self.state.grid_snap = Some(snap_step_of(unit));
        }
        self.state.unit = unit;
    }

    /// The file's absolute tolerance: the one set for it, or else the unit's own.
    #[must_use]
    pub fn tolerance(&self) -> f64 {
        self.state
            .tolerance
            .unwrap_or_else(|| self.state.unit.tolerance())
    }

    /// Sets the file's tolerance; `None` takes the unit's value again.
    pub fn set_tolerance(&mut self, tolerance: Option<f64>) {
        self.state.tolerance = tolerance.filter(|t| *t > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRACTIONS: LengthDisplay = LengthDisplay {
        decimals: false,
        denominator: 16,
        precision: 3,
    };

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9)
    }

    #[test]
    fn feet_show_as_feet_and_inches_with_fractions() {
        let show = |feet: f64| format_length(feet, Unit::Feet, FRACTIONS);
        assert_eq!(show(5.0 + 3.5 / 12.0), "5'-3 1/2\"");
        assert_eq!(show(5.0), "5'-0\"");
        assert_eq!(show(0.5 / 12.0), "0'-1/2\"");
        assert_eq!(show(-(1.0 + 1.0 / 12.0)), "-1'-1\"");
        // Rounding up to a whole foot carries over.
        assert_eq!(show(1.0 - 0.001 / 12.0), "1'-0\"");
    }

    #[test]
    fn inches_show_with_fractions_reduced() {
        let show = |inches: f64, d: u32| {
            format_length(
                inches,
                Unit::Inches,
                LengthDisplay {
                    decimals: false,
                    denominator: d,
                    precision: 3,
                },
            )
        };
        assert_eq!(show(63.5, 16), "63 1/2\"");
        assert_eq!(show(0.375, 64), "3/8\"");
        assert_eq!(show(0.3, 2), "1/2\"");
        assert_eq!(show(10.0, 16), "10\"");
    }

    #[test]
    fn the_decimal_places_follow_the_precision() {
        let two = LengthDisplay {
            precision: 2,
            ..LengthDisplay::default()
        };
        assert_eq!(format_length(1.23456, Unit::Metres, two), "1.23 m");
        assert_eq!(
            format_length(1.0, Unit::Metres, LengthDisplay::default()),
            "1.000 m"
        );
        let one_feet = LengthDisplay {
            decimals: true,
            precision: 1,
            ..LengthDisplay::default()
        };
        assert_eq!(format_length(1.26, Unit::Feet, one_feet), "1.3'");
    }

    #[test]
    fn decimals_can_be_chosen_instead() {
        let decimals = LengthDisplay {
            decimals: true,
            denominator: 16,
            precision: 3,
        };
        assert_eq!(format_length(5.29, Unit::Feet, decimals), "5.29'");
        assert_eq!(format_length(63.5, Unit::Inches, decimals), "63.5\"");
        assert_eq!(
            format_length(12.5, Unit::Millimetres, FRACTIONS),
            "12.500 mm"
        );
    }

    #[test]
    fn every_typed_form_is_read_in_any_unit() {
        let feet = |text: &str| parse_length(text, Unit::Feet);
        assert!(close(feet("5'3\""), 5.25));
        assert!(close(feet("5'-3 1/2\""), 5.0 + 3.5 / 12.0));
        assert!(close(feet("5ft"), 5.0));
        assert!(close(feet("5ft 3in"), 5.25));
        assert!(close(feet("5' 3"), 5.25));
        assert!(close(feet("63in"), 5.25));
        assert!(close(feet("63.5"), 63.5));
        assert!(close(feet("-2'"), -2.0));
        let millimetres = |text: &str| parse_length(text, Unit::Millimetres);
        assert!(close(millimetres("1.6m"), 1600.0));
        assert!(close(millimetres("20mm"), 20.0));
        assert!(close(millimetres("2 cm"), 20.0));
        assert!(close(millimetres("3/8\""), 9.525));
        assert!(close(millimetres("1/2"), 0.5));
        assert!(close(millimetres("3 1/2"), 3.5));
        assert!(close(parse_length("1ft", Unit::Inches), 12.0));
    }

    #[test]
    fn nonsense_is_not_a_length() {
        for text in ["", "abc", "5'x", "3/0", "5 6", "2m 3", "--1", "1.2.3"] {
            assert_eq!(parse_length(text, Unit::Millimetres), None, "{text}");
        }
    }
}

#[cfg(test)]
mod tolerance_tests {
    use crate::{Document, Unit};

    #[test]
    fn the_tolerance_is_the_units_until_the_file_sets_one() {
        let mut doc = Document::default();
        assert_eq!(doc.tolerance(), Unit::Millimetres.tolerance());
        doc.set_tolerance(Some(0.5));
        assert_eq!(doc.tolerance(), 0.5);
        doc.set_tolerance(None);
        assert_eq!(doc.tolerance(), Unit::Millimetres.tolerance());
    }

    #[test]
    fn a_set_tolerance_scales_with_the_model_on_a_change_of_unit() {
        let mut doc = Document::default();
        doc.set_tolerance(Some(0.5));
        doc.set_unit(Unit::Metres, true);
        assert!((doc.tolerance() - 0.0005).abs() < 1e-12);
        doc.set_unit(Unit::Metres, false);
        assert!((doc.tolerance() - 0.0005).abs() < 1e-12);
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn zero_decimals_keep_the_whole_number() {
        let none = LengthDisplay {
            decimals: true,
            precision: 0,
            ..LengthDisplay::default()
        };
        assert_eq!(format_length(100.0, Unit::Feet, none), "100'");
        assert_eq!(format_length(0.4, Unit::Feet, none), "0'");
    }

    #[test]
    fn a_grid_step_that_is_not_positive_is_not_kept() {
        let mut doc = crate::Document::default();
        doc.set_grid(Some(0.0), None, None);
        assert_eq!(doc.grid_snap_step(), 100.0);
        doc.set_grid(Some(5.0), None, None);
        assert_eq!(doc.grid_snap_step(), 5.0);
    }
}

#[cfg(test)]
mod grid_default_tests {
    use super::*;

    #[test]
    fn a_new_file_snaps_to_a_hundred_millimetres_and_an_old_one_as_before() {
        let fresh = crate::Document::default();
        assert_eq!(fresh.grid_snap_step(), 100.0);
        let mut old = crate::Document::default();
        old.set_grid(None, None, None);
        assert_eq!(old.grid_snap_step(), 1.0);
    }

    #[test]
    fn a_new_metre_model_snaps_to_a_tenth_of_a_metre() {
        let mut doc = crate::Document::default();
        doc.set_unit(Unit::Metres, false);
        assert!((doc.grid_snap_step() - 0.1).abs() < 1e-12);
    }

    #[test]
    fn a_non_positive_spacing_or_major_count_is_dropped() {
        let mut doc = crate::Document::default();
        doc.set_grid(Some(5.0), Some(-1.0), Some(0));
        assert_eq!(doc.state().grid_spacing, None);
        assert_eq!(doc.state().grid_major, None);
    }
}
