//! The DN and direction arrow a stair's plan from above draws (Curva's own symbols): DN at the
//! upper end, and an arrow pointing down the stair from there, on by default.

use crate::stairs::{PLAN_TEXT_PAPER_MM, run_axes};
use curva_document::annotation::{Text, TextAlign};
use curva_document::plan::{Level, PlanCurve, PlanRole, PlanText};
use curva_kernel::{Curve, Point};

/// The plan setting that turns the direction arrow on, or off; on unless the stair says otherwise.
pub const PLAN_ARROWS: &str = "plan_arrows";

/// A plan line of Curva's own, drawn as a symbol.
fn symbol_line(points: Vec<Point>) -> Option<PlanCurve> {
    Some(PlanCurve {
        curve: Curve::polyline(points, false).ok()?,
        role: PlanRole::Symbol,
        category: "symbol".to_owned(),
        level: Level::Medium,
        hatch: None,
    })
}

/// The arrow a stair's plan from above draws, pointing down the stair from its upper end: a shaft
/// of one metre and a head with two barbs of 150 mm, in the model's units.
pub(crate) fn down_arrow(path: &[Point], unit: f64) -> Vec<PlanCurve> {
    let (Some(first), Some(last)) = (path.first(), path.last()) else {
        return Vec::new();
    };
    let (dx, dy) = (first[0] - last[0], first[1] - last[1]);
    let length = dx.hypot(dy);
    if length < 1e-9 {
        return Vec::new();
    }
    // Down the stair, from its upper end towards its lower one.
    let down = [dx / length, dy / length];
    let shaft = 1000.0 / unit;
    let barb = 150.0 / unit;
    let tip = [
        last[0] + down[0] * shaft,
        last[1] + down[1] * shaft,
        last[2],
    ];
    // The barbs trail the head: the back direction turned by 30 degrees either way.
    let back = [-down[0], -down[1]];
    let trail = |degrees: f64| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        [back[0] * cos - back[1] * sin, back[0] * sin + back[1] * cos]
    };
    let (left, right) = (trail(30.0), trail(-30.0));
    let head_left = [tip[0] + left[0] * barb, tip[1] + left[1] * barb, tip[2]];
    let head_right = [tip[0] + right[0] * barb, tip[1] + right[1] * barb, tip[2]];
    [
        symbol_line(vec![*last, tip]),
        symbol_line(vec![head_left, tip, head_right]),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The text a stair's plan from above draws: DN at its upper end, on the side the UP is on.
pub(crate) fn down_text(path: &[Point], unit: f64) -> Vec<PlanText> {
    let (Some(last), Some((x, y))) = (path.last(), run_axes(path)) else {
        return Vec::new();
    };
    let side = 150.0 / unit;
    let origin = [last[0] + y[0] * side, last[1] + y[1] * side, last[2]];
    vec![PlanText {
        text: Text {
            content: "DN".to_owned(),
            origin,
            x,
            y,
            height: PLAN_TEXT_PAPER_MM,
            font: None,
            align: TextAlign::default(),
            style: 0,
        },
        role: PlanRole::Symbol,
        category: "symbol".to_owned(),
        level: Level::Medium,
    }]
}
