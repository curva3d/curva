//! The document's stairs as IFC (spec `docs/specs/stairs.md`): where each stands, its numbers of
//! risers and treads, and its flights and landings as parts of it (IfcStairFlight and IfcSlab).
//! Its railings are not written. A stair with no parts is written with a straight flight's side
//! profile, if it has one, and otherwise with its numbers and place only: the export says so.

use crate::convert::MM;
use crate::stairs::{self, L_SHAPED, PATH, STRAIGHT, WALKLINE};
use crate::walls::WallError;
use curva_document::opo::OpoObject;
use curva_ifc::{Stair, StairPart};
use curva_kernel::Point;
use serde_json::Value;

/// The stair `object` as IFC writes it, its bottom above the model's zero. `unit_mm` is the model's
/// unit and `number` counts the stairs from 1. The second value says whether its shape was left out.
pub(crate) fn stair(
    object: &OpoObject,
    unit_mm: f64,
    number: usize,
) -> Result<(Stair, bool), WallError> {
    let path = object
        .inputs
        .get(PATH)
        .filter(|path| path.len() >= 2)
        .ok_or_else(|| WallError("it has no path".into()))?;
    let kind = object.opo_type.as_str();
    let get = |name: &str| stairs::value(kind, path, &object.values, unit_mm, name).ok();
    let metres = |name: &str| get(name).and_then(|v| v.as_f64()).map(|m| m * MM);
    let count = |name: &str| {
        get(name)
            .and_then(|v| v.as_f64())
            .map_or(0, |n| n.round().max(0.0) as u32)
    };
    let (origin, angle) = stairs::frame_of(kind, path, &object.values, unit_mm)?;
    let flag = |name: &str, on: &str| {
        let own = object
            .values
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_owned);
        own.or_else(|| get(name).and_then(|v| v.as_str().map(str::to_owned)))
            .is_some_and(|v| v == on)
    };
    let width = match kind {
        WALKLINE => metres("left_width").unwrap_or(450.0) + metres("right_width").unwrap_or(450.0),
        _ => metres("width").unwrap_or(1000.0),
    };
    // Whether the stair has a landing part-way, or turns at one.
    let landing = object
        .values
        .get("landing")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let predefined = match kind {
        STRAIGHT if landing => "TWO_STRAIGHT_RUN_STAIR",
        STRAIGHT => "STRAIGHT_RUN_STAIR",
        L_SHAPED if flag("corner", "winders") => "QUARTER_WINDING_STAIR",
        L_SHAPED => "QUARTER_TURN_STAIR",
        _ => "CURVED_RUN_STAIR",
    };
    // Only a straight flight's side is one profile; the others have no shape written.
    let profile = (kind == STRAIGHT)
        .then(|| get("profile_points"))
        .flatten()
        .and_then(|points| {
            points
                .as_array()?
                .iter()
                .map(|p| {
                    let p = p.as_array()?;
                    Some([p.first()?.as_f64()? * MM, p.get(1)?.as_f64()? * MM])
                })
                .collect::<Option<Vec<[f64; 2]>>>()
        });
    let going = metres("tread_going")
        .or_else(|| metres("going"))
        .unwrap_or(0.0);
    let parts = parts_of(
        kind,
        path,
        &object.values,
        unit_mm,
        origin,
        angle,
        predefined,
    )
    .unwrap_or_default();
    // A stair written with its parts has no side profile of its own.
    let profile = if parts.is_empty() { profile } else { None };
    let left_out = profile.is_none() && parts.is_empty();
    Ok((
        Stair {
            name: format!("Stair {number}"),
            predefined: predefined.to_owned(),
            origin: origin.map(|c| c * unit_mm),
            angle,
            width,
            profile,
            risers: count("risers"),
            treads: count("treads"),
            riser_height: metres("riser").unwrap_or(0.0),
            tread_length: going,
            parts,
        },
        left_out,
    ))
}

/// The stair's solids as IFC parts, in its own frame in millimetres: its flights and its landings.
/// Its railings are not written. A part with no name is taken as a flight.
fn parts_of(
    kind: &str,
    path: &[Point],
    values: &stairs::Values,
    unit_mm: f64,
    origin: Point,
    angle: f64,
    predefined: &str,
) -> Result<Vec<StairPart>, WallError> {
    let form = if predefined == "CURVED_RUN_STAIR" {
        "CURVED"
    } else {
        "STRAIGHT"
    };
    let to_local = local_map(origin, angle, unit_mm);
    let mut parts = Vec::new();
    for (name, body) in stairs::parts(kind, path, values, unit_mm)? {
        let Ok(body) = body.transformed(to_local) else {
            continue;
        };
        match name.as_deref() {
            Some("Railing") => {}
            Some("Landing") => parts.push(StairPart::Landing(body)),
            Some("Corner steps") => parts.push(StairPart::Flight {
                form: "WINDER".to_owned(),
                body,
            }),
            _ => parts.push(StairPart::Flight {
                form: form.to_owned(),
                body,
            }),
        }
    }
    Ok(parts)
}

/// The map from the model's frame, in its unit, to the stair's own frame in millimetres: the
/// inverse of the map its parts are built with (see `stairs::parts`), turned back by its angle
/// and moved to its first riser. Rows are the images of x, y and z, then the move.
fn local_map(origin: Point, angle: f64, unit_mm: f64) -> [[f64; 4]; 4] {
    let (sin, cos) = angle.sin_cos();
    let k = unit_mm;
    let move_x = -(origin[0] * cos + origin[1] * sin) * k;
    let move_y = -(-origin[0] * sin + origin[1] * cos) * k;
    [
        [cos * k, -sin * k, 0.0, 0.0],
        [sin * k, cos * k, 0.0, 0.0],
        [0.0, 0.0, k, 0.0],
        [move_x, move_y, -origin[2] * k, 1.0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stairs::{Size, Style, values};

    fn straight() -> OpoObject {
        let mut stair =
            OpoObject::new(STRAIGHT).with_input(PATH, vec![[1000.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        stair.values = values(
            Size {
                rise: 3000.0,
                width: 1000.0,
                going: None,
            },
            Style::Default,
            None,
        );
        stair
    }

    #[test]
    fn a_straight_stair_has_its_numbers_and_side_profile() {
        let (stair, left_out) = stair(&straight(), 1.0, 1).expect("exports");
        assert!(!left_out);
        assert_eq!(stair.risers, 17);
        assert_eq!(stair.treads, 16);
        assert!((stair.riser_height - 3000.0 / 17.0).abs() < 1e-6);
        assert_eq!(stair.origin[0], 1000.0);
        assert_eq!(stair.predefined, "STRAIGHT_RUN_STAIR");
        let profile = stair.profile.expect("a profile");
        let top = profile.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((top - 3000.0).abs() < 1e-6, "{top}");
    }

    #[test]
    fn a_stair_that_turns_is_written_with_its_parts() {
        let mut turning = OpoObject::new(L_SHAPED).with_input(
            PATH,
            vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]],
        );
        turning.values = values(
            Size {
                rise: 3000.0,
                width: 1000.0,
                going: None,
            },
            Style::Balanced,
            Some(true),
        );
        let (stair, left_out) = stair(&turning, 1.0, 2).expect("exports");
        assert!(!left_out && stair.profile.is_none());
        assert!(!stair.parts.is_empty(), "its flights and landings");
        assert_eq!(stair.predefined, "QUARTER_WINDING_STAIR");
    }

    fn flights(stair: &Stair) -> usize {
        stair
            .parts
            .iter()
            .filter(|p| matches!(p, StairPart::Flight { .. }))
            .count()
    }

    #[test]
    fn a_straight_stair_is_written_with_its_flights() {
        let (stair, left_out) = stair(&straight(), 1.0, 1).expect("exports");
        assert!(!left_out);
        assert!(flights(&stair) >= 1, "{} parts", stair.parts.len());
    }

    #[test]
    fn an_l_shaped_stair_is_written_with_flights_in_its_form() {
        let mut turning = OpoObject::new(L_SHAPED).with_input(
            PATH,
            vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]],
        );
        turning.values = values(
            Size {
                rise: 3000.0,
                width: 1000.0,
                going: None,
            },
            Style::Default,
            Some(true),
        );
        let (stair, _) = stair(&turning, 1.0, 2).expect("exports");
        assert!(flights(&stair) >= 1, "{} parts", stair.parts.len());
        assert!(stair.parts.iter().all(|p| match p {
            StairPart::Flight { form, .. } => form == "STRAIGHT" || form == "WINDER",
            StairPart::Landing(_) => true,
        }));
    }

    #[test]
    fn a_walkline_stair_is_written_with_its_flights() {
        let path = vec![
            [0.0, 0.0, 0.0],
            [2400.0, 0.0, 0.0],
            [2400.0, 1800.0, 0.0],
            [1200.0, 1800.0, 0.0],
        ];
        let mut walk = OpoObject::new(WALKLINE).with_input(PATH, path);
        walk.values = values(
            Size {
                rise: 3000.0,
                width: 1000.0,
                going: None,
            },
            Style::Default,
            None,
        );
        let (stair, _) = stair(&walk, 1.0, 3).expect("exports");
        assert!(flights(&stair) >= 1, "{} parts", stair.parts.len());
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use crate::ifc::export;
    use crate::stairs::{Size, Style, values};
    use curva_document::Document;

    #[test]
    fn a_stair_in_the_document_is_in_the_file_on_its_level() {
        let mut doc = Document::default();
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        let mut stair = OpoObject::new(STRAIGHT)
            .with_input(PATH, vec![[0.0, 0.0, 3000.0], [4500.0, 0.0, 3000.0]]);
        stair.values = values(
            Size {
                rise: 3000.0,
                width: 1000.0,
                going: None,
            },
            Style::Default,
            None,
        );
        stair.level = Some(curva_document::levels::OnLevel {
            id: first,
            reaches_above: false,
        });
        doc.add_opo(stair);
        let export = export(&doc, "2026-12-20T00:00:00").expect("exports");
        let text = String::from_utf8(export.bytes).expect("text");
        assert!(text.contains("=IFCSTAIR("), "{text}");
        assert!(text.contains("'Pset_StairCommon'"));
        assert!(export.left_out.is_empty(), "{:?}", export.left_out);
    }
}
