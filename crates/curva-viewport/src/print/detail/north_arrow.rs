//! A north arrow on a plan: a 10 mm arrow on the page, to the right of the plan's lines, with an N above its tip.
//! Its angle is the project's north setting, which the document does not hold yet, so it points up the page. The
//! arrow is drawn only where the view's drawings ask for it, which the built-in styles do not.

use curva_document::annotation::{Text, TextAlign};
use curva_document::drawing::{Colour, Mark};
use curva_document::shape::text_glyphs;

use crate::print::paper_weights::LAYER_MM;

/// The arrow's length on the page, in millimetres.
const LENGTH_MM: f64 = 10.0;

/// The letter's height on the page, in millimetres.
const LETTER_MM: f64 = 2.5;

/// The project's north angle in radians, counter-clockwise from up the page. The setting is not in the document
/// yet, so this is 0 until it is.
pub(super) fn north_turn() -> f64 {
    0.0
}

/// The page's unit vector for north at `turn`: straight up at 0, and turned counter-clockwise by a positive turn.
pub(super) fn north_direction(turn: f64) -> [f64; 2] {
    [-turn.sin(), turn.cos()]
}

/// The arrow's lines on the page, in millimetres: the shaft from `base` to its tip, and the two barbs that make
/// the head.
pub(super) fn arrow_lines(base: [f64; 2], turn: f64, length: f64) -> Vec<Vec<[f64; 2]>> {
    let d = north_direction(turn);
    let side = [-d[1], d[0]];
    let tip = [base[0] + d[0] * length, base[1] + d[1] * length];
    let head = length / 3.0;
    let back = [tip[0] - d[0] * head, tip[1] - d[1] * head];
    let half = head * 0.5;
    let left = [back[0] + side[0] * half, back[1] + side[1] * half];
    let right = [back[0] - side[0] * half, back[1] - side[1] * half];
    vec![vec![base, tip], vec![left, tip, right]]
}

/// The north arrow's marks for a plan: placed to the right of the plan's lines, its base a fixed distance below
/// their top, with an N above its tip. Empty when the plan has no lines. `colour` is the ink.
pub(super) fn marks(plan: &[Mark], colour: Colour) -> Vec<Mark> {
    let mut far: Option<[f64; 2]> = None;
    for mark in plan {
        if let Mark::Line { points, .. } = mark {
            for p in points {
                far = Some(match far {
                    None => *p,
                    Some(f) => [f[0].max(p[0]), f[1].max(p[1])],
                });
            }
        }
    }
    let Some(far) = far else {
        return Vec::new();
    };
    let turn = north_turn();
    let d = north_direction(turn);
    let base = [far[0] + 15.0, far[1] - 25.0];
    let tip = [base[0] + d[0] * LENGTH_MM, base[1] + d[1] * LENGTH_MM];
    let line = |points: Vec<[f64; 2]>| Mark::Line {
        points,
        closed: false,
        colour,
        width: LAYER_MM,
        dashes: Vec::new(),
        source: None,
        arc: None,
    };
    let mut out: Vec<Mark> = arrow_lines(base, turn, LENGTH_MM)
        .into_iter()
        .map(line)
        .collect();
    let letter = Text {
        content: "N".to_owned(),
        origin: [tip[0], tip[1] + 1.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: LETTER_MM,
        font: None,
        align: TextAlign::Centre,
        style: 0,
    };
    for glyph in text_glyphs(&letter).iter().flatten() {
        if let Ok(points) = glyph.sample() {
            out.push(line(points.iter().map(|p| [p[0], p[1]]).collect()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    /// At no turn north is up the page; turned a quarter counter-clockwise it points left.
    #[test]
    fn north_points_up_then_turns_counter_clockwise() {
        let up = north_direction(0.0);
        assert!(up[0].abs() < 1e-12 && (up[1] - 1.0).abs() < 1e-12);
        let left = north_direction(FRAC_PI_2);
        assert!((left[0] + 1.0).abs() < 1e-12 && left[1].abs() < 1e-12);
    }

    /// The shaft runs 9 mm up from its base; the barbs meet its tip and sit a third of the way back, half a third
    /// to each side.
    #[test]
    fn the_arrow_has_a_shaft_and_a_head_at_its_tip() {
        let lines = arrow_lines([0.0, 0.0], 0.0, 9.0);
        assert_eq!(lines[0], vec![[0.0, 0.0], [0.0, 9.0]]);
        assert_eq!(lines[1][1], [0.0, 9.0]);
        assert!((lines[1][0][1] - 6.0).abs() < 1e-12);
        assert!((lines[1][0][0].abs() - 1.5).abs() < 1e-12);
    }

    /// The arrow sits to the right of the plan's top and has its 10 mm shaft; with no lines there is no arrow.
    #[test]
    fn the_arrow_is_placed_past_the_plan_and_needs_a_plan() {
        let plan = vec![Mark::Line {
            points: vec![[0.0, 0.0], [100.0, 200.0]],
            closed: false,
            colour: [0.0; 3],
            width: LAYER_MM,
            dashes: Vec::new(),
            source: None,
            arc: None,
        }];
        let arrow = marks(&plan, [0.0; 3]);
        let Mark::Line { points, .. } = &arrow[0] else {
            panic!("the shaft is a line");
        };
        assert_eq!(points[0], [115.0, 175.0]);
        assert!((points[1][1] - points[0][1] - LENGTH_MM).abs() < 1e-9);
        assert!(marks(&[], [0.0; 3]).is_empty());
    }
}
