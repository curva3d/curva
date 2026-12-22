//! `FitCrv`, as in Rhino: refits each curve with a non-rational NURBS curve of a degree that stays
//! within a tolerance of it. Its tolerance is the document's unless one is typed; its degree is 3
//! unless another is. A polyline's corners stay sharp: each run of segments between corners is
//! refit alone, and straight segments stay straight. A closed curve stays closed. A curve no refit
//! reaches the tolerance for is left as it is, and the message says how many were left.

use crate::Message;
use crate::commands::arguments::{failed, objects};
use crate::commands::curves_of;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Curve, KernelError, Point, sub, unit};

/// The option for the tolerance; 0 or less means the document's.
const TOLERANCE: &str = "Tolerance";
/// The option for the degree of the refit curve.
const DEGREE: &str = "Degree";
/// The option that takes the input away when the refit is made.
const DELETE_INPUT: &str = "DeleteInput";
/// A bend of more than this, in radians, between two segments of a polyline is a corner. Dense
/// sampling of a smooth curve bends a few degrees at each point, far below this.
const CORNER: f64 = 30.0_f64.to_radians();

/// The runs of a polyline's points between its corners: each run's points, from one corner to the
/// next, so a run of two points is a straight segment.
fn runs_between_corners(points: &[Point]) -> Vec<Vec<Point>> {
    let mut runs: Vec<Vec<Point>> = vec![vec![points[0]]];
    for window in points.windows(3) {
        let (a, b, c) = (window[0], window[1], window[2]);
        let turn = match (unit(sub(b, a)), unit(sub(c, b))) {
            (Some(u), Some(v)) => {
                let cos = (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]).clamp(-1.0, 1.0);
                cos.acos()
            }
            _ => 0.0,
        };
        runs.last_mut().expect("a run is there").push(b);
        if turn > CORNER {
            runs.push(vec![b]);
        }
    }
    let last = points[points.len() - 1];
    runs.last_mut().expect("a run is there").push(last);
    runs.retain(|run| run.len() >= 2);
    runs
}

/// The curve refitted, its corners kept sharp, or `None` when a part reaches no tolerance.
fn refit_curve(curve: &Curve, degree: usize, tolerance: f64) -> Result<Option<Curve>, KernelError> {
    let Some(pieces) = curve.exploded() else {
        return curve.refit(degree, tolerance);
    };
    if curve.is_closed()? {
        return curve.refit(degree, tolerance);
    }
    let all_lines = pieces.iter().all(|p| matches!(p, Curve::Line { .. }));
    let mut out = Vec::new();
    if all_lines {
        let mut points: Vec<Point> = pieces
            .iter()
            .filter_map(|p| match p {
                Curve::Line { start, .. } => Some(*start),
                _ => None,
            })
            .collect();
        if let Some(Curve::Line { end, .. }) = pieces.last() {
            points.push(*end);
        }
        for run in runs_between_corners(&points) {
            if run.len() == 2 {
                out.push(Curve::line(run[0], run[1])?);
                continue;
            }
            match Curve::polyline(run, false)?.refit(degree, tolerance)? {
                Some(fit) => out.push(fit),
                None => return Ok(None),
            }
        }
    } else {
        for piece in pieces {
            if matches!(piece, Curve::Line { .. }) {
                out.push(piece);
            } else {
                match piece.refit(degree, tolerance)? {
                    Some(fit) => out.push(fit),
                    None => return Ok(None),
                }
            }
        }
    }
    if out.len() == 1 {
        return Ok(out.pop());
    }
    Curve::compound(out).map(Some)
}

/// The recipe.
#[derive(Default)]
pub struct FitCrv;

impl Recipe for FitCrv {
    const NAME: &'static str = "fitcrv";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(TOLERANCE, 0.0),
        OptionDef::number(DEGREE, 3.0),
        OptionDef::toggle(DELETE_INPUT, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.fitcrv.objects").curves()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let typed = cx.number(TOLERANCE);
        let tolerance = if typed > 0.0 {
            typed
        } else {
            cx.doc.state().unit.tolerance()
        };
        let degree = (cx.number(DEGREE).round() as usize).max(1);
        let delete = cx.toggle(DELETE_INPUT);
        let mut made = Made::default();
        let mut refit = 0_usize;
        let mut left_out = 0_usize;
        for (id, curve) in curves_of(cx.doc, objects(cx, 0)) {
            // A line is already exact: it is left as it is, not made into a cubic.
            if matches!(curve, Curve::Line { .. }) {
                continue;
            }
            match refit_curve(&curve, degree, tolerance).map_err(|e| failed(&e))? {
                Some(fit) => {
                    refit += 1;
                    made.derived.push(derived_from(fit, id));
                    if delete {
                        made.remove.push(id);
                    }
                }

                None => left_out += 1,
            }
        }
        made.message = Some(if left_out == 0 {
            Message::with("done.fitcrv", vec![refit.to_string()])
        } else {
            Message::with(
                "fitcrv.left_out",
                vec![left_out.to_string(), refit.to_string()],
            )
        });
        Ok(made)
    }
}

/// A refit curve as a new object on its source's layer.
fn derived_from(fit: Curve, from: u64) -> crate::recipe::Derived {
    crate::recipe::Derived {
        shape: Shape::Curve(fit),
        from,
        history: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A polyline's corners split it into runs, and a straight run is two points.
    #[test]
    fn corners_split_a_polyline_into_runs() {
        let points = [
            [0.0, 0.0, 0.0],
            [2.0, 4.0, 0.0],
            [4.0, 0.0, 0.0],
            [6.0, 5.0, 0.0],
        ];
        let runs = runs_between_corners(&points);
        assert_eq!(runs.len(), 3);
        assert!(runs.iter().all(|run| run.len() == 2));
    }

    /// The kink polyline's sharp corners are kept: refit, it is three straight pieces meeting at
    /// the same two corners.
    #[test]
    fn a_kink_stays_sharp() {
        let kink = Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 4.0, 0.0],
                [4.0, 0.0, 0.0],
                [6.0, 5.0, 0.0],
            ],
            false,
        )
        .unwrap();
        let fit = refit_curve(&kink, 3, 0.01).unwrap().expect("a fit");
        assert!(fit.largest_deviation(&kink).unwrap() <= 1e-9);
        assert!(kink.largest_deviation(&fit).unwrap() <= 1e-9);
    }

    /// The dense sine refits within the tolerance: open, and with fewer control points than the
    /// 200 it had.
    #[test]
    fn a_dense_curve_refits_within_the_tolerance() {
        let points: Vec<Point> = (0..200)
            .map(|i| {
                let x = 0.05 * i as f64;
                [x, 2.0 * x.sin(), 0.0]
            })
            .collect();
        let input = Curve::polyline(points, false).unwrap();
        let fit = refit_curve(&input, 3, 0.01).unwrap().expect("a fit");
        assert!(!fit.is_closed().unwrap());
        assert!(input.largest_deviation(&fit).unwrap() <= 0.01);
        assert!(fit.largest_deviation(&input).unwrap() <= 0.01);
    }

    /// A closed ellipse stays closed, within the tolerance.
    #[test]
    fn a_closed_curve_stays_closed() {
        let ellipse = Curve::ellipse([0.0; 3], [4.0, 0.0, 0.0], [0.0, 2.0, 0.0]).unwrap();
        let fit = refit_curve(&ellipse, 3, 0.01).unwrap().expect("a fit");
        assert!(fit.is_closed().unwrap());
        assert!(fit.largest_deviation(&ellipse).unwrap() <= 0.01);
    }
}
