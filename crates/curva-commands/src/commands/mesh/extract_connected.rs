//! Rhino 8's `ExtractConnectedMeshFaces` (#847), on `curva-mesh`'s `mesh_connected.rs`: from a
//! picked face, the faces reached across edges where the mesh bends less than `AngleBetween`
//! (or more, with `SelectFacesBy=GreaterThan`) are taken out into a mesh of their own on the
//! mesh's layer, or with `BorderOnly` their border is copied as closed polylines.
//!
//! Measured on 6 December 2026. Where Curva differs:
//! - Rhino spreads from the one face clicked, ignoring faces picked before the command and later
//!   clicks; Curva spreads from every face picked, before the command or during it, and asks for
//!   Enter, as ExtractMeshFaces does. Rhino says "Selected N faces" before that Enter; Curva
//!   does not.
//! - Rhino 8 takes the faces out even with `MakeCopy=Yes`; Curva copies them and leaves the mesh
//!   whole, as Rhino's help says the option does.
//! - Rhino joins the border into curves; on meshes numbered backwards its loops run the other way
//!   round, which Curva's do not.
//!
//! As in Rhino, nothing happens and nothing is said when the faces reached are the whole mesh,
//! though `BorderOnly` still copies the border; the border curves are not announced either. The
//! curves going on the mesh's layer was not measured.

use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::{MeshPart, Shape};
use curva_kernel::Curve;
use std::collections::BTreeMap;

const ANGLE: &str = "AngleBetween";
const SELECT_BY: &str = "SelectFacesBy";
const GREATER: &str = "GreaterThan";
const BORDER_ONLY: &str = "BorderOnly";
const MAKE_COPY: &str = "MakeCopy";

/// Rhino's `ExtractConnectedMeshFaces`: the faces connected to a picked face across gentle (or
/// sharp) bends, taken out into a mesh of their own, or their border copied.
#[derive(Default)]
pub struct ExtractConnectedMeshFaces;

impl Recipe for ExtractConnectedMeshFaces {
    const NAME: &'static str = "extractconnectedmeshfaces";
    // Rhino 8's options and their starting values, measured.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(ANGLE, 0.0),
        OptionDef::flip(SELECT_BY, "LessThan", GREATER),
        OptionDef::toggle(BORDER_ONLY, false),
        OptionDef::toggle(MAKE_COPY, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let step = StepDef::mesh_faces("prompt.extractconnectedmeshfaces.face");
        // With BorderOnly, Rhino leaves MakeCopy off the prompt.
        if cx.toggle(BORDER_ONLY) {
            vec![step.offering(&[ANGLE, SELECT_BY, BORDER_ONLY])]
        } else {
            vec![step]
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut seeds: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
        if let Some(Value::MeshParts(parts)) = cx.values.first() {
            for &(id, part) in parts {
                if let MeshPart::Face(f) = part {
                    seeds.entry(id).or_default().push(f as usize);
                }
            }
        }
        if seeds.is_empty() {
            return Err(Message::new("error.extractconnectedmeshfaces_none"));
        }
        let (degrees, greater) = (cx.number(ANGLE), cx.name(SELECT_BY) == GREATER);
        let (border_only, copy) = (cx.toggle(BORDER_ONLY), cx.toggle(MAKE_COPY));
        let mut made = Made::default();
        let mut taken = 0;
        for (id, seeds) in seeds {
            let Some(mesh) = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.mesh())
            else {
                continue;
            };
            let faces = mesh.connected_faces(&seeds, degrees, greater);
            if border_only {
                for (points, closed) in mesh.face_set_border(&faces) {
                    let curve = Curve::polyline(points, closed)
                        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
                    made.derived.push(Derived {
                        shape: Shape::Curve(curve),
                        from: id,
                        history: None,
                    });
                }
                continue;
            }
            // Rhino does nothing when every face is reached; a face no longer there reaches none.
            if faces.is_empty() || faces.len() == mesh.face_count() {
                continue;
            }
            let (part, rest) = mesh.split_off_connected(&faces);
            taken += faces.len();
            made.derived.push(Derived {
                shape: Shape::Mesh(part),
                from: id,
                history: None,
            });
            if !copy {
                made.replace.push((id, Shape::Mesh(rest)));
            }
        }
        made.message = match taken {
            0 => None,
            1 => Some(Message::new("done.extractconnectedmeshfaces_one")),
            n => Some(Message::with(
                "done.extractconnectedmeshfaces",
                vec![n.to_string()],
            )),
        };
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, MeshPart, Shape};
    use curva_kernel::Curve;
    use curva_mesh::Mesh;

    /// Quads along a profile in the x-z plane, one unit across in y: face k joins profile points
    /// k and k + 1.
    fn strip(profile: &[[f64; 2]]) -> Mesh {
        let points = profile
            .iter()
            .flat_map(|&[x, z]| [[x, 0.0, z], [x, 1.0, z]])
            .collect();
        let faces: Vec<Vec<u32>> = (0..u32::try_from(profile.len()).unwrap() - 1)
            .map(|k| vec![2 * k, 2 * k + 2, 2 * k + 3, 2 * k + 1])
            .collect();
        Mesh::new(points, &faces).unwrap()
    }

    /// Flat, flat, straight up, flat and flat.
    fn steps() -> Mesh {
        strip(&[
            [0.0, 0.0],
            [1.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
            [3.0, 1.0],
            [4.0, 1.0],
        ])
    }

    /// A document holding `mesh` with its faces numbered `faces` picked, and the mesh's id.
    fn picked(mesh: Mesh, faces: &[u32]) -> (Document, u64) {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(mesh));
        let parts: Vec<(u64, MeshPart)> = faces.iter().map(|&f| (id, MeshPart::Face(f))).collect();
        doc.select_mesh_parts(&parts);
        (doc, id)
    }

    fn face_counts(doc: &Document) -> Vec<usize> {
        let meshes = doc.state().objects.iter().filter_map(|o| o.shape.mesh());
        meshes.map(Mesh::face_count).collect()
    }

    fn said(processor: &crate::Processor, words: &str) -> bool {
        processor.log().iter().any(|l| l.contains(words))
    }

    #[test]
    fn the_faces_across_gentle_bends_come_out_on_their_own() {
        let (mut doc, _) = picked(steps(), &[0]);
        let typed = ["extractconnectedmeshfaces", "AngleBetween", "45", ""];
        let processor = run(&mut doc, &typed);
        // The two flats before the riser; the riser bends 90 degrees.
        assert_eq!(face_counts(&doc), [3, 2]);
        assert!(said(&processor, "Extracted 2 faces."));
    }

    #[test]
    fn greater_than_follows_the_sharp_bends_and_one_face_is_said_so() {
        let typed = [
            "extractconnectedmeshfaces",
            "SelectFacesBy",
            "AngleBetween",
            "45",
            "",
        ];
        let (mut doc, _) = picked(steps(), &[1]);
        run(&mut doc, &typed);
        // Up the riser and onto the flat after it.
        assert_eq!(face_counts(&doc), [2, 3]);
        let (mut doc, _) = picked(steps(), &[0]);
        let processor = run(&mut doc, &typed);
        // The first flat meets nothing sharper than 45 degrees.
        assert_eq!(face_counts(&doc), [4, 1]);
        assert!(said(&processor, "Extracted 1 face."));
    }

    #[test]
    fn every_face_reached_changes_nothing_and_says_nothing() {
        // Rhino 8's starting angle, 0, reaches every connected face.
        let (mut doc, _) = picked(steps(), &[0]);
        let processor = run(&mut doc, &["extractconnectedmeshfaces", ""]);
        assert_eq!(face_counts(&doc), [5]);
        assert!(!said(&processor, "Extracted"));
    }

    #[test]
    fn make_copy_leaves_the_mesh_whole() {
        let (mut doc, _) = picked(steps(), &[0]);
        let typed = [
            "extractconnectedmeshfaces",
            "AngleBetween",
            "45",
            "MakeCopy",
            "",
        ];
        run(&mut doc, &typed);
        assert_eq!(face_counts(&doc), [5, 2]);
    }

    #[test]
    fn border_only_copies_the_border_and_leaves_the_mesh() {
        let (mut doc, id) = picked(steps(), &[2]);
        let typed = ["extractconnectedmeshfaces", "BorderOnly", ""];
        let processor = run(&mut doc, &typed);
        assert_eq!(face_counts(&doc), [5]);
        let curves: Vec<&Curve> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Curve(c) => Some(c),
                _ => None,
            })
            .collect();
        let Some(Curve::Polyline { points, closed }) = curves.first() else {
            panic!("a polyline: {curves:?}")
        };
        // The whole strip's border, from its point furthest along x then y, the faces' way.
        assert!(*closed && curves.len() == 1);
        assert_eq!(points.len(), 12);
        assert_eq!(points[..2], [[4.0, 1.0, 1.0], [3.0, 1.0, 1.0]]);
        assert!(!said(&processor, "Extracted"));
        let mesh = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        assert!(mesh.shape.mesh().is_some());
    }
}
