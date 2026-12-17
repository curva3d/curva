//! Straight lines between points of the model as a view shows them.
//!
//! egui cuts a dashed line into one shape per dash along its whole length, on screen or not. A
//! model point just in front of the eye lands millions of points off screen, so dashing straight to
//! it asked for tens of gigabytes and Curva exited (#1230). Each line is first cut to the part that
//! can be seen.

use eframe::egui;

/// How far past the view a line is kept, so that its cut ends never show.
const MARGIN: f32 = 16.0;

/// The part of the line from `from` to `to`, both in screen points, that can show in `view`.
/// `None` when the line passes the view by, or an end is not a number.
pub(crate) fn in_view(view: egui::Rect, [from, to]: [[f64; 2]; 2]) -> Option<[egui::Pos2; 2]> {
    clipped(view.expand(MARGIN), from, to)
}

/// The part of the segment from `a` to `b` inside `rect` (Liang and Barsky's line clipping: Foley
/// et al., *Computer Graphics: Principles and Practice*, 2nd ed., section 3.12.4). Worked out in
/// `f64`: an `f32` cannot hold a far end to a point's accuracy.
fn clipped(rect: egui::Rect, a: [f64; 2], b: [f64; 2]) -> Option<[egui::Pos2; 2]> {
    if !a.iter().chain(&b).all(|value| value.is_finite()) {
        return None;
    }
    let low = [f64::from(rect.min.x), f64::from(rect.min.y)];
    let high = [f64::from(rect.max.x), f64::from(rect.max.y)];
    let step = [b[0] - a[0], b[1] - a[1]];
    let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
    for axis in 0..2 {
        if step[axis] == 0.0 {
            if a[axis] < low[axis] || a[axis] > high[axis] {
                return None;
            }
            continue;
        }
        let first = (low[axis] - a[axis]) / step[axis];
        let second = (high[axis] - a[axis]) / step[axis];
        enter = enter.max(first.min(second));
        leave = leave.min(first.max(second));
    }
    if enter > leave {
        return None;
    }
    let at = |t: f64| egui::pos2((a[0] + step[0] * t) as f32, (a[1] + step[1] * t) as f32);
    Some([at(enter), at(leave)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> egui::Rect {
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 600.0))
    }

    fn dashes(ends: [[f64; 2]; 2]) -> Vec<egui::Shape> {
        let stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
        in_view(view(), ends).map_or_else(Vec::new, |line| {
            egui::Shape::dashed_line(&line, stroke, 6.0, 4.0)
        })
    }

    #[test]
    fn a_line_to_a_point_far_off_screen_is_dashed_only_where_it_shows() {
        for far in [[1.0e12, 300.0], [-3.0e11, 8.0e11], [400.0, -1.0e15]] {
            let drawn = dashes([[400.0, 300.0], far]).len();
            assert!(drawn > 0 && drawn < 100, "{drawn} dashes to {far:?}");
        }
    }

    #[test]
    fn a_line_with_both_ends_far_off_screen_still_crosses_the_view() {
        let line = in_view(view(), [[-1.0e12, 300.0], [1.0e12, 300.0]]).unwrap();
        assert!(line[0].x <= 0.0 && line[1].x >= 800.0, "{line:?}");
        assert!((line[0].y - 300.0).abs() < 0.5 && (line[1].y - 300.0).abs() < 0.5);
    }

    #[test]
    fn a_line_inside_the_view_keeps_its_ends() {
        let line = in_view(view(), [[10.0, 20.0], [500.0, 400.0]]);
        assert_eq!(
            line,
            Some([egui::pos2(10.0, 20.0), egui::pos2(500.0, 400.0)])
        );
    }

    #[test]
    fn a_line_that_passes_the_view_by_or_has_no_end_draws_nothing() {
        for ends in [
            [[-500.0, -500.0], [1.0e12, -500.0]],
            [[900.0, 0.0], [900.0, 600.0]],
            [[0.0, 0.0], [f64::INFINITY, 0.0]],
            [[f64::NAN, 0.0], [10.0, 10.0]],
        ] {
            assert_eq!(in_view(view(), ends), None, "{ends:?}");
        }
    }
}
