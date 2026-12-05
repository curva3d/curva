//! Rhino 8's `RebuildMesh` (#847), on `curva-mesh`'s `mesh_rebuild.rs`: each chosen mesh is made
//! again, in place, from its points and faces. Its options are Rhino's, off at first and
//! remembered.

use super::check::repaired;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};

const TEXTURE: &str = "PreserveTextureCoordinates";
const COLOURS: &str = "PreserveVertexColors";

/// The recipe.
#[derive(Default)]
pub struct RebuildMesh;

impl Recipe for RebuildMesh {
    const NAME: &'static str = "rebuildmesh";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(TEXTURE, false),
        OptionDef::toggle(COLOURS, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.rebuildmesh.objects")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (texture, colours) = (cx.toggle(TEXTURE), cx.toggle(COLOURS));
        repaired(
            cx,
            |m| (m.rebuilt_plain(texture, colours), 1),
            "done.rebuildmesh",
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::{Frame, Mesh};

    /// A plane mesh, which has texture coordinates, not selected.
    fn plane_doc() -> (Document, u64) {
        let mut doc = Document::default();
        let plane = Mesh::mesh_plane(&Frame::world(), [1.0, 1.0], [1, 1]);
        let id = doc.add_shape(Shape::Mesh(plane));
        (doc, id)
    }

    fn has_texture(doc: &Document) -> bool {
        !doc.state().objects[0]
            .shape
            .mesh()
            .unwrap()
            .texture()
            .is_none()
    }

    #[test]
    fn a_mesh_is_rebuilt_in_place_without_its_texture() {
        let (mut doc, id) = plane_doc();
        assert!(has_texture(&doc));
        doc.select(&[id]);
        run(&mut doc, &["rebuildmesh"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(doc.state().objects[0].id, id);
        assert!(!has_texture(&doc));
        run(&mut doc, &["undo"]);
        assert!(has_texture(&doc));
    }

    #[test]
    fn the_option_keeps_the_texture() {
        let (mut doc, _) = plane_doc();
        run(
            &mut doc,
            &[
                "rebuildmesh",
                "PreserveTextureCoordinates=Yes",
                "selall",
                "",
            ],
        );
        assert!(has_texture(&doc));
    }
}
