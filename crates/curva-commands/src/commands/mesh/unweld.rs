//! Rhino 8's `Unweld` (#847), on `curva-mesh`'s `mesh_unweld_angle.rs`: the picked meshes come
//! apart along the edges where their faces fold by more than the angle, each side on points of
//! its own, so they shade with hard edges there. As measured in Rhino 8 on 5 December 2026: the
//! prompts are "Select polygon meshes to unweld ( ModifyNormals=Yes )" and "Angle tolerance<10>
//! ( ModifyNormals=Yes )"; the angle and ModifyNormals are remembered; each mesh changes in place,
//! and nothing is said when done. Rhino asks again after a typed angle, until Enter; Curva takes
//! the typed angle.

use super::check::meshes;
use crate::Message;
use crate::commands::arguments::number;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

const MODIFY_NORMALS: &str = "ModifyNormals";

/// Rhino's `Unweld`: unwelds meshes along their folds.
#[derive(Default)]
pub struct Unweld;

impl Recipe for Unweld {
    const NAME: &'static str = "unweld";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(MODIFY_NORMALS, true)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.unweld.objects")];
        if !cx.values.is_empty() {
            steps.push(StepDef::number("prompt.unweld.angle").remembered("Angle", 10.0));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.values.len() < 2 {
            return Ok(Made::default());
        }
        let angle = number(cx, 1)
            .or_else(|| cx.doc.remembered("unweld.angle"))
            .unwrap_or(10.0);
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let mut made = Made::default();
        for (id, mesh) in found {
            let unwelded = mesh
                .unwelded_by_angle(angle, cx.toggle(MODIFY_NORMALS))
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if unwelded != *mesh {
                made.replace.push((id, Shape::Mesh(unwelded)));
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::{Attribute, Mesh};

    const S: f64 = 0.577_350_269_189_625_8;

    /// A welded box of 2 (8 points), with each corner's normal, selected, and its id.
    fn welded_box(doc: &mut Document) -> u64 {
        let points: Vec<[f64; 3]> = (0..8)
            .map(|k| {
                let bit = |b: u32| if k & b != 0 { 2.0 } else { 0.0 };
                [bit(1), bit(2), bit(4)]
            })
            .collect();
        let normals = points
            .iter()
            .map(|p| p.map(|c| if c > 0.0 { S } else { -S }));
        let sides = [
            [0, 2, 3, 1],
            [0, 1, 5, 4],
            [1, 3, 7, 5],
            [3, 2, 6, 7],
            [2, 0, 4, 6],
            [4, 5, 7, 6],
        ];
        let mesh = Mesh::new(points.clone(), &sides)
            .unwrap()
            .with_normals(Attribute::PerVertex(normals.collect()))
            .unwrap();
        let id = doc.add_shape(Shape::Mesh(mesh));
        doc.select(&[id]);
        id
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.mesh().unwrap()
    }

    #[test]
    fn a_welded_box_comes_apart_in_place_as_in_rhino() {
        // Each corner's three sides get a point each: 8 points become 24, faces as they were.
        let mut doc = Document::default();
        let id = welded_box(&mut doc);
        run(&mut doc, &["unweld", ""]);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(mesh(&doc, id).vertex_count(), 24);
        assert_eq!(mesh(&doc, id).face_count(), 6);
        // With ModifyNormals (Yes at first) each point has its side's normal.
        let Attribute::PerVertex(normals) = mesh(&doc, id).normals() else {
            panic!("normals per vertex")
        };
        assert!(
            normals
                .iter()
                .all(|n| n.iter().filter(|c| c.abs() == 1.0).count() == 1)
        );
    }

    #[test]
    fn the_angle_and_modify_normals_are_remembered() {
        // Above the box's 90° folds nothing comes apart, and Enter gives the angle again.
        let mut doc = Document::default();
        let id = welded_box(&mut doc);
        run(&mut doc, &["unweld", "100"]);
        assert_eq!(mesh(&doc, id).vertex_count(), 8);
        doc.select(&[id]);
        run(&mut doc, &["unweld", ""]);
        assert_eq!(mesh(&doc, id).vertex_count(), 8);
        // Without ModifyNormals each new point keeps its corner's normal.
        doc.select(&[id]);
        run(&mut doc, &["unweld", "ModifyNormals", "10"]);
        assert_eq!(mesh(&doc, id).vertex_count(), 24);
        let Attribute::PerVertex(normals) = mesh(&doc, id).normals() else {
            panic!("normals per vertex")
        };
        assert!(
            normals
                .iter()
                .all(|n| n.iter().all(|c| (c.abs() - S).abs() < 1e-12))
        );
    }

    #[test]
    fn the_unwelded_mesh_is_previewed_while_the_angle_is_asked() {
        let mut doc = Document::default();
        let id = welded_box(&mut doc);
        let processor = run(&mut doc, &["unweld"]);
        assert!(!processor.preview(&doc, None, "10").is_empty());
        assert_eq!(processor.preview_replaces(&doc, None, "10"), [id]);
    }

    #[test]
    fn objects_that_are_not_meshes_are_left_alone() {
        let mut doc = Document::default();
        let line = curva_kernel::Curve::line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
        let id = doc.add(line);
        doc.select(&[id]);
        run(&mut doc, &["unweld", ""]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(doc.state().objects[0].shape.mesh().is_none());
    }
}
