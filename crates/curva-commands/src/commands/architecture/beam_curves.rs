//! `BeamFromCurves`: a beam along each picked line, and along each piece of a picked polyline. The
//! curves stay. A curve that is not a line or a polyline cannot be a beam, so it is left out, and
//! the number left out is reported once, with the beams made.

use super::member::{BEAM_OPTIONS, beam_path, beam_shapes, choices};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Curve, Point};

/// The recipe.
#[derive(Default)]
pub struct BeamFromCurves;

impl Recipe for BeamFromCurves {
    const NAME: &'static str = "beamfromcurves";
    const OPTIONS: &'static [OptionDef] = BEAM_OPTIONS;

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(cx, "beam", option)
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.beamfromcurves.curves").curves()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picked = objects(cx, 0);
        if picked.is_empty() {
            return Ok(Made::default());
        }
        let mut add: Vec<Shape> = Vec::new();
        let mut beams = 0;
        let mut left_out = 0;
        for &id in picked {
            let segments = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.curve())
                .and_then(beam_segments);
            match segments {
                Some(segments) if !segments.is_empty() => {
                    for (first, second) in segments {
                        add.extend(beam_shapes(cx, beam_path(cx, first, second))?);
                        beams += 1;
                    }
                }
                _ => left_out += 1,
            }
        }
        if beams == 0 {
            return Err(Message::new("error.beamfromcurves.none"));
        }
        Ok(Made {
            add,
            message: (!cx.previewing).then(|| {
                Message::with(
                    "done.beamfromcurves",
                    vec![beams.to_string(), left_out.to_string()],
                )
            }),
            ..Made::default()
        })
    }
}

/// The pieces a beam runs along: a line is one piece, and each piece of a polyline is one, closing
/// back at its start when it is closed. Pieces of no length give none. None for a curve that is
/// neither a line nor a polyline.
fn beam_segments(curve: &Curve) -> Option<Vec<(Point, Point)>> {
    let pieces: Vec<(Point, Point)> = match curve {
        Curve::Line { start, end } => vec![(*start, *end)],
        Curve::Polyline { points, closed } if points.len() >= 2 => {
            let mut pieces: Vec<(Point, Point)> = points.windows(2).map(|w| (w[0], w[1])).collect();
            if *closed {
                pieces.push((points[points.len() - 1], points[0]));
            }
            pieces
        }
        _ => return None,
    };
    Some(pieces.into_iter().filter(|(a, b)| a != b).collect())
}
