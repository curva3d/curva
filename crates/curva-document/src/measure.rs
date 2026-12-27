//! What a setting's number is measured in, and how what a person types goes back to what OPO keeps.
//!
//! OPO keeps every length in metres. A person sees it in the model's own unit, with the unit beside
//! it. The numbers and their units live here, so the command line and the panels share them; the
//! widgets that draw a [`Measure`] are in the app.

use crate::state::Unit;

/// How a setting's number is shown, and how what is typed goes back to what OPO keeps.
#[derive(Clone, Copy, Debug)]
pub struct Measure {
    /// The model's unit, for a length.
    length: Option<Unit>,
    /// What stands after the number.
    suffix: &'static str,
}

impl Measure {
    /// The measure of a setting of the kind its object's definition gives it, in a model in `unit`.
    #[must_use]
    pub fn of(kind: &str, unit: Unit) -> Self {
        match kind {
            "length" => Self::length(unit),
            "angle" => Self {
                length: None,
                suffix: "°",
            },
            _ => Self {
                length: None,
                suffix: "",
            },
        }
    }

    /// A length, in a model in `unit`.
    #[must_use]
    pub fn length(unit: Unit) -> Self {
        let suffix = match unit {
            Unit::Millimetres => " mm",
            Unit::Metres => " m",
            Unit::Feet => " ft",
            Unit::Inches => " in",
        };
        Self {
            length: Some(unit),
            suffix,
        }
    }

    /// The model's unit when this is a length, and `None` for any other number.
    #[must_use]
    pub fn length_unit(self) -> Option<Unit> {
        self.length
    }

    /// What is written after the number: the unit with a space before it, or nothing for a count.
    #[must_use]
    pub fn suffix(self) -> &'static str {
        self.suffix
    }

    /// How much the shown number is for each one OPO keeps.
    #[must_use]
    pub fn scale(self) -> f64 {
        self.length.map_or(1.0, |unit| 1000.0 / unit.millimetres())
    }

    /// The most decimals shown: a length to a hundredth of a millimetre or about that.
    #[must_use]
    pub fn decimals(self) -> usize {
        match self.length {
            Some(Unit::Metres) => 5,
            Some(Unit::Feet) => 4,
            Some(Unit::Inches) => 3,
            Some(Unit::Millimetres) => 2,
            None => 4,
        }
    }

    /// The number to show for what OPO keeps.
    #[must_use]
    pub fn shown(self, kept: f64) -> f64 {
        kept * self.scale()
    }

    /// What OPO keeps for a shown number. A length is kept to a millionth of a millimetre, so 900
    /// mm is 0.9 m and nothing beside it.
    #[must_use]
    pub fn kept(self, shown: f64) -> f64 {
        if self.length.is_none() {
            return shown;
        }
        const PER_METRE: f64 = 1e9;
        (shown / self.scale() * PER_METRE).round() / PER_METRE
    }

    /// Whether a number in the field is another than the one shown, and not only its rounding: a
    /// field left as it was must not change a length that has more decimals than it shows.
    #[must_use]
    pub fn differs(self, number: f64, shown: f64) -> bool {
        let last = 10f64.powi(-i32::try_from(self.decimals()).unwrap_or(0));
        (number - shown).abs() > last * 0.501
    }
}
