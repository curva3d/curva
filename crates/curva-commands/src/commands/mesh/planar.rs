//! Rhino 8's `PlanarMesh`, as far as Curva matches it (the rule and its known differences are in
//! `curva_mesh`'s `mesh_planar.rs`): each closed polyline gives a mesh of its own on its layer, as
//! MeshPolyline does; a rectangle is filled with a quad grid and any other outline with triangles.
//! Other curves are left out, and so are closed outlines whose corners are not all in one plane.

use super::polyline::corners;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::Point;
use curva_mesh::Mesh;

/// The recipe.
#[derive(Default)]
pub struct PlanarMesh;

impl Recipe for PlanarMesh {
    const NAME: &'static str = "planarmesh";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.planarmesh.objects").curves()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let chosen = objects(cx, 0);
        let mut made = Made::default();
        let mut left_out: usize = 0;
        for object in &cx.doc.state().objects {
            if !chosen.contains(&object.id) {
                continue;
            }
            let Some(points) = object.curve().and_then(corners).filter(|p| is_flat(p)) else {
                left_out += 1;
                continue;
            };
            let mesh = Mesh::planar_from_polyline(&points)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            made.derived.push(Derived {
                shape: Shape::Mesh(mesh),
                from: object.id,
                history: None,
            });
        }
        if made.derived.is_empty() {
            return Err(if left_out == 0 {
                Message::new("error.planarmesh_none")
            } else {
                Message::with("error.planarmesh_left_out", vec![left_out.to_string()])
            });
        }
        let count = made.derived.len();
        made.message = Some(match (count, left_out) {
            (1, 0) => Message::new("done.planarmesh_one"),
            (n, 0) => Message::with("done.planarmesh", vec![n.to_string()]),
            (1, left) => Message::with("done.planarmesh_left_out_one", vec![left.to_string()]),
            (n, left) => Message::with(
                "done.planarmesh_left_out",
                vec![n.to_string(), left.to_string()],
            ),
        });
        Ok(made)
    }
}

/// Whether the corners of a closed outline all lie in one plane. Newell's normal gives the plane,
/// and a corner is in it when its distance from the plane is within rounding of the outline's size.
pub(super) fn is_flat(points: &[Point]) -> bool {
    let mut normal = [0.0_f64; 3];
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        normal[0] += (a[1] - b[1]) * (a[2] + b[2]);
        normal[1] += (a[2] - b[2]) * (a[0] + b[0]);
        normal[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let length = normal.iter().map(|c| c * c).sum::<f64>().sqrt();
    if length <= 0.0 {
        return true;
    }
    let first = points[0];
    let far = points
        .iter()
        .map(|p| {
            (0..3)
                .map(|i| (p[i] - first[i]).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .fold(0.0_f64, f64::max);
    points.iter().all(|p| {
        let off = (0..3).map(|i| (p[i] - first[i]) * normal[i]).sum::<f64>() / length;
        off.abs() <= 1e-9 * far
    })
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_kernel::{Curve, Point};

    fn rectangle(w: f64, h: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]]
    }

    /// The face counts of the meshes PlanarMesh makes from these curves, and how many were quads.
    fn made(curves: Vec<Curve>) -> Vec<(usize, usize)> {
        let mut doc = Document::default();
        let ids: Vec<u64> = curves.into_iter().map(|c| doc.add(c)).collect();
        doc.select(&ids);
        run(&mut doc, &["planarmesh"]);
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Mesh(m) => Some((
                    m.faces().count(),
                    m.faces().filter(|f| f.len() == 4).count(),
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_square_gives_a_quad_grid_of_four_cells_a_side() {
        let curve = Curve::polyline(rectangle(8.0, 8.0), true).unwrap();
        assert_eq!(made(vec![curve]), vec![(16, 16)]);
    }

    #[test]
    fn an_outline_that_is_not_a_rectangle_gives_triangles() {
        let l = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 2.0, 0.0],
            [2.0, 2.0, 0.0],
            [2.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ];
        let curve = Curve::polyline(l, true).unwrap();
        let counts = made(vec![curve]);
        assert_eq!(counts.len(), 1);
        assert_eq!(counts[0].1, 0, "no quads on an L");
    }

    #[test]
    fn open_polylines_and_circles_make_nothing() {
        let open = Curve::polyline(rectangle(2.0, 2.0), false).unwrap();
        let circle = Curve::circle([0.0; 3], 1.0).unwrap();
        assert!(made(vec![open, circle]).is_empty());
    }

    /// A closed outline is meshed, and the message says how many curves were left out and why.
    #[test]
    fn a_mix_makes_the_closed_outlines_and_says_how_many_were_left_out() {
        let mut doc = Document::default();
        let closed = doc.add(Curve::polyline(rectangle(2.0, 2.0), true).unwrap());
        let open = doc.add(Curve::polyline(rectangle(2.0, 2.0), false).unwrap());
        let circle = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.select(&[closed, open, circle]);
        let processor = run(&mut doc, &["planarmesh"]);
        let meshes = doc
            .state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Mesh(_)))
            .count();
        assert_eq!(meshes, 1);
        let last = processor.log().last().unwrap();
        assert!(last.contains("Made one mesh."), "{last}");
        assert!(last.contains("Left out 2 of the curves chosen"), "{last}");
    }

    /// The message says how many meshes were made, with the singular for one.
    #[test]
    fn the_message_says_how_many_meshes_were_made() {
        let mut doc = Document::default();
        let id = doc.add(Curve::polyline(rectangle(2.0, 2.0), true).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["planarmesh"]);
        let last = processor.log().last().unwrap();
        assert!(last.contains("Made one mesh."), "{last}");

        let mut doc = Document::default();
        let a = doc.add(Curve::polyline(rectangle(2.0, 2.0), true).unwrap());
        let b = doc.add(Curve::polyline(rectangle(3.0, 2.0), true).unwrap());
        doc.select(&[a, b]);
        let processor = run(&mut doc, &["planarmesh"]);
        let last = processor.log().last().unwrap();
        assert!(last.contains("Made 2 meshes."), "{last}");
    }

    /// When no outline is closed, nothing is made and the message says how many were left out.
    #[test]
    fn when_no_outline_is_closed_the_message_says_how_many_were_left_out() {
        let mut doc = Document::default();
        let open = doc.add(Curve::polyline(rectangle(2.0, 2.0), false).unwrap());
        let circle = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.select(&[open, circle]);
        let processor = run(&mut doc, &["planarmesh"]);
        assert!(
            doc.state()
                .objects
                .iter()
                .all(|o| !matches!(o.shape, Shape::Mesh(_)))
        );
        let last = processor.log().last().unwrap();
        assert!(
            last.contains("No mesh was made. Left out 2 of the curves chosen"),
            "{last}"
        );
    }

    /// A closed outline whose corners are not in one plane is left out, so no bent mesh is made.
    #[test]
    fn a_bent_outline_is_left_out() {
        let bent = Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [2.0, 2.0, 0.0],
                [0.0, 2.0, 1.0],
            ],
            true,
        )
        .unwrap();
        assert!(made(vec![bent]).is_empty());
    }

    /// PlanarMesh has no preview: it commits the moment its outlines are chosen, so there is no step
    /// at which a preview could show. Nothing is shown or changed while it asks for them.
    #[test]
    fn nothing_is_previewed_while_the_outlines_are_asked_for() {
        let mut doc = Document::default();
        let id = doc.add(Curve::polyline(rectangle(4.0, 2.0), true).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "planarmesh");
        assert!(processor.is_running());
        assert!(
            processor
                .preview(&doc, Some([2.0, 1.0, 0.0]), "")
                .is_empty()
        );
        assert_eq!(
            doc.state().objects.len(),
            1,
            "nothing changes while it asks"
        );
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(
            doc.state().objects.len(),
            2,
            "the mesh comes once the outline is chosen"
        );
    }
}
