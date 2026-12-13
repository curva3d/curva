//! Rhino 8's `Weld` (#847), on `curva-mesh`'s `weld_angle.rs`: points of the picked meshes at the
//! same place become one where the faces either side of an edge there turn by no more than the
//! angle, so they shade smoothly. As measured in Rhino 8 on 5 and 6 December 2026: the prompts are
//! "Select polygon meshes to weld" and "Angle tolerance<10>", with no options; the angle is
//! remembered; each mesh changes in place on its own, and nothing is said when done. A mesh with
//! nothing to join stays as it was. Rhino asks again after a typed angle, until Enter; Curva takes
//! the typed angle.

use super::check::meshes;
use crate::Message;
use crate::commands::arguments::number;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;

/// Rhino's `Weld`: joins meshes' points along their smooth edges.
#[derive(Default)]
pub struct Weld;

impl Recipe for Weld {
    const NAME: &'static str = "weld";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.weld.objects")];
        if !cx.values.is_empty() {
            steps.push(StepDef::number("prompt.weld.angle").remembered("Angle", 10.0));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.values.len() < 2 {
            return Ok(Made::default());
        }
        let angle = number(cx, 1)
            .or_else(|| cx.doc.remembered("weld.angle"))
            .unwrap_or(10.0);
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let mut made = Made::default();
        for (id, mesh) in found {
            let (welded, removed) = mesh
                .welded_by_angle(angle)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if removed > 0 {
                made.replace.push((id, Shape::Mesh(welded)));
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::Mesh;

    /// A box of 2 with every side on points of its own (24 points), selected, and its id.
    fn apart_box(doc: &mut Document) -> u64 {
        let corner = |k: u32| {
            let bit = |b: u32| if k & b != 0 { 2.0 } else { 0.0 };
            [bit(1), bit(2), bit(4)]
        };
        let sides = [
            [0, 2, 3, 1],
            [0, 1, 5, 4],
            [1, 3, 7, 5],
            [3, 2, 6, 7],
            [2, 0, 4, 6],
            [4, 5, 7, 6],
        ];
        let points: Vec<[f64; 3]> = sides.iter().flatten().map(|&k| corner(k)).collect();
        let faces: Vec<[u32; 4]> = (0..6u32).map(|f| [0, 1, 2, 3].map(|i| 4 * f + i)).collect();
        let id = doc.add_shape(Shape::Mesh(Mesh::new(points, &faces).unwrap()));
        doc.select(&[id]);
        id
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.mesh().unwrap()
    }

    #[test]
    fn a_box_apart_joins_in_place_above_its_folds() {
        // Its 90° folds stay apart at 10° (Rhino's first angle) and join from 91°.
        let mut doc = Document::default();
        let id = apart_box(&mut doc);
        run(&mut doc, &["weld", ""]);
        assert_eq!(mesh(&doc, id).vertex_count(), 24);
        run(&mut doc, &["weld", "91"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(mesh(&doc, id).vertex_count(), 8);
        assert_eq!(mesh(&doc, id).face_count(), 6);
    }

    #[test]
    fn the_angle_is_remembered() {
        let mut doc = Document::default();
        let id = apart_box(&mut doc);
        run(&mut doc, &["weld", "91"]);
        let other = apart_box(&mut doc);
        run(&mut doc, &["weld", ""]);
        assert_eq!(mesh(&doc, id).vertex_count(), 8);
        assert_eq!(mesh(&doc, other).vertex_count(), 8);
    }

    #[test]
    fn the_welded_mesh_is_previewed_while_the_angle_is_asked() {
        let mut doc = Document::default();
        let id = apart_box(&mut doc);
        let processor = run(&mut doc, &["weld"]);
        assert!(!processor.preview(&doc, None, "91").is_empty());
        assert_eq!(processor.preview_replaces(&doc, None, "91"), [id]);
    }

    #[test]
    fn objects_that_are_not_meshes_are_left_alone() {
        let mut doc = Document::default();
        let line = curva_kernel::Curve::line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
        let id = doc.add(line);
        doc.select(&[id]);
        run(&mut doc, &["weld", ""]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(doc.state().objects[0].shape.mesh().is_none());
    }
}
