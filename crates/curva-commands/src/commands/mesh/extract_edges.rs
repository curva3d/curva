//! Rhino 8's `ExtractMeshEdges`, on `curva-mesh`'s `mesh_extract_edges.rs`: the edges of the mesh
//! chosen, taken out as lines and polylines on the current layer. The mesh stays. ExtractBy picks
//! the edges (Unwelded, BreakAngle with its angle range, or Naked); JoinResults joins them where
//! exactly two meet. Curva does not select the output afterwards, as Rhino does.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::Curve;
use curva_mesh::{EdgeChain, EdgeRule};

const EXTRACT_BY: &str = "ExtractBy";
const GREATER: &str = "GreaterThanAngle";
const LESS: &str = "LessThanAngle";
const JOIN: &str = "JoinResults";

/// The curve for one chain: a line for two open points, otherwise a polyline.
fn curve_of(chain: EdgeChain) -> Option<Curve> {
    if !chain.closed && chain.points.len() == 2 {
        Curve::line(chain.points[0], chain.points[1]).ok()
    } else {
        Curve::polyline(chain.points, chain.closed).ok()
    }
}

/// The recipe.
#[derive(Default)]
pub struct ExtractMeshEdges;

impl Recipe for ExtractMeshEdges {
    const NAME: &'static str = "extractmeshedges";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(EXTRACT_BY, "Unwelded"),
        OptionDef::number(GREATER, 0.0),
        OptionDef::number(LESS, 0.0),
        OptionDef::toggle(JOIN, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut offered = vec![EXTRACT_BY];
        if cx.name(EXTRACT_BY) == "BreakAngle" {
            offered.extend([GREATER, LESS]);
        }
        offered.push(JOIN);
        vec![
            StepDef::objects("prompt.extractmeshedges.mesh")
                .one()
                .offering(&offered),
        ]
    }

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == EXTRACT_BY).then(|| {
            vec![
                "Unwelded".to_owned(),
                "BreakAngle".to_owned(),
                "Naked".to_owned(),
            ]
        })
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let rule = match cx.name(EXTRACT_BY).as_str() {
            "BreakAngle" => EdgeRule::BreakAngle {
                greater: cx.number(GREATER).clamp(0.0, 180.0),
                less: cx.number(LESS).clamp(0.0, 180.0),
            },
            "Naked" => EdgeRule::Naked,
            _ => EdgeRule::Unwelded,
        };
        let join = cx.toggle(JOIN);
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let mut made = Made::default();
        for (_, mesh) in found {
            for chain in mesh.extract_edges(rule, join) {
                if let Some(curve) = curve_of(chain) {
                    made.add.push(Shape::Curve(curve));
                }
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;
    use curva_mesh::Mesh;

    /// A closed box of 10 on a side, each face on its own corners, so its seams are unwelded.
    fn unwelded_box() -> Mesh {
        let c = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
            [10.0, 0.0, 10.0],
            [10.0, 10.0, 10.0],
            [0.0, 10.0, 10.0],
        ];
        let sides: [[usize; 4]; 6] = [
            [0, 1, 2, 3],
            [4, 7, 6, 5],
            [0, 4, 5, 1],
            [1, 5, 6, 2],
            [2, 6, 7, 3],
            [3, 7, 4, 0],
        ];
        let mut points = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for side in sides {
            let mut face = Vec::new();
            for i in side {
                points.push(c[i]);
                face.push(points.len() as u32 - 1);
            }
            faces.push(face);
        }
        Mesh::new(points, &faces).unwrap()
    }

    /// A closed box of 10 on a side with its eight corners shared: welded everywhere.
    fn welded_box() -> Mesh {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
            [10.0, 0.0, 10.0],
            [10.0, 10.0, 10.0],
            [0.0, 10.0, 10.0],
        ];
        let faces: [[u32; 4]; 6] = [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [3, 7, 6, 2],
            [0, 4, 7, 3],
            [1, 2, 6, 5],
        ];
        Mesh::new(corners, &faces).unwrap()
    }

    /// Two flat quads sharing an edge, welded there: a 10 by 20 rectangle.
    fn strip() -> Mesh {
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 20.0, 0.0],
            [0.0, 20.0, 0.0],
        ];
        let faces: [[u32; 4]; 2] = [[0, 1, 2, 3], [3, 2, 4, 5]];
        Mesh::new(points, &faces).unwrap()
    }

    /// The curves ExtractMeshEdges makes from `mesh` when the mesh is selected, with these option
    /// lines typed before Enter accepts the options.
    fn extracted(mesh: Mesh, options: &[&str]) -> Vec<Curve> {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(mesh));
        doc.select(&[id]);
        let mut lines = vec!["extractmeshedges"];
        lines.extend_from_slice(options);
        lines.push("");
        run(&mut doc, &lines);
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
    fn an_unwelded_box_gives_its_twelve_edges_as_lines() {
        // Measured in Rhino 8 (default options): 12 lines of 10.0.
        let edges = extracted(unwelded_box(), &[]);
        assert_eq!(edges.len(), 12);
        assert!(edges.iter().all(|c| matches!(c, Curve::Line { .. })));
    }

    #[test]
    fn a_naked_strip_joins_into_one_closed_polyline() {
        // Measured in Rhino 8: the naked boundary, joined, is one closed loop.
        let edges = extracted(strip(), &["ExtractBy", "Naked", "JoinResults"]);
        assert_eq!(edges.len(), 1);
        assert!(matches!(&edges[0], Curve::Polyline { closed: true, .. }));
    }

    #[test]
    fn break_angle_takes_the_box_edges_when_the_range_holds_ninety() {
        // Measured in Rhino 8 on a welded box: its edges are at 90, so a range holding 90 takes all
        // twelve, and 0 to 89 or 91 to 180 take none.
        let all = [
            "ExtractBy",
            "BreakAngle",
            "GreaterThanAngle",
            "0",
            "LessThanAngle",
            "180",
        ];
        let ninety = [
            "ExtractBy",
            "BreakAngle",
            "GreaterThanAngle",
            "0",
            "LessThanAngle",
            "90",
        ];
        let low = [
            "ExtractBy",
            "BreakAngle",
            "GreaterThanAngle",
            "0",
            "LessThanAngle",
            "89",
        ];
        let high = [
            "ExtractBy",
            "BreakAngle",
            "GreaterThanAngle",
            "91",
            "LessThanAngle",
            "180",
        ];
        assert_eq!(extracted(welded_box(), &all).len(), 12);
        assert_eq!(extracted(welded_box(), &ninety).len(), 12);
        assert!(extracted(welded_box(), &low).is_empty());
        assert!(extracted(welded_box(), &high).is_empty());
    }

    #[test]
    fn a_curve_is_no_mesh_and_makes_nothing() {
        // The step takes any object. A curve is no mesh, so the command says so and changes nothing.
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap(),
        ));
        doc.select(&[id]);
        run(&mut doc, &["extractmeshedges", ""]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn nothing_extracted_makes_nothing_and_no_error() {
        // As on a welded closed box with Unwelded, which Rhino measured: nothing is taken, and Rhino
        // prints nothing. A closed mesh has no naked edges, so Naked takes none either.
        let mut doc = Document::default();
        let faces: [[u32; 3]; 4] = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]];
        let mesh = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [0.0, 10.0, 0.0],
                [0.0, 0.0, 10.0],
            ],
            &faces,
        )
        .unwrap();
        let id = doc.add_shape(Shape::Mesh(mesh));
        doc.select(&[id]);
        run(&mut doc, &["extractmeshedges", "ExtractBy", "Naked", ""]);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
