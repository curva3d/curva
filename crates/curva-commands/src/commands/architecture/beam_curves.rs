//! `BeamFromCurves`: a beam along each picked line, and along each piece of a picked polyline. The
//! curves stay. A curve that is not a line or a polyline cannot be a beam, so it is left out, and
//! the number left out is reported once, with the beams made.

use super::member::{BEAM_OPTIONS, beam_arc_shapes, beam_path, beam_shapes};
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
        super::member::choices_with_own(cx, option)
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
            let arc = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.curve())
                .and_then(arc_points);
            if let Some(arc) = arc {
                add.extend(beam_arc_shapes(cx, arc)?);
                beams += 1;
                continue;
            }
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
                    if left_out > 0 {
                        "done.beamfromcurves.curved"
                    } else {
                        "done.beamfromcurves"
                    },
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

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::members::BEAM_TYPE;
    use curva_document::{Document, Shape};

    fn beams(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == BEAM_TYPE)
            .count()
    }

    #[test]
    fn each_line_and_polyline_piece_makes_a_beam_and_the_rest_are_left_out() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["line", "0,0", "6000,0"]);
        run(&mut doc, &["circle", "3000,2000", "500"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let before = ids.len();
        doc.select(&ids);
        run(&mut doc, &["beamfromcurves"]);
        // The rectangle's four sides and the line are five beams; the circle is left out.
        assert_eq!(beams(&doc), 5);
        assert_eq!(doc.state().objects.len(), before + 5, "the curves stay");
        assert!(
            doc.state()
                .objects
                .iter()
                .any(|o| matches!(o.shape, Shape::Curve(_))),
            "the curves are still there"
        );
    }

    #[test]
    fn a_mirrored_beam_says_so_and_a_plain_one_does_not() {
        let mut doc = Document::default();
        run(&mut doc, &["beam", "mirror", "0,0", "6000,0"]);
        run(&mut doc, &["beam", "0,2000", "6000,2000"]);
        let values: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == BEAM_TYPE)
            .map(|o| o.values.get("mirror").and_then(|v| v.as_bool()))
            .collect();
        assert_eq!(values.len(), 2);
        assert_eq!(values[0], Some(true));
        assert_eq!(values[1], None);
    }
}

/// The start, middle and end of a picked arc: its middle is half way round its sweep. None for any
/// other curve.
fn arc_points(curve: &Curve) -> Option<[Point; 3]> {
    let Curve::Arc {
        centre,
        radius,
        x,
        y,
        sweep,
    } = curve
    else {
        return None;
    };
    let at = |t: f64| -> Point {
        let (s, c) = t.sin_cos();
        [0, 1, 2].map(|i| centre[i] + radius * (c * x[i] + s * y[i]))
    };
    Some([at(0.0), at(sweep / 2.0), at(*sweep)])
}
