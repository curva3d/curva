//! A ramp's plan: its outline, a line across at each end of its flights, an arrow along its middle
//! that points up, and its slope in percent on every flight. The text has the height it is given on paper, at any
//! scale.

use crate::ramp_object::Ramp;
use crate::ramp_path::{self, Kind, Station};
use curva_document::annotation::{Text, TextAlign};
use curva_document::plan::{Level, PlanCurve, PlanData, PlanRole, PlanText};
use curva_kernel::{Curve, Point};

/// The half angle of the arrow's head.
const HEAD_ANGLE: f64 = std::f64::consts::FRAC_PI_6;

/// The length of the arrow's head, as a part of the ramp's width.
const HEAD: f64 = 0.25;

/// The room between the arrow and the text beside it, as a part of the ramp's width.
const TEXT_GAP: f64 = 0.08;

/// The plan of a ramp along its path, both in the model's unit.
#[must_use]
pub fn plan_of(ramp: &Ramp, path: &[Point], text_height: f64) -> PlanData {
    let mut plan = PlanData::default();
    let half = ramp.width / 2.0;
    let mut line = |points: Vec<Point>, closed: bool, role: PlanRole| {
        let flat = points.into_iter().map(|p| [p[0], p[1], 0.0]).collect();
        if let Ok(curve) = Curve::polyline(flat, closed) {
            plan.curves.push(PlanCurve {
                curve,
                role,
                category: "ramp".to_owned(),
                level: Level::Medium,
                hatch: None,
            });
        }
    };
    // Points in the same place have no direction to offset them in.
    let mut path = path.to_vec();
    path.dedup_by(|a, b| a[0] == b[0] && a[1] == b[1]);
    if let (Some(mut outline), Some(right)) = (
        ramp_path::offset(&path, half),
        ramp_path::offset(&path, -half),
    ) {
        outline.extend(right.into_iter().rev());
        line(outline, true, PlanRole::Projected);
    }
    let legs = ramp_path::legs_of(&path, ramp.width);
    let pieces = ramp.pieces(&path);
    for pair in pieces.windows(2) {
        // On the leg of the piece that is not a corner, or of the first of two that are.
        let of = if pair[0].kind == Kind::Corner {
            pair[1]
        } else {
            pair[0]
        };
        if let Some(Station { at, along, across }) = ramp_path::station(&legs, of.middle()) {
            let by = pair[0].end - of.middle();
            let p = [at[0] + along[0] * by, at[1] + along[1] * by];
            let side = |s: f64| [p[0] + across[0] * s, p[1] + across[1] * s, 0.0];
            line(vec![side(half), side(-half)], false, PlanRole::Projected);
        }
    }
    let Some(top) = ramp_path::station(&legs, ramp_path::drawn_length(&path)) else {
        return plan;
    };
    let tip = top.at;
    let back = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        let [x, y, _] = top.along;
        let length = ramp.width * HEAD;
        [
            tip[0] - (x * cos - y * sin) * length,
            tip[1] - (x * sin + y * cos) * length,
            0.0,
        ]
    };
    let head = vec![back(HEAD_ANGLE), tip, back(-HEAD_ANGLE)];
    line(path.clone(), false, PlanRole::Symbol);
    line(head, false, PlanRole::Symbol);
    plan.texts = slope_texts(ramp, &path, text_height);
    plan
}

/// The slope in percent along the middle of every flight, each readable from the bottom of the
/// sheet or from its right. The longest flight always has it; a shorter one where it fits.
fn slope_texts(ramp: &Ramp, path: &[Point], height: f64) -> Vec<PlanText> {
    let Some(percent) = ramp.percent(path) else {
        return Vec::new();
    };
    let legs = ramp_path::legs_of(path, ramp.width);
    let pieces = ramp.pieces(path).into_iter();
    let flights: Vec<_> = pieces.filter(|piece| piece.kind == Kind::Flight).collect();
    let longest = flights.iter().map(|f| f.length()).fold(0.0, f64::max);
    let text_on = |flight: &ramp_path::Piece| {
        let middle = ramp_path::station(&legs, flight.middle())?;
        let [x, y, _] = middle.along;
        let turned = x < -1e-9 || (x.abs() <= 1e-9 && y < 0.0);
        let x = if turned { [-x, -y, 0.0] } else { [x, y, 0.0] };
        let up = [-x[1], x[0], 0.0];
        let gap = ramp.width * TEXT_GAP;
        let shorter = flight.length() < longest * (1.0 - 1e-9);
        Some(PlanText {
            text: Text {
                content: percent_text(percent),
                origin: [middle.at[0] + up[0] * gap, middle.at[1] + up[1] * gap, 0.0],
                x,
                y: up,
                height,
                font: None,
                align: TextAlign::Centre,
                style: 0,
                columns: Vec::new(),
                heading_rows: 0,
                total_rows: 0,
            },
            room: shorter.then(|| flight.length()),
            role: PlanRole::Symbol,
            category: "ramp".to_owned(),
            level: Level::Medium,
        })
    };
    flights.iter().filter_map(text_on).collect()
}

/// A slope to a tenth of a percent, without the tenth when it is none: `6%`, `8.3%`.
fn percent_text(percent: f64) -> String {
    let tenths = (percent * 10.0).round() / 10.0;
    format!("{tenths}%")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(landing_every: f64) -> Ramp {
        Ramp {
            width: 1200.0,
            thickness: 150.0,
            rise: 1000.0,
            base_offset: 0.0,
            landing_every,
            landing_length: 1500.0,
        }
    }

    fn drawn(plan: &PlanData, role: PlanRole) -> Vec<Vec<Point>> {
        let curves = plan.curves.iter().filter(|c| c.role == role);
        curves
            .map(|c| c.curve.sample().expect("it samples"))
            .collect()
    }

    #[test]
    fn a_ramp_plan_has_its_outline_an_arrow_and_its_percent() {
        let path = [[0.0, 0.0, 0.0], [50000.0, 0.0, 0.0]];
        let ramp = Ramp {
            rise: 3000.0,
            ..ramp(0.0)
        };
        let plan = plan_of(&ramp, &path, 2.5);
        // One outline, two arrow lines, and the text.
        assert_eq!(plan.curves.len(), 3);
        assert_eq!(plan.texts.len(), 1);
        assert_eq!(plan.texts[0].text.content, "6%");
    }

    #[test]
    fn a_landing_has_a_line_across_at_each_end_and_a_corner_as_well() {
        let path = [[0.0; 3], [14000.0, 0.0, 0.0], [14000.0, 6000.0, 0.0]];
        // One rest landing on the first leg, and the corner.
        let plan = plan_of(&ramp(8000.0), &path, 2.5);
        let lines = drawn(&plan, PlanRole::Projected);
        assert_eq!(lines.len(), 1 + 4, "the outline and four lines across");
        for x in [8000.0, 9500.0, 13400.0] {
            let there = |line: &&Vec<Point>| {
                line.len() == 2 && line.iter().all(|p| (p[0] - x).abs() < 1e-6)
            };
            assert_eq!(lines.iter().filter(there).count(), 1, "at {x}: {lines:?}");
        }
        let up = |line: &&Vec<Point>| line.len() == 2 && (line[0][1] - 600.0).abs() < 1e-6;
        let last = lines
            .iter()
            .filter(up)
            .find(|l| (l[1][1] - 600.0).abs() < 1e-6);
        assert!(last.is_some(), "the second flight starts at 600: {lines:?}");
    }

    /// Every flight carries the slope; only the longest has it whatever the plan's scale.
    #[test]
    fn each_flight_has_its_slope_and_a_short_one_only_where_it_fits() {
        let path = [[0.0; 3], [14000.0, 0.0, 0.0], [14000.0, 6000.0, 0.0]];
        let plan = plan_of(&ramp(8000.0), &path, 2.5);
        let rooms: Vec<Option<f64>> = plan.texts.iter().map(|t| t.room).collect();
        assert_eq!(rooms.len(), 3);
        assert_eq!(rooms[0], None);
        assert!((rooms[1].expect("a shorter flight") - 3900.0).abs() < 1e-6);
        assert!((rooms[2].expect("a shorter flight") - 5400.0).abs() < 1e-6);
        let first = &plan.texts[0].text;
        assert!(plan.texts.iter().all(|t| t.text.content == first.content));
    }

    /// The arrow follows the path, and its head is at the top end.
    #[test]
    fn the_arrow_points_up_the_ramp() {
        let path = [[0.0; 3], [10000.0, 0.0, 0.0], [10000.0, 8000.0, 0.0]];
        let plan = plan_of(&ramp(0.0), &path, 2.5);
        let arrow = drawn(&plan, PlanRole::Symbol);
        assert_eq!(arrow[0], path);
        assert_eq!(arrow[1][1], path[2]);
        assert!(arrow[1][0][1] < 8000.0 && arrow[1][2][1] < 8000.0);
    }

    #[test]
    fn the_percent_reads_from_the_bottom_or_the_right() {
        for (to, x) in [
            ([-20000.0, 0.0, 0.0], [1.0, 0.0]),
            ([0.0, -20000.0, 0.0], [0.0, 1.0]),
        ] {
            let plan = plan_of(&ramp(0.0), &[[0.0; 3], to], 2.5);
            let along = plan.texts[0].text.x;
            assert!((along[0] - x[0]).abs() < 1e-9 && (along[1] - x[1]).abs() < 1e-9);
        }
        assert_eq!(percent_text(8.333), "8.3%");
        assert_eq!(percent_text(6.0000001), "6%");
    }
}
