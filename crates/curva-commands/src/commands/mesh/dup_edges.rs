//! Rhino 8's `DupMeshHoleBoundary` and `DupMeshEdge` (#847), on `curva-mesh`'s
//! `mesh_edge_runs.rs`: picked edges of meshes become polylines. Measured on 5 December 2026:
//! DupMeshHoleBoundary's curves go on the mesh's layer, DupMeshEdge's on the current one.

use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::{MeshPart, Shape};
use curva_kernel::{Curve, Point};
use curva_mesh::Mesh;

const BREAK_ANGLE: &str = "BreakAngle";

/// Each part picked on a mesh, with the mesh it is on and that mesh's id, in the order picked.
pub(super) fn picked_parts<'a>(cx: &'a Context<'_>) -> Vec<(u64, &'a Mesh, MeshPart)> {
    let Some(Value::MeshParts(parts)) = cx.values.first() else {
        return Vec::new();
    };
    let objects = &cx.doc.state().objects;
    parts
        .iter()
        .filter_map(|&(id, part)| {
            let object = objects.iter().find(|o| o.id == id)?;
            let Shape::Mesh(mesh) = &object.shape else {
                return None;
            };
            Some((id, mesh, part))
        })
        .collect()
}

/// Each picked edge of a mesh, with the mesh it is on and that mesh's id.
pub(super) fn picked_edges<'a>(cx: &'a Context<'_>) -> Vec<(u64, &'a Mesh, u32, u32)> {
    picked_parts(cx)
        .into_iter()
        .filter_map(|(id, mesh, part)| match part {
            MeshPart::Edge(a, b) => Some((id, mesh, a, b)),
            _ => None,
        })
        .collect()
}

/// The same run of points, whichever point it starts from and whichever way it goes.
fn same_loop(a: &[Point], b: &[Point]) -> bool {
    let mut a = a.to_vec();
    let mut b = b.to_vec();
    let key = |p: &Point| p.map(f64::to_bits);
    a.sort_by_key(key);
    b.sort_by_key(key);
    a == b
}

fn polyline(points: Vec<Point>, closed: bool) -> Result<Curve, Message> {
    Curve::polyline(points, closed)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))
}

/// Rhino's `DupMeshHoleBoundary`: a picked edge on an open border gives that whole border as a
/// closed polyline, on the mesh's layer.
#[derive(Default)]
pub struct DupMeshHoleBoundary;

impl Recipe for DupMeshHoleBoundary {
    const NAME: &'static str = "dupmeshholeboundary";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_parts("prompt.dupmeshholeboundary.edge").offering(&[])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut made = Made::default();
        let mut found: Vec<(u64, Vec<Point>)> = Vec::new();
        for (id, mesh, a, b) in picked_edges(cx) {
            let Some(border) = mesh.hole_boundary(a, b) else {
                continue;
            };
            // Two edges of one border copy it once.
            if found.iter().any(|(i, f)| *i == id && same_loop(f, &border)) {
                continue;
            }
            made.derived.push(Derived {
                shape: Shape::Curve(polyline(border.clone(), true)?),
                from: id,
                history: None,
            });
            found.push((id, border));
        }
        if made.derived.is_empty() {
            return Err(Message::new("error.dupmeshholeboundary_none"));
        }
        Ok(made)
    }
}

/// Rhino's `DupMeshEdge`: a picked naked or unwelded edge gives the run of such edges through it
/// as a polyline, broken at `BreakAngle`, on the current layer.
#[derive(Default)]
pub struct DupMeshEdge;

impl Recipe for DupMeshEdge {
    const NAME: &'static str = "dupmeshedge";
    // Rhino 8's option and its starting value, measured; its `All` is not here yet.
    const OPTIONS: &'static [OptionDef] = &[OptionDef::number(BREAK_ANGLE, 90.0)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::mesh_parts("prompt.dupmeshedge.edge").offering(&[BREAK_ANGLE])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let break_angle = cx.number(BREAK_ANGLE).to_radians();
        let mut made = Made::default();
        let mut found: Vec<Vec<Point>> = Vec::new();
        let mut welded = false;
        for (_, mesh, a, b) in picked_edges(cx) {
            let Some((run, closed)) = mesh.edge_run(a, b, break_angle) else {
                welded = true;
                continue;
            };
            if found.iter().any(|f| same_loop(f, &run)) {
                continue;
            }
            made.add.push(Shape::Curve(polyline(run.clone(), closed)?));
            found.push(run);
        }
        if made.add.is_empty() {
            let why = if welded {
                "error.dupmeshedge_welded"
            } else {
                "error.dupmeshedge_none"
            };
            return Err(Message::new(why));
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, MeshPart, Shape};
    use curva_kernel::Curve;
    use curva_mesh::{Frame, Mesh};

    /// A 3 × 3 plane of unit quads, and its id.
    fn plane(doc: &mut Document) -> u64 {
        doc.add_shape(Shape::Mesh(Mesh::mesh_plane(
            &Frame::world(),
            [3.0, 3.0],
            [3, 3],
        )))
    }

    fn curves(doc: &Document) -> Vec<Curve> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Curve(c) => Some(c.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_border_edge_copies_the_whole_border_closed() {
        let mut doc = Document::default();
        let id = plane(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(0, 1)), (id, MeshPart::edge(1, 2))]);
        run(&mut doc, &["dupmeshholeboundary", ""]);
        let made = curves(&doc);
        assert_eq!(made.len(), 1, "two edges of one border copy it once");
        let Curve::Polyline { points, closed } = &made[0] else {
            panic!("a polyline")
        };
        assert!(*closed);
        assert_eq!(points.len(), 12);
    }

    #[test]
    fn an_edge_copies_its_straight_run_and_a_welded_one_is_refused() {
        let mut doc = Document::default();
        let id = plane(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(0, 1))]);
        run(&mut doc, &["dupmeshedge", ""]);
        let made = curves(&doc);
        assert_eq!(made.len(), 1);
        let Curve::Polyline { points, closed } = &made[0] else {
            panic!("a polyline")
        };
        assert!(!*closed);
        assert_eq!(points.len(), 4);
        let mut doc = Document::default();
        let id = plane(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(1, 5))]);
        run(&mut doc, &["dupmeshedge", ""]);
        assert!(curves(&doc).is_empty());
    }
}
