//! Rhino 8's `MeshIntersect` (#847), on `curva-mesh`'s `mesh_intersect.rs`: polylines where the
//! chosen meshes cross, on the current layer, the meshes kept. Measured on 6 and 7 December 2026:
//!
//! - At least two objects, as Rhino asks again on Enter with one. Surfaces, solids and SubDs are
//!   meshed first, kept in memory only, as Rhino's prompt says.
//! - `Tolerance`: Auto, Rhino's first choice, takes points 1e-7 apart as one, and faces as near as
//!   that to one plane as lying in it: Rhino 8 took sheets 1e-8 apart as lying in one plane and
//!   sheets 1e-6 apart not. Document uses the model's tolerance; Zero none.
//! - `CoplanarFaces`: Polylines, the first choice, outlines where faces of two meshes overlap in
//!   one plane; Drop leaves them out; Mesh makes a mesh of the overlap, as Rhino's help says.
//! - "A total of N intersections were computed.", N being the polylines made, even when 1.
//!
//! Where Curva differs: Rhino 8 made no mesh with `CoplanarFaces=Mesh`. Rhino meshes surfaces,
//! solids and SubDs with its own settings; Curva with the settings meshing last used (the `Mesh`
//! command's). Rhino warns that meshes with unwelded edges need a cleanup step; Curva joins their
//! points within the tolerance without a word. The polylines start and run in a set order where
//! Rhino's follow none found (see `mesh_intersect.rs`).

use super::meshing::{mesh_objects, remembered_settings};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::Curve;
use curva_mesh::{CoplanarFaces, intersect_meshes};

const TOLERANCE: &str = "Tolerance";
const COPLANAR_FACES: &str = "CoplanarFaces";
/// `Tolerance`'s choices, as Rhino 8 lists them.
const TOLERANCES: [&str; 3] = ["Auto", "Document", "Zero"];
/// `CoplanarFaces`' choices, as Rhino 8 lists them.
const COPLANAR_CHOICES: [&str; 3] = ["Drop", "Mesh", "Polylines"];
/// `Tolerance=Auto`'s distance: Rhino 8 says it merges features to 1e-7 units.
const AUTO: f64 = 1e-7;

/// Rhino's `MeshIntersect`: polylines where meshes cross.
#[derive(Default)]
pub struct MeshIntersect;

impl Recipe for MeshIntersect {
    const NAME: &'static str = "meshintersect";
    // Rhino 8's options and their first choices, measured.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(TOLERANCE, "Auto"),
        OptionDef::name(COPLANAR_FACES, "Polylines"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let choices: &[&str] = match option {
            TOLERANCE => &TOLERANCES,
            COPLANAR_FACES => &COPLANAR_CHOICES,
            _ => return None,
        };
        Some(choices.iter().map(|&c| c.to_owned()).collect())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.meshintersect.objects").at_least(2)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ids = objects(cx, 0);
        let (meshes, _) = mesh_objects(cx.doc, ids, &remembered_settings(cx.doc));
        if meshes.len() < 2 {
            return Err(Message::new("error.meshintersect_two"));
        }
        let meshes: Vec<_> = meshes.into_iter().map(|(_, _, mesh)| mesh).collect();
        let tolerance = match cx.name(TOLERANCE).as_str() {
            "Document" => cx.doc.state().unit.tolerance(),
            "Zero" => 0.0,
            _ => AUTO,
        };
        let coplanar = match cx.name(COPLANAR_FACES).as_str() {
            "Drop" => CoplanarFaces::Drop,
            "Mesh" => CoplanarFaces::Mesh,
            _ => CoplanarFaces::Polylines,
        };
        let found = intersect_meshes(&meshes, tolerance, coplanar);
        let mut made = Made::default();
        for (points, closed) in &found.curves {
            let curve = Curve::polyline(points.clone(), *closed)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            made.add.push(Shape::Curve(curve));
        }
        made.add.extend(found.overlaps.into_iter().map(Shape::Mesh));
        made.message = Some(Message::with(
            "done.meshintersect",
            vec![found.curves.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::{Document, Shape};
    use curva_kernel::{Body, Curve};
    use curva_mesh::{Frame, Mesh};

    /// A mesh box of side `size` with its lowest corner at `at`.
    fn cube(at: [f64; 3], size: f64) -> Mesh {
        let mut frame = Frame::world();
        frame.origin = at;
        Mesh::mesh_box(&frame, [size; 3], [1, 1, 1])
    }

    /// A flat sheet of one quad from `low` to `high` at height `z`, facing up.
    fn sheet(low: [f64; 2], high: [f64; 2], z: f64) -> Mesh {
        let points = vec![
            [low[0], low[1], z],
            [high[0], low[1], z],
            [high[0], high[1], z],
            [low[0], high[1], z],
        ];
        Mesh::new(points, &[[0, 1, 2, 3]]).unwrap()
    }

    /// MeshIntersect on these shapes: `options` typed first, then every shape chosen and Enter.
    /// The model, what was said, and whether the command still asks.
    fn intersect(shapes: Vec<Shape>, options: &[&str]) -> (Document, Vec<String>, bool) {
        let mut doc = Document::default();
        let ids: Vec<u64> = shapes.into_iter().map(|s| doc.add_shape(s)).collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "meshintersect");
        for option in options {
            processor.submit(&mut doc, option);
        }
        doc.select(&ids);
        processor.submit(&mut doc, "");
        let asking = processor.is_running();
        (doc, processor.log().to_vec(), asking)
    }

    fn curves(doc: &Document) -> Vec<(Vec<[f64; 3]>, bool)> {
        let shapes = doc.state().objects.iter().map(|o| &o.shape);
        shapes
            .filter_map(|s| match s {
                Shape::Curve(Curve::Polyline { points, closed }) => Some((points.clone(), *closed)),
                _ => None,
            })
            .collect()
    }

    fn meshes(doc: &Document) -> usize {
        let objects = doc.state().objects.iter();
        objects.filter(|o| o.shape.mesh().is_some()).count()
    }

    fn said(log: &[String], words: &str) -> bool {
        log.iter().any(|line| line.contains(words))
    }

    #[test]
    fn two_boxes_give_rhinos_loop_on_the_current_layer() {
        let mut doc = Document::default();
        let current = doc.current_layer();
        let elsewhere = doc.add_layer("MeshesHere".to_owned());
        doc.set_current_layer(elsewhere);
        let a = doc.add_shape(Shape::Mesh(cube([0.0; 3], 2.0)));
        let b = doc.add_shape(Shape::Mesh(cube([1.0; 3], 2.0)));
        doc.set_current_layer(current);
        doc.select(&[a, b]);
        let processor = crate::commands::run(&mut doc, &["meshintersect"]);
        let loop_ = vec![
            [2.0, 2.0, 1.0],
            [1.0, 2.0, 1.0],
            [1.0, 2.0, 2.0],
            [1.0, 1.0, 2.0],
            [2.0, 1.0, 2.0],
            [2.0, 1.0, 1.0],
        ];
        assert_eq!(curves(&doc), vec![(loop_, true)]);
        let curve = doc
            .state()
            .objects
            .iter()
            .find(|o| o.shape.mesh().is_none());
        assert_eq!(curve.map(|o| o.layer), Some(current));
        assert_eq!(meshes(&doc), 2);
        let log = processor.log();
        assert!(
            said(log, "A total of 1 intersections were computed."),
            "{log:?}"
        );
    }

    #[test]
    fn coplanar_faces_are_outlined_left_out_or_made_a_mesh() {
        let overlapping = || {
            vec![
                Shape::Mesh(sheet([0.0, 0.0], [2.0, 2.0], 0.0)),
                Shape::Mesh(sheet([1.0, 1.0], [3.0, 3.0], 0.0)),
            ]
        };
        let (doc, log, _) = intersect(overlapping(), &[]);
        let square = vec![
            [2.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
        ];
        assert_eq!(curves(&doc), vec![(square, true)]);
        assert!(said(&log, "A total of 1 intersections were computed."));
        let (doc, log, _) = intersect(overlapping(), &["CoplanarFaces", "Drop"]);
        assert!(curves(&doc).is_empty() && meshes(&doc) == 2);
        assert!(said(&log, "A total of 0 intersections were computed."));
        let (doc, _, _) = intersect(overlapping(), &["CoplanarFaces", "Mesh"]);
        assert!(curves(&doc).is_empty());
        assert_eq!(meshes(&doc), 3);
    }

    #[test]
    fn tolerance_document_takes_the_models_tolerance() {
        // A new model's tolerance is 0.01 mm: sheets 0.001 apart lie in one plane at Document,
        // and not at Auto.
        let near = || {
            vec![
                Shape::Mesh(sheet([0.0, 0.0], [2.0, 2.0], 0.0)),
                Shape::Mesh(sheet([1.0, 1.0], [3.0, 3.0], 0.001)),
            ]
        };
        let (doc, _, _) = intersect(near(), &["Tolerance", "Document"]);
        assert_eq!(curves(&doc).len(), 1);
        let (doc, log, _) = intersect(near(), &[]);
        assert!(curves(&doc).is_empty());
        assert!(said(&log, "A total of 0 intersections were computed."));
    }

    #[test]
    fn two_meshes_are_needed_and_solids_are_meshed_first() {
        // One object: Enter asks again, as Rhino does.
        let (_, _, asking) = intersect(vec![Shape::Mesh(cube([0.0; 3], 1.0))], &[]);
        assert!(asking);
        // A mesh and a curve: there is no second mesh.
        let line = Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap();
        let shapes = vec![Shape::Mesh(cube([0.0; 3], 1.0)), Shape::Curve(line)];
        let (doc, log, _) = intersect(shapes, &[]);
        assert!(
            said(&log, "MeshIntersect needs two or more meshes"),
            "{log:?}"
        );
        assert_eq!(doc.state().objects.len(), 2, "nothing made");
        // A solid box and a sheet through its middle: a closed polyline round the box.
        let solid = Body::cuboid([0.0; 3], [1.0; 3]).unwrap();
        let shapes = vec![
            Shape::Body(solid),
            Shape::Mesh(sheet([-1.0, -1.0], [2.0, 2.0], 0.5)),
        ];
        let (doc, _, _) = intersect(shapes, &[]);
        let found = curves(&doc);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1 && found[0].0.iter().all(|p| (p[2] - 0.5).abs() < 1e-9));
    }
}
