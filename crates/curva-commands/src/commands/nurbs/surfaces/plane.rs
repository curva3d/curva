//! The `Plane` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::nurbs::curves::rectangle::{corners, from_side};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Body, Curve, Point, cross, dot};

const CENTER: &str = "Center";
const THREE_POINT: &str = "3Point";

/// `Plane`: a flat rectangular surface from two opposite corners, on the plane being drawn on.
/// `Center` takes the centre and a corner; `3Point` takes two corners along one side, then a
/// point on the opposite side, as `Rectangle` does, so the surface can lie at any angle.
#[derive(Default)]
pub struct Plane;

/// The four corners of the surface, in order around it, from the points given for the mode.
fn ring(cx: &Context<'_>) -> Option<Vec<Point>> {
    let [x, y] = cx.plane();
    let (a, b) = (point(cx, 0)?, point(cx, 1)?);
    match cx.mode {
        Some(THREE_POINT) => from_side(a, b, point(cx, 2)?, [x, y]),
        Some(CENTER) => corners(std::array::from_fn(|i| 2.0 * a[i] - b[i]), b, x, y),
        _ => corners(a, b, x, y),
    }
}

impl Recipe for Plane {
    const NAME: &'static str = "plane";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::mode(CENTER), OptionDef::mode(THREE_POINT)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let first = if cx.mode == Some(CENTER) {
            "prompt.rectangle.centre"
        } else {
            "prompt.rectangle.first"
        };
        let mut steps = vec![StepDef::point(first)];
        if let Some(a) = point(cx, 0) {
            if cx.mode == Some(THREE_POINT) {
                steps.push(
                    StepDef::point("prompt.rectangle.side_end")
                        .from(a)
                        .offering(&[]),
                );
                if let Some(b) = point(cx, 1) {
                    steps.push(
                        StepDef::point("prompt.rectangle.opposite")
                            .from(b)
                            .offering(&[]),
                    );
                }
            } else {
                steps.push(
                    StepDef::point("prompt.rectangle.other")
                        .from(a)
                        .offering(&[])
                        .corner(),
                );
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let needed = if cx.mode == Some(THREE_POINT) { 3 } else { 2 };
        if point(cx, needed - 1).is_none() {
            return Ok(Made::default());
        }
        let Some(ring) = ring(cx) else {
            return Err(Message::new("error.flat_rectangle"));
        };
        let [x, y] = cx.plane();
        let up = cross(x, y);
        let line = |p: Point, q: Point| Curve::line(p, q).map_err(|e| failed(&e));
        // As Rhino's Plane: an untrimmed surface, ruled between two opposite sides.
        let near = line(ring[0], ring[1])?;
        let far = line(ring[3], ring[2])?;
        let mut body = Body::ruled(&near, &far, false).map_err(|e| failed(&e))?;
        // The surface faces up out of the plane being drawn on whichever way the corner was
        // dragged, as in Rhino: the edges taken the other way round where it would face down.
        if body
            .face_normal_near(0, [0.0; 3])
            .is_ok_and(|normal| dot(normal, up) < 0.0)
        {
            body = Body::ruled(&far, &near, false).map_err(|e| failed(&e))?;
        }
        Ok(Made {
            add: vec![Shape::Body(body)],
            message: Some(Message::new("done.planarsrf_one")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_plane_faces_up_whichever_way_its_corner_is_dragged() {
        for corner in ["4,5", "-4,5", "4,-5", "-4,-5"] {
            let mut doc = Document::default();
            run(&mut doc, &["plane", "0,0", corner]);
            let body = doc.state().objects[0].shape.body().unwrap();
            let normal = body.face_normal_near(0, [0.0; 3]).unwrap();
            assert!(normal[2] > 0.99, "{corner}: {normal:?}");
        }
    }

    #[test]
    fn plane_center_takes_the_centre_and_a_corner() {
        let mut doc = Document::default();
        run(&mut doc, &["plane", "center", "0,0", "2,3"]);
        let body = doc.state().objects[0].shape.body().unwrap();
        assert!((body.area().unwrap() - 24.0).abs() < 1e-6);
    }

    #[test]
    fn plane_3point_takes_a_side_then_the_opposite_point() {
        let mut doc = Document::default();
        // a side from 0,0 to 4,0, then a point 5 away from it
        run(&mut doc, &["plane", "3point", "0,0", "4,0", "0,5"]);
        let body = doc.state().objects[0].shape.body().unwrap();
        assert!((body.area().unwrap() - 20.0).abs() < 1e-6);
        let normal = body.face_normal_near(0, [0.0; 3]).unwrap();
        assert!(normal[2] > 0.99, "{normal:?}");
    }

    #[test]
    fn plane_srfpt_and_extrudesrf() {
        let mut doc = Document::default();
        run(&mut doc, &["plane", "0,0", "4,5"]);
        let body = doc.state().objects[0].shape.body().unwrap().clone();
        assert!((body.area().unwrap() - 20.0).abs() < 1e-6);
        doc.select(&[doc.state().objects[0].id]);
        // Its preview shows the solid before the distance is given.
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extrudesrf");
        assert!(!processor.preview_bodies(&doc, None, "2").is_empty());
        processor.cancel(&mut doc);
        run(&mut doc, &["extrudesrf", "2"]);
        let solid = doc.state().objects[0].shape.body().unwrap();
        assert!((solid.volume().unwrap() - 40.0).abs() < 1e-3);
        let mut doc = Document::default();
        run(&mut doc, &["srfpt", "0,0", "4,0", "4,4", "0,4"]);
        assert!((doc.state().objects[0].shape.body().unwrap().area().unwrap() - 16.0).abs() < 1e-6);
    }
}
