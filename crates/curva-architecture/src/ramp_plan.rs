//! A ramp's plan: the outline of each flight, an arrow up its first run, and its slope in percent.
//! The outlines and the arrow are drawn in model units; the slope's text is drawn at the document's
//! annotation text height, which is its size on paper.

use crate::ramp_object::{self, Values};
use curva_document::annotation::{Text, TextAlign};
use curva_document::plan::{Level, PlanCurve, PlanData, PlanRole, PlanText};
use curva_kernel::{Curve, Point};

/// The half angle of the arrow's head, in radians: 30 degrees.
const HEAD_ANGLE: f64 = std::f64::consts::FRAC_PI_6;

/// The plan of a ramp with these values along its path: each flight's outline, an arrow up the
/// first run, and the slope in percent beside it. Values and path are in model units.
#[must_use]
pub fn plan_of(values: &Values, path: &[Point], text_height: f64) -> PlanData {
    let mut plan = PlanData::default();
    let width = ramp_object::number(values, "width").unwrap_or(0.0);
    let rise = ramp_object::number(values, "rise").unwrap_or(0.0);
    let (every, landing) = ramp_object::landings_of(values);
    let footprints = ramp_object::footprints(width, path, every, landing);
    for quad in &footprints {
        if let Ok(curve) = Curve::polyline(quad.to_vec(), true) {
            plan.curves.push(plan_curve(curve, PlanRole::Projected));
        }
    }
    for line in ramp_object::landing_lines(width, path, every, landing) {
        if let Ok(curve) = Curve::polyline(line.to_vec(), false) {
            plan.curves.push(plan_curve(curve, PlanRole::Projected));
        }
    }
    let Some(first) = footprints.first() else {
        return plan;
    };
    let start = mid(first[0], first[3]);
    let tip = mid(first[1], first[2]);
    let (dx, dy) = (tip[0] - start[0], tip[1] - start[1]);
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return plan;
    }
    let d = [dx / length, dy / length];
    let head = width / 4.0;
    let back = |sign: f64| {
        let (c, s) = ((sign * HEAD_ANGLE).cos(), (sign * HEAD_ANGLE).sin());
        let r = [d[0] * c - d[1] * s, d[0] * s + d[1] * c];
        [tip[0] - r[0] * head, tip[1] - r[1] * head, 0.0]
    };
    if let Ok(curve) = Curve::polyline(vec![start, tip], false) {
        plan.curves.push(plan_curve(curve, PlanRole::Symbol));
    }
    if let Ok(curve) = Curve::polyline(vec![back(1.0), tip, back(-1.0)], false) {
        plan.curves.push(plan_curve(curve, PlanRole::Symbol));
    }
    let run = ramp_object::sloped_of(values, path);
    let percent = if run > 0.0 { rise / run * 100.0 } else { 0.0 };
    let side = [-d[1], d[0], 0.0];
    let origin = [
        (start[0] + tip[0]) / 2.0 + side[0] * width * 0.75,
        (start[1] + tip[1]) / 2.0 + side[1] * width * 0.75,
        0.0,
    ];
    plan.texts.push(PlanText {
        text: Text {
            content: format!("{percent:.0}%"),
            origin,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: text_height,
            font: None,
            align: TextAlign::Left,
            style: 0,
        },
        role: PlanRole::Symbol,
        category: "symbol".to_owned(),
        level: Level::Medium,
    });
    plan
}

fn mid(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.0]
}

fn plan_curve(curve: Curve, role: PlanRole) -> PlanCurve {
    PlanCurve {
        curve,
        role,
        category: "symbol".to_owned(),
        level: Level::Medium,
        hatch: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_plan_has_an_outline_per_flight_an_arrow_and_its_percent() {
        let values = ramp_object::new_values(1200.0, 150.0, 3000.0);
        let path = vec![[0.0, 0.0, 0.0], [50000.0, 0.0, 0.0]];
        let plan = plan_of(&values, &path, 2.5);
        // One outline, two arrow lines, and the text.
        assert_eq!(plan.curves.len(), 3);
        assert_eq!(plan.texts.len(), 1);
        assert_eq!(plan.texts[0].text.content, "6%");
    }
}
