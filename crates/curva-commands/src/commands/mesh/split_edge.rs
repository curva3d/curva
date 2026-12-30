//! Rhino 8's `SplitMeshEdge` (#847), on `curva-mesh`'s `mesh_split_edge.rs`: points picked on a
//! mesh edge split it, and the faces along it become triangles. Measured on 5 December 2026: Rhino
//! asks "Select mesh edge to split. Press Enter when done", then "Select a point on the edge. Press
//! Enter when done" until Enter, and splits the edge then, in place, saying nothing. The pointer
//! stays on the edge, as Rhino's does. Rhino then asks for another edge, and its numbering goes on
//! from the first split; this asks for points on each edge picked at the first prompt in turn, and
//! is done after the last. A typed number is a distance along the edge from its lower-numbered
//! point (Rhino takes a typed point and does nothing with it). A point at an end of the edge or
//! beyond it is asked for again, where Rhino snaps a pick near an end to the end.

use super::dup_edges::picked_edges;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_mesh::{Mesh, Point};

/// Rhino's `SplitMeshEdge`: splits mesh edges at points picked on them.
#[derive(Default)]
pub struct SplitMeshEdge;

/// The two ends of edge `a`-`b` and its length.
fn ends(mesh: &Mesh, a: u32, b: u32) -> (Point, Point, f64) {
    let (from, to) = (mesh.vertices()[a as usize], mesh.vertices()[b as usize]);
    let length = (0..3)
        .map(|i| (to[i] - from[i]).powi(2))
        .sum::<f64>()
        .sqrt();
    (from, to, length)
}

/// The distances given on each picked edge in turn: each edge's run ends with Enter, and the last
/// run is the one still being given.
fn runs(values: &[Value]) -> Vec<Vec<f64>> {
    values
        .get(1..)
        .unwrap_or_default()
        .split(|v| *v == Value::Empty)
        .map(|run| run.iter().filter_map(Value::number).collect())
        .collect()
}

/// The first point of `mesh` at `at`. Splitting leaves every point where it was, so this finds
/// an edge's ends after an earlier split has renumbered the points.
fn point_at(mesh: &Mesh, at: Point) -> Option<u32> {
    let k = mesh.vertices().iter().position(|p| *p == at)?;
    u32::try_from(k).ok()
}

impl Recipe for SplitMeshEdge {
    const NAME: &'static str = "splitmeshedge";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::mesh_edges("prompt.splitmeshedge.edge")];
        if cx.values.is_empty() {
            return steps;
        }
        let runs = runs(cx.values);
        for ((_, mesh, a, b), run) in picked_edges(cx).into_iter().zip(&runs) {
            let (from, to, _) = ends(mesh, a, b);
            let direction = std::array::from_fn(|i| to[i] - from[i]);
            let point = StepDef::along("prompt.splitmeshedge.point", from, direction).optional();
            // The points given on this edge and the Enter that ended them, or the point being
            // asked for.
            for _ in 0..=run.len() {
                steps.push(point.clone());
            }
        }
        steps
    }

    /// A point must lie inside its edge: one at an end, or beyond it, is refused with the reason,
    /// and asked again.
    fn accepts(&self, cx: &Context<'_>) -> Result<(), Message> {
        let Some(Value::Number(d)) = cx.values.last() else {
            return Ok(());
        };
        let edge = runs(cx.values).len().saturating_sub(1);
        let inside = picked_edges(cx).get(edge).is_some_and(|&(_, mesh, a, b)| {
            let (.., length) = ends(mesh, a, b);
            *d > 0.0 && *d < length
        });
        if inside {
            Ok(())
        } else {
            Err(Message::new("error.split_edge.inside"))
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let edges = picked_edges(cx);
        if edges.is_empty() {
            return Err(Message::new("error.splitmeshedge_none"));
        }
        // Each mesh as split so far.
        let mut meshes: Vec<(u64, Mesh)> = Vec::new();
        for ((id, mesh, a, b), run) in edges.into_iter().zip(runs(cx.values)) {
            let (from, to, length) = ends(mesh, a, b);
            let at: Vec<f64> = run.iter().map(|d| d / length).collect();
            let k = meshes.iter().position(|(i, _)| *i == id);
            let current = k.map_or(mesh, |k| &meshes[k].1);
            let (Some(a), Some(b)) = (point_at(current, from), point_at(current, to)) else {
                continue;
            };
            let Ok((split, _)) = current.with_edge_split(a, b, &at) else {
                continue;
            };
            match k {
                Some(k) => meshes[k].1 = split,
                None => meshes.push((id, split)),
            }
        }
        // Enter before any point changes nothing, as in Rhino.
        Ok(Made {
            replace: meshes
                .into_iter()
                .map(|(id, mesh)| (id, Shape::Mesh(mesh)))
                .collect(),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, MeshPart, Shape};
    use curva_mesh::{Mesh, Point};

    /// The 3 × 3 grid measured in Rhino 8, its points nudged off a square grid, and its id.
    #[allow(clippy::approx_constant)] // 3.14 is a measured point, not π
    fn grid(doc: &mut Document) -> u64 {
        let points: Vec<Point> = vec![
            [0.0, 0.0, 0.0],
            [1.21, 0.05, 0.0],
            [2.14, 0.1, 0.0],
            [3.07, 0.0, 0.0],
            [0.07, 1.05, 0.0],
            [1.0, 1.1, 0.0],
            [2.21, 1.0, 0.0],
            [3.14, 1.05, 0.0],
            [0.14, 2.1, 0.0],
            [1.07, 2.0, 0.0],
            [2.0, 2.05, 0.0],
            [3.21, 2.1, 0.0],
            [0.21, 3.0, 0.0],
            [1.14, 3.05, 0.0],
            [2.07, 3.1, 0.0],
            [3.0, 3.0, 0.0],
        ];
        let faces: Vec<Vec<u32>> = [0, 1, 2, 4, 5, 6, 8, 9, 10]
            .iter()
            .map(|&a| vec![a, a + 1, a + 5, a + 4])
            .collect();
        doc.add_shape(Shape::Mesh(Mesh::new(points, &faces).unwrap()))
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        let Shape::Mesh(mesh) = &object.shape else {
            panic!("a mesh")
        };
        mesh
    }

    fn faces(doc: &Document, id: u64) -> Vec<Vec<u32>> {
        mesh(doc, id).faces().map(<[u32]>::to_vec).collect()
    }

    fn near(a: Point, b: Point) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn typed_distances_split_an_edge_in_place() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(6, 5))]);
        // Edge 5-6 is 1.2141 long; the points count from point 5, whichever way it was picked.
        run(&mut doc, &["splitmeshedge", "", "0.9", "0.3", ""]);
        // As Rhino 8 splits it: the far triangles go to the point nearer the middle, 0.9 here.
        let after: [&[u32]; 15] = [
            &[0, 1, 5, 4],
            &[2, 3, 7, 6],
            &[4, 5, 9, 8],
            &[6, 7, 11, 10],
            &[8, 9, 13, 12],
            &[9, 10, 14, 13],
            &[10, 11, 15, 14],
            &[1, 2, 17],
            &[1, 16, 5],
            &[1, 17, 16],
            &[2, 6, 17],
            &[9, 17, 10],
            &[9, 5, 16],
            &[9, 16, 17],
            &[10, 17, 6],
        ];
        assert_eq!(faces(&doc, id), after);
        let length = 1.21_f64.hypot(0.1);
        let along = |d: f64| [1.0 + 1.21 * d / length, 1.1 - 0.1 * d / length, 0.0];
        let points = mesh(&doc, id).vertices();
        assert!(near(points[16], along(0.3)) && near(points[17], along(0.9)));
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn edges_split_in_turn_with_the_numbering_going_on_as_in_rhino() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(5, 6)), (id, MeshPart::edge(9, 10))]);
        run(&mut doc, &["splitmeshedge", "", "0.3", "", "0.4", ""]);
        // Measured in Rhino 8 with one point on edge 5-6 and then one on edge 9-10: the second
        // split works on the mesh as the first left it, and its triangles come after.
        let after: [&[u32]; 16] = [
            &[0, 1, 5, 4],
            &[2, 3, 7, 6],
            &[4, 5, 9, 8],
            &[6, 7, 11, 10],
            &[8, 9, 13, 12],
            &[10, 11, 15, 14],
            &[1, 2, 16],
            &[1, 16, 5],
            &[2, 6, 16],
            &[9, 5, 16],
            &[10, 16, 6],
            &[13, 17, 14],
            &[13, 9, 17],
            &[14, 17, 10],
            &[16, 17, 9],
            &[16, 10, 17],
        ];
        assert_eq!(faces(&doc, id), after);
    }

    #[test]
    fn a_point_off_the_edge_is_asked_for_again() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(5, 6))]);
        // At the start, beyond the far end, then inside.
        run(
            &mut doc,
            &["splitmeshedge", "", "0", "1.5", "-1", "0.6", ""],
        );
        assert_eq!(mesh(&doc, id).vertex_count(), 17);
        assert_eq!(mesh(&doc, id).face_count(), 13);
    }

    #[test]
    fn enter_before_any_point_changes_nothing() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(5, 6))]);
        let before = faces(&doc, id);
        run(&mut doc, &["splitmeshedge", "", ""]);
        assert_eq!(faces(&doc, id), before);
    }

    #[test]
    fn picks_without_an_edge_are_refused() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::Face(4))]);
        let processor = run(&mut doc, &["splitmeshedge", ""]);
        let said = processor.log().iter();
        assert!(
            said.clone()
                .any(|l| l.contains("Choose a mesh edge to split.")),
            "{:?}",
            said.collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_split_is_previewed_while_points_are_picked() {
        let mut doc = Document::default();
        let id = grid(&mut doc);
        doc.select_mesh_parts(&[(id, MeshPart::edge(5, 6))]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "splitmeshedge");
        processor.submit(&mut doc, "");
        assert_eq!(processor.preview_replaces(&doc, None, "0.5"), [id]);
        assert!(!processor.preview(&doc, None, "0.5").is_empty());
        // Off the edge, nothing is split yet.
        assert!(processor.preview_replaces(&doc, None, "3").is_empty());
    }
}
