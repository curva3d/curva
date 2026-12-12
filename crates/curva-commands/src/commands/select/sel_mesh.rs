//! `SelMesh`, `SelClosedMesh` and `SelOpenMesh`: add every selectable mesh, or every closed or
//! every open one, to the selection, as Rhino does (measured 13 December 2026: a closed box and an
//! open triangle; `SelMesh` took both, `SelClosedMesh` the box, `SelOpenMesh` the triangle).

use super::support::{add_to_selection, selectable_where};
use crate::{Answer, Command, Step};
use curva_document::Document;
use curva_mesh::Mesh;

/// Which meshes a command picks.
#[derive(Clone, Copy)]
enum Kind {
    /// Every mesh.
    Any,
    /// A mesh with no open edge.
    Closed,
    /// A mesh with an open edge.
    Open,
}

impl Kind {
    fn takes(self, mesh: &Mesh) -> bool {
        match self {
            Self::Any => true,
            Self::Closed => mesh.is_closed(),
            Self::Open => !mesh.is_closed(),
        }
    }
}

/// Adds the selectable meshes of `kind` to the selection.
fn select_meshes(doc: &mut Document, kind: Kind) -> Step {
    let found = selectable_where(doc, |object| {
        object.shape.mesh().is_some_and(|mesh| kind.takes(mesh))
    });
    add_to_selection(doc, found)
}

macro_rules! selector {
    ($name:ident, $kind:expr, $what:literal) => {
        #[doc = concat!("The running `", $what, "`.")]
        #[derive(Default)]
        pub struct $name;

        impl Command for $name {
            fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
                select_meshes(doc, $kind)
            }
        }
    };
}

selector!(SelMesh, Kind::Any, "SelMesh");
selector!(SelClosedMesh, Kind::Closed, "SelClosedMesh");
selector!(SelOpenMesh, Kind::Open, "SelOpenMesh");

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::Mesh;

    /// A closed tetrahedron (4 points, 4 faces) and an open triangle, both away from the origin.
    fn scene(doc: &mut Document) -> (u64, u64) {
        let tetra = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
            &[vec![0, 2, 1], vec![0, 1, 3], vec![0, 3, 2], vec![1, 2, 3]],
        )
        .unwrap();
        let triangle = Mesh::new(
            vec![[5.0, 0.0, 0.0], [6.0, 0.0, 0.0], [5.0, 1.0, 0.0]],
            &[vec![0, 1, 2]],
        )
        .unwrap();
        let closed = doc.add_shape(Shape::Mesh(tetra));
        let open = doc.add_shape(Shape::Mesh(triangle));
        (closed, open)
    }

    #[test]
    fn selmesh_takes_every_mesh_and_adds_to_the_selection() {
        let mut doc = Document::default();
        let (closed, open) = scene(&mut doc);
        run(&mut doc, &["selmesh"]);
        assert_eq!(doc.selection(), [closed, open]);
        let mut doc = Document::default();
        let (closed, _) = scene(&mut doc);
        let line = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["selmesh"]);
        assert!(doc.selection().contains(&line), "{:?}", doc.selection());
        assert!(doc.selection().contains(&closed), "{:?}", doc.selection());
    }

    #[test]
    fn selclosedmesh_takes_the_closed_mesh_only() {
        let mut doc = Document::default();
        let (closed, _) = scene(&mut doc);
        run(&mut doc, &["selclosedmesh"]);
        assert_eq!(doc.selection(), [closed]);
    }

    #[test]
    fn selopenmesh_takes_the_open_mesh_only() {
        let mut doc = Document::default();
        let (_, open) = scene(&mut doc);
        run(&mut doc, &["selopenmesh"]);
        assert_eq!(doc.selection(), [open]);
    }
}
