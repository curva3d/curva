//! `Opening` (VisualARQ's opening, in its plainest form): a rectangular hole in a wall, with no door
//! or window in it, placed as `Window` places one: `Width`, `Height` and `Sill`, and `Horizontal`
//! for where the point sits across it.

use super::window::host;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::doors::DoorSize;
use curva_architecture::kinds::{self, OPENING_NICHE};
use curva_document::Shape;
use curva_document::opo::{Host, OpoObject};

const WIDTH: &str = "Width";
const HEIGHT: &str = "Height";
const SILL: &str = "Sill";
/// Where the point it is placed at lies across the opening: its left edge, its centre or its right edge.
const HORIZONTAL: &str = "Horizontal";

/// The size an opening starts with, in millimetres (width, height, sill).
const TYPE_SIZE: [f64; 3] = [900.0, 2100.0, 0.0];

/// The recipe.
#[derive(Default)]
pub struct Opening;

impl Recipe for Opening {
    const NAME: &'static str = "opening";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(WIDTH, TYPE_SIZE[0], false),
        OptionDef::distance(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::distance(SILL, TYPE_SIZE[2], true),
        OptionDef::name(HORIZONTAL, "Centre"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            HORIZONTAL => &["Left", "Centre", "Right"],
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::point_or_number("prompt.opening.place")
                .offering(&[WIDTH, HEIGHT, SILL, HORIZONTAL]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let unit = cx.doc.state().unit.millimetres();
        let size = DoorSize {
            width: Some(cx.number(WIDTH) * unit),
            height: Some(cx.number(HEIGHT) * unit),
            ..DoorSize::default()
        };
        let Some(host) = host(cx, &size) else {
            return if cx.previewing || cx.values.is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.door.no_wall"))
            };
        };
        // A niche is a hole, drawn once it is placed: no preview.
        if cx.previewing {
            return Ok(Made::default());
        }
        let host = aligned(host, &cx.name(HORIZONTAL), cx.number(WIDTH));
        let base = cx
            .doc
            .opo_object(host.wall)
            .and_then(|wall| wall.values.get("base_offset"))
            .and_then(|value| value.as_f64())
            .map_or(0.0, |metres| metres * 1000.0);
        let stored = kinds::stored_sill(cx.number(SILL) * unit, base)
            .map_err(|_| Message::new("error.opening.sill_below_base"))?;
        let mut opening = OpoObject::new(OPENING_NICHE).hosted(host);
        opening.values =
            kinds::niche_values(cx.number(WIDTH) * unit, cx.number(HEIGHT) * unit, stored);
        Ok(Made {
            add: vec![Shape::Opo(opening)],
            message: Some(Message::new("done.opening")),
            ..Made::default()
        })
    }
}

/// The distance along the wall that the point at `distance` moves to for an `alignment` of its
/// opening: its left edge, centre or right edge. `width` is the opening's width in the model's unit.
pub(crate) fn aligned_distance(distance: f64, alignment: &str, width: f64) -> f64 {
    let half = width / 2.0;
    distance
        + match alignment {
            "Left" => half,
            "Right" => -half,
            _ => 0.0,
        }
}

fn aligned(host: Host, alignment: &str, width: f64) -> Host {
    Host {
        distance: aligned_distance(host.distance, alignment, width),
        ..host
    }
}

#[cfg(test)]
mod tests {
    use super::{OPENING_NICHE, aligned_distance};
    use crate::commands::run;
    use curva_document::Document;

    fn wall() -> Document {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        doc
    }

    #[test]
    fn a_plain_opening_is_a_niche_in_the_wall() {
        let mut doc = wall();
        run(&mut doc, &["opening", "2000,300"]);
        let niches = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == OPENING_NICHE)
            .count();
        assert_eq!(niches, 1, "one niche for one click");
    }

    #[test]
    fn left_centre_and_right_move_the_point_to_the_opening_centre() {
        assert_eq!(aligned_distance(1000.0, "Left", 900.0), 1450.0);
        assert_eq!(aligned_distance(1000.0, "Centre", 900.0), 1000.0);
        assert_eq!(aligned_distance(1000.0, "Right", 900.0), 550.0);
    }
}
