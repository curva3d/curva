//! `CutPlane`, as Rhino 8 describes it: planar surfaces through the selected objects, each
//! along a line drawn in the construction plane, perpendicular to it. It cuts nothing.
//!
//! Size is not confirmed against Rhino: the surface covers the selected objects' extent along
//! the line and up the construction plane's normal, with no margin. The PC checks it (#846).

use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Body, Curve, Point, cross, dot, sub, unit};

/// The recipe.
#[derive(Default)]
pub struct CutPlane;

/// The line's direction in the construction plane, and the plane's up direction.
fn frame(cx: &Context<'_>, start: Point, end: Point) -> Option<(Point, Point)> {
    let [x, y] = cx.plane();
    let up = unit(cross(x, y))?;
    let along = sub(end, start);
    // Only the part of the line lying in the construction plane sets the direction.
    let flat = sub(along, up.map(|v| v * dot(along, up)));
    Some((unit(flat)?, up))
}

impl Recipe for CutPlane {
    const NAME: &'static str = "cutplane";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.cutplane.objects").offering(&[])];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.cutplane.start"));
        }
        if cx.values.len() >= 2 {
            steps.push(StepDef::point("prompt.cutplane.end"));
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if let (Some(start), Some(end)) = (point(cx, 1), point(cx, 2))
            && frame(cx, start, end).is_none()
        {
            return Err(Message::new("error.cutplane_line"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(start), Some(end)) = (point(cx, 1), point(cx, 2)) else {
            return Ok(Made::default());
        };
        let Some((along, up)) = frame(cx, start, end) else {
            return Err(Message::new("error.cutplane_line"));
        };
        // The extent of the selected objects, in the plane's own axes from the line's start.
        let mut corners = Vec::new();
        for object in &cx.doc.state().objects {
            if !objects(cx, 0).contains(&object.id) {
                continue;
            }
            if let Some((lo, hi)) = object.shape.bounds() {
                for c in [0, 1, 2, 3, 4, 5, 6, 7] {
                    let pick = |axis: usize, bound: &Point| {
                        if c >> axis & 1 == 1 {
                            hi[axis]
                        } else {
                            bound[axis]
                        }
                    };
                    corners.push([pick(0, &lo), pick(1, &lo), pick(2, &lo)]);
                }
            }
        }
        if corners.is_empty() {
            return Ok(Made::default());
        }
        let (mut s0, mut s1, mut t0, mut t1) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for c in &corners {
            let rel = sub(*c, start);
            let (s, t) = (dot(rel, along), dot(rel, up));
            s0 = s0.min(s);
            s1 = s1.max(s);
            t0 = t0.min(t);
            t1 = t1.max(t);
        }
        let at = |s: f64, t: f64| -> Point {
            [
                start[0] + along[0] * s + up[0] * t,
                start[1] + along[1] * s + up[1] * t,
                start[2] + along[2] * s + up[2] * t,
            ]
        };
        let outline = vec![at(s0, t0), at(s1, t0), at(s1, t1), at(s0, t1)];
        let rectangle = Curve::polyline(outline, true).map_err(|e| failed(&e))?;
        // Objects lying flat in the construction plane leave no height for a plane to cover.
        if t1 - t0 <= 1e-9 || s1 - s0 <= 1e-9 {
            return Ok(Made {
                guides: vec![rectangle],
                message: Some(Message::new("error.cutplane_empty")),
                ..Made::default()
            });
        }
        let sheet = Body::planar(std::slice::from_ref(&rectangle)).map_err(|e| failed(&e))?;
        Ok(Made {
            add: vec![Shape::Body(sheet)],
            // The outline shows while the plane is drawn, as its edges do in Rhino.
            guides: vec![rectangle],
            message: Some(Message::new("done.cutplane")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Body;

    #[test]
    fn a_cutting_plane_covers_the_selected_box_along_the_line() {
        // Rhino 8's CutPlane: a box 0 to 1 cut by a line along x at y=0.5 gives the sheet in
        // the plane y=0.5, covering x 0 to 1 and z 0 to 1 (the box's extent).
        let mut doc = Document::default();
        let box_id = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.select(&[box_id]);
        run(&mut doc, &["cutplane", "0,0.5,0", "1,0.5,0"]);
        let sheet = doc.state().objects.last().unwrap().shape.body().unwrap();
        let (lo, hi) = sheet.bounds().unwrap();
        assert!(
            (lo[1] - 0.5).abs() < 1e-9 && (hi[1] - 0.5).abs() < 1e-9,
            "{lo:?} {hi:?}"
        );
        assert!((hi[0] - lo[0] - 1.0).abs() < 1e-9 && (hi[2] - lo[2] - 1.0).abs() < 1e-9);
        assert!((sheet.area().unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_line_along_the_normal_makes_nothing() {
        let mut doc = Document::default();
        let box_id = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.select(&[box_id]);
        run(&mut doc, &["cutplane", "0.5,0.5,0", "0.5,0.5,1"]);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
