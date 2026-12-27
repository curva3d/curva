//! A run of `FromCurves` for doors and windows: each curve picked is made into an opening, or left out
//! with its reason, and the other curves still go in. The openings a run has made so far are passed to
//! each curve, so that of two overlapping curves the first wins and the later one is left out.

use crate::Message;
use crate::recipe::{Context, Made};
use crate::text::Translations;
use curva_document::Shape;
use curva_kernel::Point;

/// What a run made, and the curves it left out with the key of each reason.
#[derive(Default)]
pub(super) struct Run {
    /// The openings made, in the order of the curves.
    pub made: Vec<Shape>,
    /// How many of them are only a rectangle around their curve.
    pub rectangles: usize,
    /// The curves left out, with the key of the reason each cannot be an opening.
    pub skipped: Vec<(u64, &'static str)>,
}

/// The sampled points of the curve `id`, or `None` when it is not a curve.
pub(super) fn curve_points(cx: &Context<'_>, id: u64) -> Option<Vec<Point>> {
    cx.doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| o.shape.curve())
        .and_then(|curve| curve.sample().ok())
}

/// Makes each of the curves picked into an opening with `one`, which is given the openings made so far
/// in the run. Its error is the key of the reason the curve is left out.
pub(super) fn run_curves(
    cx: &Context<'_>,
    ids: &[u64],
    one: impl Fn(&Context<'_>, u64, &[Shape]) -> Result<(Shape, bool), &'static str>,
) -> Run {
    let mut run = Run::default();
    for &id in ids {
        match one(cx, id, &run.made) {
            Ok((shape, rectangle)) => {
                run.made.push(shape);
                run.rectangles += usize::from(rectangle);
            }
            Err(key) => run.skipped.push((id, key)),
        }
    }
    run
}

/// The curves left out, each as its id and the reason it cannot be an opening, joined in order.
pub(super) fn reasons_text(skipped: &[(u64, &'static str)]) -> String {
    let words = Translations::english();
    skipped
        .iter()
        .map(|&(id, key)| format!("{id}: {}", words.render(&Message::new(key))))
        .collect::<Vec<String>>()
        .join("; ")
}

/// The message for a run: the openings it made, and the curves it left out with their reasons, or the
/// error `error` (given the reasons) when it made none. `done` takes the count and the rest of the
/// report.
pub(super) fn finish(run: Run, done: &'static str, error: &'static str) -> Result<Made, Message> {
    let words = Translations::english();
    let reasons = reasons_text(&run.skipped);
    if run.made.is_empty() {
        return Err(Message::with(error, vec![reasons]));
    }
    let count = run.made.len().to_string();
    let mut tail = Vec::new();
    if !run.skipped.is_empty() {
        let left = Message::with(
            "done.fromcurves.left",
            vec![run.skipped.len().to_string(), reasons],
        );
        tail.push(words.render(&left));
    }
    if run.rectangles > 0 {
        let rectangles = Message::with(
            "done.fromcurves.rectangles",
            vec![run.rectangles.to_string()],
        );
        tail.push(words.render(&rectangles));
    }
    Ok(Made {
        add: run.made,
        message: Some(Message::with(done, vec![count, tail.join(" ")])),
        ..Made::default()
    })
}
