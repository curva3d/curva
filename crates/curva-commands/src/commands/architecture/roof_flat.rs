//! The flat roof of `Roof`: `Type` Flat makes a roof from curves with one plane of fall to a low
//! edge, an optional parapet, and its holes. The fall runs towards the low edge, which is the
//! longest edge of the outline unless `Low edge` picks another (not yet offered).

use crate::recipe::Context;
use curva_architecture::convert::MM;
use curva_architecture::flat_roofs;
use curva_architecture::roofs::Values;
use curva_kernel::Point;

/// The name of the flat roof's `Type` choice.
pub(super) const FLAT: &str = "Flat";
/// The fall, in metres of rise per metre of run (0.02 is 2 %).
pub(super) const FALL: &str = "Fall";
/// Whether the flat roof has a parapet round its boundary.
pub(super) const PARAPET: &str = "Parapet";
pub(super) const PARAPET_HEIGHT: &str = "Parapet height";
pub(super) const PARAPET_THICKNESS: &str = "Parapet thickness";

/// Whether a `Type` name is the flat roof.
pub(super) fn is_flat(name: &str) -> bool {
    name.eq_ignore_ascii_case(FLAT)
}

/// The values a flat roof is stored with, from its options. The lengths are converted to metres,
/// as the roof's inputs are.
pub(super) fn settings(cx: &Context<'_>, outline: &[Point]) -> Values {
    let metres = cx.doc.state().unit.millimetres() / MM;
    flat_roofs::new_values(
        cx.number(FALL),
        low_edge_direction(outline),
        cx.toggle(PARAPET),
        cx.number(PARAPET_HEIGHT) * metres,
        cx.number(PARAPET_THICKNESS) * metres,
    )
}

/// The direction, in degrees counter-clockwise from +x, in which the water runs to the low edge:
/// the outward normal of the longest edge. Water runs off an edge when the fall is towards it.
pub(super) fn low_edge_direction(outline: &[Point]) -> f64 {
    let count = outline.len();
    if count < 2 {
        return 270.0;
    }
    let twice_area: f64 = (0..count)
        .map(|at| {
            let (a, b) = (outline[at], outline[(at + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let mut longest = (0.0_f64, 0.0_f64, 0.0_f64);
    for at in 0..count {
        let (a, b) = (outline[at], outline[(at + 1) % count]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length > longest.0 {
            longest = (length, dx, dy);
        }
    }
    let (length, dx, dy) = longest;
    if length == 0.0 {
        return 270.0;
    }
    // The outward normal is to the right of the edge for a counter-clockwise outline, else left.
    let (nx, ny) = if twice_area >= 0.0 {
        (dy, -dx)
    } else {
        (-dy, dx)
    };
    ny.atan2(nx).to_degrees().rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::run;
    use curva_architecture::flat_roofs;
    use curva_document::{Document, Shape};

    #[test]
    fn the_low_edge_of_a_counter_clockwise_rectangle_is_its_longest_edge_at_the_front() {
        // The bottom edge (y = 0) is the 6 m one; the water runs towards -y, which is 270 degrees.
        let outline = [
            [0.0, 0.0, 0.0],
            [6.0, 0.0, 0.0],
            [6.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ];
        assert!((low_edge_direction(&outline) - 270.0).abs() < 1e-9);
    }

    #[test]
    fn the_low_edge_of_a_clockwise_rectangle_is_the_same_edge_seen_from_its_other_side() {
        // Clockwise: the top edge (y = 4) is the 6 m one; the water runs towards +y, 90 degrees.
        let outline = [
            [0.0, 0.0, 0.0],
            [0.0, 4.0, 0.0],
            [6.0, 4.0, 0.0],
            [6.0, 0.0, 0.0],
        ];
        assert!((low_edge_direction(&outline) - 90.0).abs() < 1e-9);
    }

    #[test]
    fn a_flat_roof_from_the_command_keeps_its_fall_and_the_low_edge_direction() {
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
            ],
        );
        let roof = doc
            .state()
            .objects
            .iter()
            .find_map(|object| match &object.shape {
                Shape::Opo(opo) if opo.opo_type == flat_roofs::ROOF_TYPE => Some(opo),
                _ => None,
            })
            .expect("a flat roof");
        assert_eq!(roof.values["fall"].as_f64(), Some(0.02));
        assert!((roof.values["fall_direction"].as_f64().unwrap() - 270.0).abs() < 1e-9);
    }
}
