//! The flat roof of `Roof`: `Type` Flat makes a roof from its outline and holes with one plane of
//! fall to a low edge, an optional parapet, and its holes cut straight down through the deck. The
//! low edge is the edge nearest a `Low edge` pick, or the longest edge when Enter keeps the default.

use super::roof::{CURVES, THREE_POINT, TWO_CORNERS, TYPE};
use crate::Message;
use crate::recipe::{Context, StepDef, Value};
use curva_architecture::convert::MM;
use curva_architecture::flat_roofs;
use curva_architecture::roof_overhang;
use curva_architecture::roofs::{self, Values};
use curva_document::Document;
use curva_kernel::{Body, Point};
use serde_json::json;

/// The name of the flat roof's `Type` choice.
pub(super) const FLAT: &str = "Flat";
/// The fall, in metres of rise per metre of run (0.02 is 2 %).
pub(super) const FALL: &str = "Fall";
/// Whether the flat roof has a parapet round its boundary.
pub(super) const PARAPET: &str = "Parapet";
pub(super) const PARAPET_HEIGHT: &str = "Parapet height";
pub(super) const PARAPET_THICKNESS: &str = "Parapet thickness";
/// The parapet's starting height and thickness, in millimetres: 0.3 m and 0.2 m.
pub(super) const PARAPET_HEIGHT_MM: f64 = 300.0;
pub(super) const PARAPET_THICKNESS_MM: f64 = 200.0;

/// The options that only a flat roof takes, offered with its `Type`.
pub(super) const OPTIONS: [&str; 4] = [FALL, PARAPET, PARAPET_HEIGHT, PARAPET_THICKNESS];

/// The fall as it is typed, in per cent: 0 to 20, which is rise per metre of run from 0 to 0.2, the
/// declared limits of `fall` in the flat roof's object.
const FALL_PERCENT: (f64, f64) = (0.0, 20.0);
/// The parapet height and thickness in metres: the declared limits of `parapet_height` and
/// `parapet_thickness` in the flat roof's object.
const PARAPET_HEIGHT_M: (f64, f64) = (0.05, 3.0);
const PARAPET_THICKNESS_M: (f64, f64) = (0.05, 1.0);

/// Refuses a flat roof whose fall is outside its range, or whose parapet height or thickness is,
/// when it has a parapet (the object shows them only then). The refusal names the allowed values.
pub(super) fn check_ranges(cx: &Context<'_>) -> Result<(), Message> {
    let (low, high) = FALL_PERCENT;
    if !(low..=high).contains(&cx.number(FALL)) {
        let args = vec![
            FALL.to_owned(),
            format!("{low:?}"),
            format!("{high:?}"),
            format!("{:?}", low / 100.0),
            format!("{:?}", high / 100.0),
        ];
        return Err(Message::with("error.roof.fall_range", args));
    }
    if !cx.toggle(PARAPET) {
        return Ok(());
    }
    // The typed lengths in millimetres, the unit the ranges are compared in, so 50 mm and 0.05 m
    // are the same exact boundary.
    let unit = cx.doc.state().unit.millimetres();
    check_length(
        cx.number(PARAPET_HEIGHT) * unit,
        PARAPET_HEIGHT,
        PARAPET_HEIGHT_M,
    )?;
    check_length(
        cx.number(PARAPET_THICKNESS) * unit,
        PARAPET_THICKNESS,
        PARAPET_THICKNESS_M,
    )
}

/// Refuses a length, in millimetres, outside `range` in metres, naming the option and the range.
fn check_length(mm: f64, option: &str, (low, high): (f64, f64)) -> Result<(), Message> {
    if (low * MM..=high * MM).contains(&mm) {
        return Ok(());
    }
    let args = vec![option.to_owned(), format!("{low:?}"), format!("{high:?}")];
    Err(Message::with("error.roof.length_range", args))
}

/// The starting value of the parapet's height and thickness, in the document's unit. The values are
/// millimetres, so a metre model starts at 0.3 and 0.2 m, and a millimetre model at 300 and 200.
pub(super) fn default_number(doc: &Document, option: &str) -> Option<f64> {
    let mm = match option {
        PARAPET_HEIGHT => PARAPET_HEIGHT_MM,
        PARAPET_THICKNESS => PARAPET_THICKNESS_MM,
        _ => return None,
    };
    Some(mm / doc.state().unit.millimetres())
}

/// The `Low edge` step a flat roof asks after its outline: optional, so Enter keeps the longest edge.
pub(super) fn low_edge(cx: &Context<'_>) -> Option<StepDef> {
    is_flat(&cx.name(TYPE)).then(|| StepDef::point("prompt.roof.low_edge").optional())
}

/// Whether a `Type` name is the flat roof.
pub(super) fn is_flat(name: &str) -> bool {
    name.eq_ignore_ascii_case(FLAT)
}

/// The outline's points, and the `Low edge` pick after them, from the answers of the steps. A
/// point run ends at Enter, after which the pick is asked; two corners and three points are
/// asked at a fixed count.
pub(super) fn split(cx: &Context<'_>) -> (Vec<Point>, Option<Point>) {
    let values = cx.values;
    if cx.mode == Some(CURVES) {
        // Curves picks are objects; the low edge is the last point, after them.
        return (Vec::new(), values.iter().rev().find_map(Value::point));
    }
    let (count, low) = match cx.mode {
        Some(TWO_CORNERS) => (2, 2),
        Some(THREE_POINT) => (3, 3),
        _ => match values.iter().position(|v| *v == Value::Empty) {
            Some(end) => (end, end + 1),
            None => (values.len(), values.len()),
        },
    };
    let points = values.iter().take(count).filter_map(Value::point).collect();
    (points, values.get(low).and_then(Value::point))
}

/// The values a flat roof is stored with, from its options and its outline. The lengths are
/// converted to metres, as the roof's inputs are.
pub(super) fn settings(cx: &Context<'_>, outline: &[Point]) -> Values {
    let metres = cx.doc.state().unit.millimetres() / MM;
    let mut values = flat_roofs::new_values(
        cx.number(FALL) / 100.0,
        low_edge_direction(outline, split(cx).1),
        cx.toggle(PARAPET),
        cx.number(PARAPET_HEIGHT) * metres,
        cx.number(PARAPET_THICKNESS) * metres,
    );
    values.insert("form".to_owned(), json!("flat"));
    values
}

/// The solids of one floor, and the values they are stored with. A flat roof has its own object
/// and settings; the pitched forms keep theirs.
pub(super) fn floor_solids(
    cx: &Context<'_>,
    outline: &[Point],
    holes: &[Vec<Point>],
    built: &Values,
    unit: f64,
) -> Result<(Vec<Body>, Values), Message> {
    if is_flat(&cx.name(TYPE)) {
        check_ranges(cx)?;
        let stored = settings(cx, outline);
        let solids = flat_roofs::solids(outline, holes, &stored, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        return Ok((solids, stored));
    }
    // A refusal is said in a sentence, the same one the Properties panel shows.
    if let Err(refusal) = roof_overhang::check(built, outline) {
        return Err(Message::new(refusal.key()));
    }
    let solids = roofs::solids(outline, holes, built, unit)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    Ok((solids, built.clone()))
}

/// The direction, in degrees counter-clockwise from +x, in which the water runs to the low edge:
/// the outward normal of the edge nearest `pick`, or of the longest edge without one.
pub(super) fn low_edge_direction(outline: &[Point], pick: Option<Point>) -> f64 {
    let count = outline.len();
    if count < 2 {
        return 270.0;
    }
    let edge = |at: usize| (outline[at], outline[(at + 1) % count]);
    let chosen = match pick {
        Some(p) => (0..count).min_by(|&a, &b| {
            let (ea, eb) = (edge(a), edge(b));
            segment_distance(ea, p).total_cmp(&segment_distance(eb, p))
        }),
        // Negated, so the first of equally long edges is taken.
        None => (0..count).min_by(|&a, &b| {
            let (ea, eb) = (edge(a), edge(b));
            length(ea).total_cmp(&length(eb)).reverse()
        }),
    };
    let Some(at) = chosen else {
        return 270.0;
    };
    let (a, b) = edge(at);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    // The outward normal is to the right of the edge for a counter-clockwise outline, else left.
    let (nx, ny) = if signed_area(outline) >= 0.0 {
        (dy, -dx)
    } else {
        (-dy, dx)
    };
    ny.atan2(nx).to_degrees().rem_euclid(360.0)
}

/// Twice the signed area of the outline in plan: positive when counter-clockwise.
fn signed_area(outline: &[Point]) -> f64 {
    let count = outline.len();
    (0..count)
        .map(|at| {
            let (a, b) = (outline[at], outline[(at + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

fn length(edge: (Point, Point)) -> f64 {
    let (a, b) = edge;
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The plan distance from `p` to the edge.
fn segment_distance(edge: (Point, Point), p: Point) -> f64 {
    let (a, b) = edge;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let squared = dx * dx + dy * dy;
    let t = if squared == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / squared).clamp(0.0, 1.0)
    };
    (a[0] + t * dx - p[0]).hypot(a[1] + t * dy - p[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    const CCW: [Point; 4] = [
        [0.0, 0.0, 0.0],
        [6.0, 0.0, 0.0],
        [6.0, 4.0, 0.0],
        [0.0, 4.0, 0.0],
    ];
    const CW: [Point; 4] = [
        [0.0, 0.0, 0.0],
        [0.0, 4.0, 0.0],
        [6.0, 4.0, 0.0],
        [6.0, 0.0, 0.0],
    ];

    #[test]
    fn with_no_pick_the_water_runs_off_the_longest_edge_of_a_counter_clockwise_rectangle() {
        // The bottom edge (y = 0) is the 6 m one, so the water runs towards -y: 270 degrees.
        assert!((low_edge_direction(&CCW, None) - 270.0).abs() < 1e-9);
    }

    #[test]
    fn with_no_pick_the_water_runs_off_the_longest_edge_of_a_clockwise_rectangle() {
        // The top edge (y = 4) is the 6 m one, so the water runs towards +y: 90 degrees.
        assert!((low_edge_direction(&CW, None) - 90.0).abs() < 1e-9);
    }

    #[test]
    fn a_pick_near_an_edge_takes_that_edge_for_the_low_edge() {
        // Near the top (y = 4) of the counter-clockwise rectangle, the 4 m right edge is not the
        // one; the top is, so the water runs towards +y.
        let near_top = Some([1.0, 3.9, 0.0]);
        assert!((low_edge_direction(&CCW, near_top) - 90.0).abs() < 1e-9);
        // Near the right end (x = 6), the water runs towards +x: 0 degrees.
        let near_right = Some([5.9, 2.0, 0.0]);
        assert!(low_edge_direction(&CCW, near_right).abs() < 1e-9);
    }
}

#[cfg(test)]
mod command_tests {
    use crate::commands::run;
    use curva_architecture::roofs::ROOF_TYPE;
    use curva_document::{Document, Shape, Unit};

    /// The one flat roof in the model.
    fn the_flat_roof(doc: &Document) -> &curva_document::opo::OpoObject {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Opo(opo) if opo.opo_type == ROOF_TYPE => Some(opo),
                _ => None,
            })
            .expect("a flat roof")
    }

    #[test]
    fn the_parapet_starts_at_0_3_and_0_2_m_in_a_metre_model() {
        // 300 mm and 200 mm, which are 0.3 m and 0.2 m in a metre model; the roof stores metres.
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        flat_roof(&mut doc, &[], ["0,0", "6,0", "6,4", "0,4"]);
        let roof = the_flat_roof(&doc);
        assert!((roof.values["parapet_height"].as_f64().unwrap() - 0.3).abs() < 1e-9);
        assert!((roof.values["parapet_thickness"].as_f64().unwrap() - 0.2).abs() < 1e-9);
    }

    /// The flat roofs in the model.
    fn flat_roofs(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| match &o.shape {
                Shape::Opo(opo) => {
                    opo.opo_type == ROOF_TYPE
                        && opo.values.get("form").and_then(|v| v.as_str()) == Some("flat")
                }
                _ => false,
            })
            .count()
    }

    /// Types a flat roof of a 6 by 4 outline, in the model's own unit, with the options given.
    fn flat_roof(doc: &mut Document, options: &[&str], corners: [&str; 4]) {
        let mut lines = vec!["roof", "type", "Flat"];
        lines.extend_from_slice(options);
        lines.extend_from_slice(&corners);
        lines.extend(["", ""]);
        run(doc, &lines);
    }

    #[test]
    fn a_fall_over_20_per_cent_is_refused_and_no_flat_roof_is_made() {
        let mut doc = Document::default();
        flat_roof(
            &mut doc,
            &["Fall", "25"],
            ["0,0", "6000,0", "6000,4000", "0,4000"],
        );
        assert_eq!(flat_roofs(&doc), 0);
    }

    #[test]
    fn a_parapet_under_50_mm_high_is_refused_in_a_millimetre_model() {
        let mut doc = Document::default();
        flat_roof(
            &mut doc,
            &["Parapet height", "40"],
            ["0,0", "6000,0", "6000,4000", "0,4000"],
        );
        assert_eq!(flat_roofs(&doc), 0);
    }

    #[test]
    fn the_parapet_limits_are_inclusive_in_a_metre_model() {
        // The declared limits: height 0.05 to 3.0 m, thickness 0.05 to 1.0 m. 0.05 m and 3.0 m are
        // allowed, 0.04 m and 3.01 m are refused, all in a 6 by 4 m outline.
        let corners = ["0,0", "6,0", "6,4", "0,4"];
        for (height, made) in [("0.05", 1), ("0.04", 0), ("3.0", 1), ("3.01", 0)] {
            let mut doc = Document::default();
            doc.set_unit(Unit::Metres, false);
            flat_roof(&mut doc, &["Parapet height", height], corners);
            assert_eq!(flat_roofs(&doc), made, "parapet height {height} m");
        }
        for (thickness, made) in [("0.05", 1), ("0.04", 0), ("1.01", 0)] {
            let mut doc = Document::default();
            doc.set_unit(Unit::Metres, false);
            flat_roof(&mut doc, &["Parapet thickness", thickness], corners);
            assert_eq!(flat_roofs(&doc), made, "parapet thickness {thickness} m");
        }
    }

    #[test]
    fn a_flat_roof_from_the_command_keeps_its_fall_its_parapet_and_its_form() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "type",
                "Flat",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
                "",
            ],
        );
        let roofs: Vec<&curva_document::opo::OpoObject> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Opo(opo) if opo.opo_type == ROOF_TYPE => Some(opo),
                _ => None,
            })
            .filter(|opo| opo.values.get("form").and_then(|v| v.as_str()) == Some("flat"))
            .collect();
        assert_eq!(roofs.len(), 1);
        let roof = roofs[0];
        assert_eq!(roof.values["fall"].as_f64(), Some(0.02));
        assert_eq!(roof.values["parapet"].as_bool(), Some(true));
        assert!((roof.values["parapet_height"].as_f64().unwrap() - 0.3).abs() < 1e-9);
        assert!((roof.values["fall_direction"].as_f64().unwrap() - 270.0).abs() < 1e-9);
    }
}
