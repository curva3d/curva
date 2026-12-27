//! What the numbers of a wall's, door's or other OPO object's settings are measured in.
//!
//! OPO keeps every length in metres. A person sees and types it in the model's own unit, with the
//! unit beside it. What is a length is said by the object's definition (the setting's kind), so
//! every row that shows one goes through [`Measure::of`] and none decides for itself.

use crate::panels::opo_properties::committed_drag;
use crate::ui_kit;
use curva_document::{Unit, units::parse_length};
use eframe::egui;
use std::ops::RangeInclusive;

/// How a setting's number is shown, and how what is typed goes back to what OPO keeps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Measure {
    /// The model's unit, for a length.
    length: Option<Unit>,
    /// What stands after the number.
    suffix: &'static str,
}

impl Measure {
    /// The measure of a setting of the kind its object's definition gives it, in a model in `unit`.
    pub(crate) fn of(kind: &str, unit: Unit) -> Self {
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
    pub(crate) fn length(unit: Unit) -> Self {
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

    /// How much the shown number is for each one OPO keeps.
    fn scale(self) -> f64 {
        self.length.map_or(1.0, |unit| 1000.0 / unit.millimetres())
    }

    /// The most decimals shown: a length to a hundredth of a millimetre or about that.
    fn decimals(self) -> usize {
        match self.length {
            Some(Unit::Metres) => 5,
            Some(Unit::Feet) => 4,
            Some(Unit::Inches) => 3,
            Some(Unit::Millimetres) => 2,
            None => 4,
        }
    }

    /// The number to show for what OPO keeps.
    pub(crate) fn shown(self, kept: f64) -> f64 {
        kept * self.scale()
    }

    /// What OPO keeps for a shown number. A length is kept to a millionth of a millimetre, so 900
    /// mm is 0.9 m and nothing beside it.
    pub(crate) fn kept(self, shown: f64) -> f64 {
        if self.length.is_none() {
            return shown;
        }
        const PER_METRE: f64 = 1e9;
        (shown / self.scale() * PER_METRE).round() / PER_METRE
    }

    /// `field` with the unit beside the number.
    /// `speed` is what a drag of one point adds, as OPO keeps it.
    fn field<'a>(self, field: egui::DragValue<'a>, speed: f64) -> egui::DragValue<'a> {
        field
            .speed(speed * self.scale())
            .max_decimals(self.decimals())
            .suffix(self.suffix)
    }

    /// Whether a number in the field is another than the one shown, and not only its rounding: a
    /// field left as it was must not change a length that has more decimals than it shows.
    fn differs(self, number: f64, shown: f64) -> bool {
        let last = 10f64.powi(-i32::try_from(self.decimals()).unwrap_or(0));
        (number - shown).abs() > last * 0.501
    }

    /// A setting's number, edited in place: what OPO is to keep, once, when it was changed.
    /// Objects with different numbers (`kept` is `None`) show `varies` until one is typed.
    /// `range` and `speed` are as OPO keeps them.
    pub(crate) fn edit(
        self,
        ui: &mut egui::Ui,
        key: egui::Id,
        kept: Option<f64>,
        varies: String,
        range: &RangeInclusive<f64>,
        speed: f64,
    ) -> Option<f64> {
        let shown = kept.map_or(f64::INFINITY, |kept| self.shown(kept));
        let range = self.shown(*range.start())..=self.shown(*range.end());
        committed_drag(ui, key, shown, |number| {
            let mut field = ui_kit::number_or(number, kept.is_some(), varies).range(range);
            if kept.is_some() {
                field = self.field(field, speed);
            }
            match self.length {
                Some(unit) => field.custom_parser(move |typed| parse_length(typed, unit)),
                None => field,
            }
        })
        .filter(|number| self.differs(*number, shown))
        .map(|number| self.kept(number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows one setting in a window of its own, with what is typed in it, and gives back what OPO
    /// is to keep and the words on screen.
    fn row(
        kind: &str,
        unit: Unit,
        kept: impl Into<Option<f64>>,
        typed: Option<&str>,
    ) -> (Option<f64>, String) {
        let kept = kept.into();
        let ctx = egui::Context::default();
        let mut result = None;
        let mut seen = String::new();
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 200.0),
                )),
                events,
                ..Default::default()
            };
            let mut at = egui::Rect::NOTHING;
            let mut output = ctx.run_ui(input, |ui| {
                let key = ui.scope_id().with("setting");
                let out = ui.horizontal(|ui| {
                    Measure::of(kind, unit).edit(
                        ui,
                        key,
                        kept,
                        String::from("Varies"),
                        &(-1e9..=1e9),
                        0.01,
                    )
                });
                at = out.response.rect;
                result = result.or(out.inner);
            });
            output.textures_delta.clear();
            seen.clear();
            for shape in &output.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    seen.push_str(text.galley.text());
                }
            }
            at
        };
        let at = frame(Vec::new());
        if let Some(typed) = typed {
            let pos = at.left_center() + egui::vec2(12.0, 0.0);
            let press = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(pos)]);
            frame(vec![press(true)]);
            frame(vec![press(false)]);
            frame(Vec::new());
            if !typed.is_empty() {
                frame(vec![egui::Event::Text(typed.to_owned())]);
            }
            frame(vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            frame(Vec::new());
        }
        (result, seen)
    }

    #[test]
    fn a_length_shows_in_the_models_unit_with_the_unit_beside_it() {
        for (unit, words) in [
            (Unit::Millimetres, "900 mm"),
            (Unit::Metres, "0.90 m"),
            (Unit::Feet, "2.9528 ft"),
            (Unit::Inches, "35.433 in"),
        ] {
            assert_eq!(row("length", unit, 0.9, None).1, words);
        }
    }

    #[test]
    fn a_length_is_typed_in_the_models_unit_and_kept_in_metres() {
        let typed = |unit, typed| row("length", unit, 0.9, Some(typed)).0;
        assert_eq!(typed(Unit::Millimetres, "1000"), Some(1.0));
        assert_eq!(typed(Unit::Metres, "1"), Some(1.0));
        assert_eq!(typed(Unit::Feet, "3"), Some(0.9144));
        assert_eq!(typed(Unit::Inches, "36"), Some(0.9144));
        // A length with a unit of its own is that length.
        assert_eq!(typed(Unit::Millimetres, "95cm"), Some(0.95));
    }

    #[test]
    fn a_length_left_as_it_was_does_not_change() {
        for unit in [Unit::Millimetres, Unit::Metres, Unit::Feet, Unit::Inches] {
            assert_eq!(row("length", unit, 0.900_001_3, Some("")).0, None);
        }
    }

    #[test]
    fn every_layer_thickness_survives_the_way_there_and_back() {
        for unit in [Unit::Millimetres, Unit::Metres, Unit::Feet, Unit::Inches] {
            let measure = Measure::length(unit);
            for tenths in 1..20_000_i32 {
                let kept = f64::from(tenths) / 10_000.0;
                assert_eq!(measure.kept(measure.shown(kept)), kept, "{unit:?}");
            }
        }
    }

    #[test]
    fn angles_and_counts_are_the_same_in_every_unit() {
        for unit in [Unit::Millimetres, Unit::Metres, Unit::Feet] {
            assert_eq!(row("angle", unit, 90.0, None).1, "90.00°");
            assert_eq!(row("angle", unit, 90.0, Some("45")).0, Some(45.0));
            assert_eq!(row("number", unit, 0.5, None).1, "0.50");
            assert_eq!(row("number", unit, 0.5, Some("0.25")).0, Some(0.25));
        }
    }

    #[test]
    fn objects_of_different_lengths_take_the_one_typed() {
        let several = |typed| row("length", Unit::Millimetres, None, typed);
        assert_eq!(several(None).1, "Varies");
        assert_eq!(several(Some("")).0, None);
        assert_eq!(several(Some("900")).0, Some(0.9));
    }
}
