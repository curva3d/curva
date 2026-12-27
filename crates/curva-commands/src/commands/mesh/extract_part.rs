//! `ExtractMeshPart`: the part of a mesh that holds each picked face is taken out into a mesh of
//! its own. A part runs from the picked face out to naked or unwelded edges; the rule is in
//! `curva-mesh` (`mesh_extract_part.rs`).
//!
//! Rhino 8 asks "Select faces or change option, press Enter to accept" and offers `BorderOnly`,
//! `MakeCopy`, `ExtractWholeDisjointParts` and `JoinOutput`, all No (read on screen on
//! 14 December 2026). `BorderOnly` is here: it gives the border curves and leaves the mesh alone.
//! `ExtractWholeDisjointParts` is not here: what it gives has not been measured.

use super::extract_edges::border_shapes;
use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::{MeshPart, Shape};
use curva_mesh::Mesh;
use std::collections::BTreeMap;

/// Yes leaves the original mesh whole.
const MAKE_COPY: &str = "MakeCopy";
/// Yes puts the parts taken from one command into one mesh.
const JOIN_OUTPUT: &str = "JoinOutput";
/// `BorderOnly`: Yes gives the border curves of the parts and leaves each mesh alone.
const BORDER_ONLY: &str = "BorderOnly";

/// `ExtractMeshPart`: the parts that hold the picked faces, taken out of their meshes.
#[derive(Default)]
pub struct ExtractMeshPart;

impl Recipe for ExtractMeshPart {
    const NAME: &'static str = "extractmeshpart";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(MAKE_COPY, false),
        OptionDef::toggle(JOIN_OUTPUT, false),
        OptionDef::toggle(BORDER_ONLY, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_faces("prompt.extractmeshpart.faces")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut made = Made::default();
        let mut taken: Vec<(u64, Mesh)> = Vec::new();
        let mut faces = 0;
        for (id, seeds) in picked(cx) {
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
            let parts = parts_of(mesh, &seeds);
            let chosen: Vec<usize> = parts.concat();
            for part in &parts {
                let (out, _) = mesh.split_off(part);
                faces += out.face_count();
                if cx.toggle(BORDER_ONLY) {
                    made.add.extend(border_shapes(&out));
                } else {
                    taken.push((id, out));
                }
            }
            if chosen.is_empty() || cx.toggle(MAKE_COPY) || cx.toggle(BORDER_ONLY) {
                continue;
            }
            let (_, rest) = mesh.split_off(&chosen);
            if rest.face_count() == 0 {
                made.remove.push(id);
            } else {
                made.replace.push((id, Shape::Mesh(rest)));
            }
        }
        if faces == 0 {
            return Err(Message::new("error.extractmeshfaces_none"));
        }
        if !cx.toggle(BORDER_ONLY) {
            made.derived = outputs(taken, cx.toggle(JOIN_OUTPUT))?;
        }
        if cx.toggle(BORDER_ONLY) {
            if made.add.is_empty() {
                return Err(Message::new("error.extractmeshborder_none"));
            }
            made.message = Some(Message::with(
                "done.borderofmeshfacesbyarea",
                vec![faces.to_string()],
            ));
            return Ok(made);
        }
        made.message = Some(Message::with(
            "done.extractmeshfaces",
            vec![faces.to_string()],
        ));
        Ok(made)
    }
}

/// The picked faces by object.
fn picked(cx: &Context<'_>) -> BTreeMap<u64, Vec<usize>> {
    let mut picked: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    if let Some(Value::MeshParts(parts)) = cx.values.first() {
        for &(id, part) in parts {
            if let MeshPart::Face(f) = part {
                picked.entry(id).or_default().push(f as usize);
            }
        }
    }
    picked
}

/// The part that holds each of `seeds`, each part once, as lists of faces.
fn parts_of(mesh: &Mesh, seeds: &[usize]) -> Vec<Vec<usize>> {
    let mut parts: Vec<Vec<usize>> = Vec::new();
    for &seed in seeds {
        if !parts.iter().any(|part| part.contains(&seed)) {
            let part = mesh.part_faces(seed);
            if !part.is_empty() {
                parts.push(part);
            }
        }
    }
    parts
}

/// One new object for each part, or one for all of them with `join`, on the source's layer.
fn outputs(taken: Vec<(u64, Mesh)>, join: bool) -> Result<Vec<Derived>, Message> {
    let derived = |from, mesh| Derived {
        shape: Shape::Mesh(mesh),
        from,
        history: None,
    };
    if !join {
        return Ok(taken
            .into_iter()
            .map(|(from, mesh)| derived(from, mesh))
            .collect());
    }
    let Some(&(from, _)) = taken.first() else {
        return Ok(Vec::new());
    };
    let meshes: Vec<&Mesh> = taken.iter().map(|(_, mesh)| mesh).collect();
    let joined = Mesh::joined(&meshes).map_err(|_| Message::new("error.extractmeshfaces_none"))?;
    Ok(vec![derived(from, joined)])
}

#[cfg(test)]
mod tests {
    use super::super::extract_edges::border_shapes;
    use super::parts_of;
    use curva_mesh::{Frame, Mesh};

    /// Two triangles sharing an edge, and a third on its own.
    fn mesh() -> Mesh {
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [5.0, 0.0, 0.0],
            [6.0, 0.0, 0.0],
            [5.0, 1.0, 0.0],
        ];
        let faces: [Vec<u32>; 3] = [vec![0, 1, 2], vec![0, 2, 3], vec![4, 5, 6]];
        Mesh::new(points, &faces[..]).unwrap()
    }

    #[test]
    fn two_picks_in_one_part_take_it_once() {
        assert_eq!(parts_of(&mesh(), &[0, 1]), vec![vec![0, 1]]);
    }

    #[test]
    fn a_closed_box_with_every_face_picked_has_no_border_to_draw() {
        // Every face of a closed box is picked, so no naked edge is left: BorderOnly has nothing to
        // draw, and the command must say so rather than report faces made.
        let whole = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        assert!(border_shapes(&whole).is_empty());
    }

    #[test]
    fn picks_in_two_parts_take_both() {
        assert_eq!(parts_of(&mesh(), &[2, 0]), vec![vec![2], vec![0, 1]]);
    }
}
