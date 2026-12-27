//! `Smooth`: evens out picked control points, or all the points of chosen curves, by moving
//! each part of the way towards the middle of its neighbours.

use crate::commands::{
    ask_objects, geometry_failed, ghost_results, objects_or_selection, unexpected,
};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Grip};
use curva_kernel::{Curve, KernelError};

/// How far each point moves towards the middle of its neighbours unless another is typed.
// Rhino 8's SmoothFactor (#737).
const DEFAULT_FACTOR: f64 = 0.2;

/// Rhino's `X`, `Y` and `Z` options, all on until turned off, and the key each is remembered by.
const AXES: [(&str, &str); 3] = [("X", "smooth.x"), ("Y", "smooth.y"), ("Z", "smooth.z")];

fn axes(doc: &Document) -> [bool; 3] {
    AXES.map(|(_, key)| doc.remembered(key) != Some(0.0))
}

/// The running command.
#[derive(Default)]
pub struct Smooth {
    grips: Option<Vec<Grip>>,
    /// Curves whose points could not be read, so have no grips and are unchanged.
    unreadable: usize,
}

fn ask_factor(doc: &Document) -> Step {
    let on = axes(doc);
    Step::Ask(Request {
        prompt: Message::with("prompt.smooth.factor", vec![DEFAULT_FACTOR.to_string()]),
        options: AXES.map(|(name, _)| name).to_vec(),
        option_labels: (0..3)
            .map(|k| format!("{}={}", AXES[k].0, if on[k] { "Yes" } else { "No" }))
            .collect(),
        allow_empty: true,
        ..Request::new("prompt.smooth.factor", Kind::Number)
    })
}

impl Smooth {
    fn smoothed(&self, doc: &Document, factor: f64) -> Result<Vec<(u64, Curve)>, KernelError> {
        let grips = self.grips.as_deref().unwrap_or_default();
        doc.grips_smoothed(grips, factor, axes(doc))
    }
}

impl Command for Smooth {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(grips) = self.grips.clone() else {
            let picked = doc.grip_selection();
            if answer.is_none() && !picked.is_empty() {
                self.grips = Some(picked);
                return ask_factor(doc);
            }
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.smooth.objects");
            };
            // Every control point of the chosen curves; those without points are left out.
            let mut all: Vec<Grip> = Vec::new();
            let mut unreadable = 0;
            for object in doc
                .state()
                .objects
                .iter()
                .filter(|o| chosen.contains(&o.id))
            {
                let count = match object.curve().map(Curve::control_points) {
                    Some(Ok(points)) => points.len(),
                    // A curve whose points cannot be read has no grips, and is counted.
                    Some(Err(_)) => {
                        unreadable += 1;
                        0
                    }
                    None => 0,
                };
                all.extend((0..count).map(|index| (object.id, index)));
            }
            if all.is_empty() {
                return Step::Failed(Message::new("error.no_points"));
            }
            self.grips = Some(all);
            self.unreadable = unreadable;
            return ask_factor(doc);
        };
        let factor = match answer {
            Some(Answer::Empty) => DEFAULT_FACTOR,
            Some(Answer::Number(factor)) if (0.0..=1.0).contains(&factor) => factor,
            Some(Answer::Number(_)) => return ask_factor(doc),
            Some(Answer::Option(name)) => {
                if let Some((_, key)) = AXES.iter().find(|(n, _)| *n == name) {
                    let was_on = doc.remembered(key) != Some(0.0);
                    doc.remember(key, if was_on { 0.0 } else { 1.0 });
                }
                return ask_factor(doc);
            }
            _ => return unexpected(),
        };
        match self.smoothed(doc, factor) {
            Ok(made) => {
                for (id, curve) in made {
                    doc.replace(id, curve);
                }
                if self.unreadable > 0 {
                    return Step::Done(Some(Message::with(
                        "done.smooth_unread",
                        vec![grips.len().to_string(), self.unreadable.to_string()],
                    )));
                }
                Step::Done(Some(Message::with(
                    "done.smooth",
                    vec![grips.len().to_string()],
                )))
            }
            Err(error) => geometry_failed(&error),
        }
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        if self.grips.is_none() {
            return Vec::new();
        }
        let factor = live
            .number
            .filter(|n| (0.0..=1.0).contains(n))
            .unwrap_or(DEFAULT_FACTOR);
        self.smoothed(doc, factor)
            .map(ghost_results)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn zigzag(doc: &mut Document) -> u64 {
        doc.add(
            Curve::polyline(
                vec![[0.0; 3], [1.0, 2.0, 0.0], [2.0, 0.0, 0.0], [3.0, 2.0, 0.0]],
                false,
            )
            .unwrap(),
        )
    }

    #[test]
    fn a_selected_curve_is_smoothed_with_its_ends_kept() {
        let mut doc = Document::default();
        let id = zigzag(&mut doc);
        doc.select(&[id]);
        run(&mut doc, &["smooth", "0.5"]);
        assert_eq!(
            doc.state().objects[0]
                .curve()
                .unwrap()
                .control_points()
                .unwrap(),
            [[0.0; 3], [1.0, 1.0, 0.0], [2.0, 1.0, 0.0], [3.0, 2.0, 0.0]]
        );
    }

    #[test]
    fn enter_smooths_by_rhinos_factor() {
        let mut doc = Document::default();
        let points = vec![
            [0.0, 0.0, 0.0],
            [2.0, 4.0, 0.0],
            [4.0, 0.0, 0.0],
            [6.0, 4.0, 0.0],
            [8.0, 0.0, 0.0],
            [10.0, 4.0, 0.0],
        ];
        let id = doc.add(Curve::control_point(points, 3, false).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["smooth", ""]);
        let moved = doc.state().objects[0]
            .curve()
            .unwrap()
            .control_points()
            .unwrap();
        // Rhino 8 (SmoothFactor 0.2): (2, 3.2), (4, 0.8), (6, 3.2), (8, 0.8), ends kept.
        for (got, want) in moved[1..5].iter().zip([3.2, 0.8, 3.2, 0.8]) {
            assert!((got[1] - want).abs() < 1e-9, "{moved:?}");
        }
    }

    #[test]
    fn only_picked_points_move() {
        let mut doc = Document::default();
        let id = zigzag(&mut doc);
        doc.points_on(&[id]);
        doc.select_grips(&[(id, 1)]);
        run(&mut doc, &["smooth", "1"]);
        let points = doc.state().objects[0]
            .curve()
            .unwrap()
            .control_points()
            .unwrap();
        assert_eq!(points[1], [1.0, 0.0, 0.0]);
        assert_eq!(points[2], [2.0, 0.0, 0.0]);
    }

    #[test]
    fn a_factor_outside_nought_to_one_is_asked_again() {
        let mut doc = Document::default();
        let id = zigzag(&mut doc);
        doc.select(&[id]);
        let processor = run(&mut doc, &["smooth", "3"]);
        assert!(processor.is_running());
    }

    #[test]
    fn an_axis_turned_off_stays_put_and_is_remembered() {
        // Rhino 8, -Smooth Y=No on these points at 0.5: x and z move, y stays.
        let mut doc = Document::default();
        let points = vec![[0.0; 3], [1.0, 4.0, 4.0], [4.0, 0.0, 0.0]];
        let id = doc.add(Curve::polyline(points, false).unwrap());
        doc.select(&[id]);
        let moved = |doc: &Document| {
            let curve = doc.state().objects[0].curve().unwrap();
            curve.control_points().unwrap()[1]
        };
        run(&mut doc, &["smooth", "Y", "0.5"]);
        assert_eq!(moved(&doc), [1.5, 4.0, 2.0]);
        // Still off the next time.
        doc.select(&[id]);
        run(&mut doc, &["smooth", "0.5"]);
        assert_eq!(moved(&doc), [1.75, 4.0, 1.0]);
    }
}
