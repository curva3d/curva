//! The viewports: their panes and views, drawing the model in them, and the Display menu.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
use crate::*;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
/// What the viewports draw, kept between frames.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
#[derive(Default)]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
pub(crate) struct ViewportCache {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The objects' lines for shaded views, where edges on faces are dark.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) shaded_scene: Arc<Vec<curva_viewport::Vertex>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The faces of surfaces and solids not drawn from shared shapes (annotation's fills), for
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// shaded views.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) faces: Arc<Vec<MeshVertex>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Surfaces and solids, each shape held once and drawn at every copy's placement.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) shapes: Arc<Vec<curva_viewport::PlacedShape>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Whole circles, drawn by the graphics card from their centre and axes, out of the lines.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) circles: Arc<Vec<curva_viewport::PlacedCircle>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The turns of curved faces, drawing their silhouettes where a style's faces hide nothing.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) turns: Arc<Vec<curva_viewport::PlacedTurn>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Big meshes' turns, held once each.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) big_turns: Arc<Vec<curva_viewport::PlacedBigTurns>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Meshes' wires, each mesh's points held once.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) mesh_wires: Arc<Vec<curva_viewport::PlacedWires>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// What the mesh panel's settings would make, while it is open (#407).
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) mesh_preview: mesh_preview::MeshPreview,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// What the scene's positions are measured from ([`curva_viewport::SceneParts::origin`]).
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) origin: Point,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Meshes of solids, kept until they change.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) meshes: MeshCache,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The faces and shapes with those a preview replaces left out, and which those are.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) faces_without: (
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        Vec<u64>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        Arc<Vec<MeshVertex>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        Arc<Vec<curva_viewport::PlacedShape>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    ),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Which object each number in the scene's lines and faces stands for
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// ([`curva_viewport::SceneParts`]).
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) objects: Arc<Vec<u64>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The selection as the viewport draws it: the graphics card colours the selected objects,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// so a new selection is all a selection change sends.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) selection: Arc<Vec<u64>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
/// One viewport: what it looks at and what it is tracking.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
pub(crate) struct Pane {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) view: StandardView,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) plane: CPlane,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) camera: Camera,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) grid: Arc<Vec<curva_viewport::Vertex>>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// What the grid's positions are measured from: the scene's origin when it was made (#225).
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) grid_origin: Point,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// How the grid is drawn: its colours for the display mode, and its spacing for the unit.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) grid_look: curva_viewport::GridLook,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) gestures: LeftGestures,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The saved view it shows, whose name becomes its title.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) named: Option<String>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// How it draws surfaces and solids: by their edges, filled in and lit, or see-through.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) display: DisplayMode,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The style it draws with, by name ([`Pane::set_style`]); `None` draws `display`'s.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) style: Option<String>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Views to step back to with `UndoView`, newest last, and the view they were left from.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) views_back: Vec<Camera>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Views stepped back from, for `RedoView`, newest last.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) views_ahead: Vec<Camera>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Planes to step back to with CPlane Undo, newest last, and those stepped back from.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) planes_back: Vec<CPlane>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) planes_ahead: Vec<CPlane>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The view as it last stood still, which a camera move leaves behind.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) settled: Camera,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
impl Pane {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn set_plane(&mut self, plane: CPlane) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.plane = plane;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.grid = Arc::new(grid_lines_in(&plane, &self.grid_look, self.grid_origin));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Draws the grid in `look` from now on, made afresh if it changed.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn restyle_grid(&mut self, look: curva_viewport::GridLook) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if look != self.grid_look {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.grid_look = look;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.set_plane(self.plane);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Keeps the view history: once the camera has moved and stands still again, the view it
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// left goes on the list `UndoView` steps back through.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn track_view(&mut self, moving: bool) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if moving || self.camera == self.settled {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            return;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.views_back.push(self.settled);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if self.views_back.len() > MOST_VIEWS_KEPT {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.views_back.remove(0);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.views_ahead.clear();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.settled = self.camera;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Steps back, or with `forward` forward, through the view history.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn step_view(&mut self, forward: bool) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let (from, to) = if forward {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            (&mut self.views_ahead, &mut self.views_back)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        } else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            (&mut self.views_back, &mut self.views_ahead)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if let Some(view) = from.pop() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            to.push(self.camera);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.camera = view;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.settled = view;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn new(view: StandardView) -> Self {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let look = curva_viewport::GridLook::new(theme::current().viewport);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        Self {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            view,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            views_back: Vec::new(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            views_ahead: Vec::new(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            planes_back: Vec::new(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            planes_ahead: Vec::new(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            settled: view.camera(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            camera: view.camera(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            plane: view.plane(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            grid: Arc::new(grid_lines_in(&view.plane(), &look, [0.0; 3])),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            grid_origin: [0.0; 3],
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            grid_look: look,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            gestures: LeftGestures::default(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            named: None,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            style: None,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // As in Rhino, the perspective view starts shaded and the flat views in wireframe.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            display: if view == StandardView::Perspective {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                DisplayMode::Shaded
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            } else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                DisplayMode::Wireframe
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            },
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
/// The four viewports, in the order of [`pane_rects`].
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
pub(crate) fn standard_panes() -> [Pane; VIEW_SLOTS] {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    [
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        Pane::new(StandardView::Top),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        Pane::new(StandardView::Perspective),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        Pane::new(StandardView::Front),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        Pane::new(StandardView::Right),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    ]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
pub(crate) fn standard_view(name: ViewName) -> StandardView {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    match name {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        ViewName::Top => StandardView::Top,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        ViewName::Front => StandardView::Front,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        ViewName::Right => StandardView::Right,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        ViewName::Perspective => StandardView::Perspective,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
pub(crate) fn view_label(view: StandardView) -> &'static str {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    match view {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        StandardView::Top => "ui.view.top",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        StandardView::Front => "ui.view.front",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        StandardView::Right => "ui.view.right",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        StandardView::Perspective => "ui.view.perspective",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        StandardView::Bottom => "ui.view.bottom",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        StandardView::Left => "ui.view.left",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        StandardView::Back => "ui.view.back",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        StandardView::TwoPoint => "ui.view.two_point",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
/// A viewport stretched from `area` out to `reach` on each side where it touches the edge of
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
/// `area`, so it carries on under a glass panel there.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
pub(crate) fn reaching(rect: egui::Rect, area: egui::Rect, reach: egui::Rect) -> egui::Rect {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    let touches = |a: f32, b: f32| (a - b).abs() < 1.0;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    let mut stretched = rect;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    if touches(rect.min.x, area.min.x) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        stretched.min.x = reach.min.x;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    if touches(rect.max.x, area.max.x) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        stretched.max.x = reach.max.x;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    if touches(rect.min.y, area.min.y) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        stretched.min.y = reach.min.y;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    if touches(rect.max.y, area.max.y) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        stretched.max.y = reach.max.y;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    stretched
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
/// A viewport's size for the camera, never zero even while the window is being squashed.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
pub(crate) fn pane_size(rect: egui::Rect) -> [f64; 2] {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    [
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        f64::from(rect.width()).max(1.0),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        f64::from(rect.height()).max(1.0),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    ]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
/// The ghosted triangles of the bodies a command would make, measured from `origin`. They are made
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
/// again only when the bodies change, so a still preview costs nothing.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
fn ghost_faces_of(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    ghosted: &mut (Vec<curva_kernel::Body>, Arc<Vec<MeshVertex>>),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    bodies: Vec<curva_kernel::Body>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    origin: Point,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
) -> Arc<Vec<MeshVertex>> {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    if bodies != ghosted.0 {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let meshes: Vec<curva_kernel::BodyMesh> =
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            bodies.iter().filter_map(|body| body.mesh().ok()).collect();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        *ghosted = (bodies, Arc::new(ghost_faces(&meshes, origin)));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    Arc::clone(&ghosted.1)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
impl Curva {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The surfaces and solids the running command would make, as ghosted triangles. The meshes
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// are kept while the previewed bodies stay the same, so a still preview costs nothing.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn ghosted_preview(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        &mut self,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        cursor: Option<Point>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        extra: Vec<curva_kernel::Body>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    ) -> Arc<Vec<MeshVertex>> {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let mut bodies = self
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            .processor
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            .preview_bodies(&self.doc, cursor, &self.typed);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        bodies.extend(extra);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        ghost_faces_of(&mut self.ghosted, bodies, self.drawing.origin)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Tells the document which plane flat objects go on: the last-used viewport's.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn share_work_plane(&mut self) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let plane = self.panes[self.active].plane;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.doc.set_work_plane([plane.x, plane.y]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.doc.set_work_origin(plane.origin);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let look = self.panes[self.active].camera.look();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.doc.set_view(look);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // The view a new clipping plane cuts (#813).
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let view = self.clip_view();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.doc.set_drawing_in(view);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Carries out the changes of view commands asked for, oldest first.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn apply_view_request(&mut self) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        while let Some(request) = self.processor.take_view_request() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if !self.keeps_flat(&request) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.apply_view(request);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Carries out one change of view.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn apply_view(&mut self, request: ViewRequest) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        match request {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::UndoView => self.panes[self.active].step_view(false),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::RedoView => self.panes[self.active].step_view(true),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ZoomBy(factor) => {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.panes[self.active].camera.zoom(1.0 / factor);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::PanBy(step) => self.pan_step(step),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ZoomWindow(a, b) => {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let low = std::array::from_fn(|axis| a[axis].min(b[axis]));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let high = std::array::from_fn(|axis| a[axis].max(b[axis]));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.panes[self.active].camera.frame(low, high);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ZoomTarget(at) => {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.panes[self.active].camera.target = at;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::SelectInBox(a, b, mode) => self.select_typed_box(a, b, mode),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::SelectVisible => self.select_visible(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::SelectInBoundary {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                points,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                boundary,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                window,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                precise,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            } => self.select_in_boundary(&points, boundary, window, precise),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::SaveView(name) => self.save_view_as(name),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::SaveCropped(name, low, high) => {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.save_view_as(name.clone());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.doc.set_view_crop(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    &name,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    Some(curva_document::ViewCrop {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        min: low,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        max: high,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    }),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                );
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::SaveCPlane(name) => self.save_cplane_as(name),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::RestoreView(name) => self.restore_view(&name),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ZoomExtents => self.frame_model(false),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::OpenedViews => self.show_opened_views(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ZoomSelected => self.frame_model(true),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::FourViews => {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.panes = standard_panes();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.shown = Shown::Four;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            request @ (ViewRequest::SetCPlane { .. }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            | ViewRequest::ResetCPlane
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            | ViewRequest::UndoCPlane
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            | ViewRequest::RedoCPlane) => self.apply_plane_request(request),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::Show(name) => self.look_from(name),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ShowBlocks => self.open_piece(layout::Piece::Blocks),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ShowLayouts => self.open_piece(layout::Piece::Layouts),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ShowAnnotationStyles => self.open_piece(layout::Piece::AnnotationStyles),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ShowStyles => self.open_piece(layout::Piece::Styles),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::Print(job) => self.print(&job),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ShowPrint => self.open_piece(layout::Piece::Print),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ShowNotes => self.open_piece(layout::Piece::Notes),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ShowLevels => self.open_piece(layout::Piece::Levels),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ClipIn(frames, on) => self.clip_in(&frames, on),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // Zebra and Draft angle are set aside while the display moves to Bevy (the owner's
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // decision B, `docs/specs/display-on-bevy.md` §5); they come back as their own work.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::DraftAnalysis | ViewRequest::Zebra => self
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .processor
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .note(self.text.render(&Message::new("ui.analysis.set-aside"))),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::Plan => self.look_onto_plane(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::Display(mode) => self.panes[self.active].set_display(mode),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ShowSelectionFilter => self.filter_row = !self.filter_row,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ViewRequest::ToggleSelectionFilter => {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.pick_filter.disable = !self.pick_filter.disable;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Fits the model in the views, or only what is selected.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn frame_model(&mut self, selected: bool) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.refresh_scene();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let bounds = if selected {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.outlines.bounds_of(&self.doc.selection())
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        } else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.outlines.bounds()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if let Some((low, high)) = bounds {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.frame_all(low, high);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Makes the active view a standard one, drawn as it was.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn look_from(&mut self, name: ViewName) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let drawn = self.panes[self.active].drawn();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.panes[self.active] = Pane::new(standard_view(name));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.panes[self.active].set_drawn(drawn);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Looks straight onto the active view's construction plane.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn look_onto_plane(&mut self) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let pane = &mut self.panes[self.active];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let plane = pane.plane;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        pane.camera.plan(&plane);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// One viewport's title, and an outline if it is the one view commands act on.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Frames a box in every viewport: where a viewport reaches under floating panels, in the
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// part they leave free, so what is framed is not hidden behind them.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn frame_all(&mut self, low: Point, high: Point) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        for pane in 0..VIEW_SLOTS {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // Inside a detail what is framed is the model's, and the sheet stays where it is.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if self.inside_detail().is_some() && self.shows_sheet(pane) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                continue;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.frame_pane(pane, low, high);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Frames a box in one viewport, in the part the panels leave free.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn frame_pane(&mut self, pane: usize, low: Point, high: Point) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.panes[pane].camera.frame(low, high);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let Some((rect, visible)) = self.pane_areas[pane] else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            return;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // A perspective view's size on screen does not follow its distance exactly, so the fit is
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // repeated until it settles.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        for _ in 0..4 {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.fit_once(pane, low, high, rect, visible);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// One step of [`Self::frame_all`]: zooms the box to fill `visible` and moves it there.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn fit_once(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        &mut self,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        pane: usize,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        low: Point,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        high: Point,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        rect: egui::Rect,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        visible: egui::Rect,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    ) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let size = pane_size(rect);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let camera = &self.panes[pane].camera;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let corners: Vec<[f64; 2]> = (0..8)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .filter_map(|i| {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    let corner = [
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        if i & 1 == 0 { low[0] } else { high[0] },
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        if i & 2 == 0 { low[1] } else { high[1] },
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        if i & 4 == 0 { low[2] } else { high[2] },
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    ];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    camera.project(corner, size)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                })
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .collect();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if corners.len() < 8 || visible.width() < 1.0 || visible.height() < 1.0 {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                return;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let extent = |k: usize| {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let values = corners.iter().map(|c| c[k]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let fill = (extent(0) / f64::from(visible.width()))
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .max(extent(1) / f64::from(visible.height()))
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                * 1.1;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let camera = &mut self.panes[pane].camera;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // Zooming multiplies the distance, so the box's size on screen divides by it.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if fill > 0.0 {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                camera.zoom(fill);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // Then the box's middle on screen goes to the middle of the free part. Panning moves
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // what is shown the way the mouse would drag it.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let after: Vec<[f64; 2]> = (0..8)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .filter_map(|i| {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    let corner = [
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        if i & 1 == 0 { low[0] } else { high[0] },
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        if i & 2 == 0 { low[1] } else { high[1] },
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        if i & 4 == 0 { low[2] } else { high[2] },
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    ];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    camera.project(corner, size)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                })
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .collect();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if after.len() == 8 {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let middle = |k: usize| {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    let values = after.iter().map(|c| c[k]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    (values.clone().fold(f64::MIN, f64::max) + values.fold(f64::MAX, f64::min))
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                        / 2.0
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let shift_x = f64::from(visible.center().x - rect.min.x) - middle(0);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let shift_y = f64::from(visible.center().y - rect.min.y) - middle(1);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                camera.pan(shift_x, shift_y, size[1]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    pub(crate) fn viewports(&mut self, ui: &mut egui::Ui, area: egui::Rect, reach: egui::Rect) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.drop_stale_picks();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let shown = self.lay_out_panes(ui, area, reach);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.refresh_scene();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let hovered = shown
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            .iter()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            .find_map(|(pane, rect, response)| response.hover_pos().map(|at| (*pane, *rect, at)));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.mouse.over = hovered.map(|(pane, ..)| pane);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let aimed = self.aim_pointer(ui, hovered);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let cursor = aimed.map(|(at, _)| at);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.paint_pointer_tags(ui, hovered, cursor);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // A command working in a viewport gets its right and up directions (not saved, not undo).
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let frame = if self.processor.is_running() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let pane = &self.panes[self.active];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            pane.camera
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .saved(String::new(), pane.view)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .axes
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .map(|a| [a[1], a[2]])
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        } else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            None
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.doc.set_view_frame(frame);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let mut previewed = self.processor.preview(&self.doc, cursor, &self.typed);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        previewed.extend(self.gumball_preview());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // A wall corner being dragged shows the walls as they would be (spec §4, live preview).
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let (drag_lines, drag_bodies) =
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            wall_edit::drag_preview(&self.doc, self.corner_drag.as_ref());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        previewed.extend(drag_lines);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let origin = self.drawing.origin;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let edges = self.drawing.mesh_preview.edges(origin);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let overlay = mesh_preview::with_edges(ghost_lines(&previewed, origin), edges);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let preview_faces = self.ghosted_preview(cursor, drag_bodies);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // An edit's preview stays over the plans until a page that contains the edit is shown
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // (live-plans spec §3, decision B). Only the object list is compared, and only when it changed.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let drawn = {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let edits = if held_preview::same_objects(&self.prev_objects, &self.doc.state().objects)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                Vec::new()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            } else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let edits =
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    held_preview::edits_since(&self.prev_objects, &self.doc.state().objects);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.prev_objects = self.doc.state().objects.clone();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                edits
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let pages = self.plan_pages.borrow();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let shown = pages.shown_objects();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            held_preview::frame_preview(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                &mut self.held_previews,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                &mut self.last_preview,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                edits,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                held_preview::Preview {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    overlay,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    preview_faces,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                },
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                &shown,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                std::time::Instant::now(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            )
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let (faces, shapes) = self.faces_shown(cursor);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let frame = PaneFrame {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            overlay: drawn.overlay,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            preview_faces: drawn.preview_faces,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            previewed,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            faces,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            shapes,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            hovered,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            aimed,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        for (pane, rect, _) in &shown {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if self.inside_detail().is_some() && self.shows_sheet(*pane) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.paint_still_sheet(ui, *pane, *rect);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                continue;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let drawing = self.pane_drawing(ui, *pane, *rect, &frame);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // Out to the window's edges, so the panels float over the view (owner, 22 December
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // 2026); what a view frames stays in the part they leave free.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let painter = ui.painter().with_clip_rect(*rect);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            painter.add(egui_wgpu_callback(*rect, drawing));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.paint_pane_marks(ui, *pane, *rect, &frame);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if self.inside_detail().is_some() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.mark_inside(ui, area, *rect);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Picked edges and faces stay picked, as Ctrl+Shift picks them for the gumball and the
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// commands that follow (they were cleared every frame no command asked for them, so a
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Ctrl+Shift pick on a solid vanished at once). They go when the object they belong to
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// changes, as its numbered edges and faces may then be other ones.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn drop_stale_picks(&mut self) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let picked = !self.doc.edge_selection().is_empty() || !self.doc.face_selection().is_empty();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if picked && self.picked_parts_stale() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.doc.select_edges(&[]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.doc.select_faces(&[]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.mouse.parts_on.clear();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Places the viewports in `area`, each reaching to `reach` where it meets its edge, and
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// handles the mouse in each: the panes shown, their rectangles and their responses.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn lay_out_panes(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        &mut self,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        ui: &mut egui::Ui,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        area: egui::Rect,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        reach: egui::Rect,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    ) -> Vec<(usize, egui::Rect, egui::Response)> {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let mut shown = Vec::new();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.pane_areas = [None; VIEW_SLOTS];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let fresh = self.new_views_frame();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        for (pane, visible) in pane_rects(area, self.shown, self.drawn_split(ui.ctx())) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let rect = reaching(visible, area, reach);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let visible = self.under_head(visible, area);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.pane_areas[pane] = Some((rect, visible));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.frame_sheet(pane, rect, visible);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if let Some((low, high)) = fresh {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.frame_pane(pane, low, high);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.panes[pane].settled = self.panes[pane].camera;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if self.inside_detail().is_some() && self.shows_sheet(pane) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                // Around a detail being worked in, only moving the sheet and leaving the detail.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                if !self.sheet_double_click(pane, &response, pane_size(rect)) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    self.navigate(ui, pane, &response, pane_size(rect));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                if self.inside_detail().is_some() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    self.active = crate::inside_detail::DETAIL_PANE;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            } else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.handle_mouse(ui, pane, &response, pane_size(rect));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            shown.push((pane, rect, response));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // The detail worked in lies on top of its sheet.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if let Some(&(_, rect, _)) = shown.first() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            shown.extend(self.lay_out_detail(ui, rect));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        shown
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Where the pointer over `hovered` aims, and what it snaps to: while the view is being
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// turned or slid, the aim holds where it was, so a height or a preview does not jump with
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// the view.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn aim_pointer(&mut self, ui: &egui::Ui, hovered: Hovered) -> Aimed {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let navigating =
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ui.input(|input| input.pointer.secondary_down() || input.pointer.middle_down());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let held = self.held_aim;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let aimed = hovered.and_then(|(pane, rect, position)| {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let local = position - rect.min;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let screen = [f64::from(local.x), f64::from(local.y)];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let size = pane_size(rect);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if self.takes_position() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                self.aim(ui, pane, screen, size)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            } else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let plane = self.panes[pane].plane;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let camera = &self.panes[pane].camera;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                camera
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    .plane_point(screen, size, &plane)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    .map(|at| (at, None))
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        });
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let aimed = if navigating { held } else { aimed };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.held_aim = aimed;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.last_aim = aimed.map(|(at, _)| at);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        self.rest_on(ui.ctx(), aimed.and_then(|(_, hit)| hit));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        aimed
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// Beside the pointer: picking a point shows a crosshair and what the step measures; picking
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// objects, edges or faces shows a small box.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn paint_pointer_tags(&self, ui: &egui::Ui, hovered: Hovered, cursor: Option<Point>) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let Some((.., position)) = hovered else {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            return;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if self.takes_position() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // A rectangle's far corner shows width × depth.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let corner = cursor.and_then(|at| self.processor.corner_size(&self.doc, at));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if let Some((wide, deep)) = corner {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                let text = format!(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    "{} × {}",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    self.doc.length_text(wide),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    self.doc.length_text(deep)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                );
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                paint_cursor_tag(ui, position, &text);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            // A number being typed for a size shows in the tag, as it drives the command.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let typed = curva_document::units::parse_length(&self.typed, self.doc.state().unit);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            if corner.is_none()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                && let Some(value) =
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                    typed.or_else(|| cursor.and_then(|at| self.processor.measure(&self.doc, at)))
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                paint_cursor_tag(ui, position, &self.doc.length_text(value));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let picking = self.processor.current_request().is_some_and(|request| {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            matches!(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                request.kind,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                Kind::Objects | Kind::Edges | Kind::Faces | Kind::MeshParts
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            )
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        });
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if picking {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let corner = position + egui::vec2(10.0, 10.0);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ui.painter().rect_stroke(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                egui::Rect::from_min_size(corner, egui::Vec2::splat(8.0)),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                1.0,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                egui::Stroke::new(1.5, theme::current().text),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                egui::StrokeKind::Middle,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            );
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// The faces and shared shapes to draw: a solid the preview changes in place is left out, so
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    /// the changed one shows in its place.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn faces_shown(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        &mut self,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        cursor: Option<Point>,
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    ) -> (Arc<Vec<MeshVertex>>, Arc<Vec<curva_viewport::PlacedShape>>) {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let replaced = self
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            .processor
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            .preview_replaces(&self.doc, cursor, &self.typed);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if replaced.is_empty() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            return (
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                Arc::clone(&self.drawing.faces),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                Arc::clone(&self.drawing.shapes),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            );
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        if self.drawing.faces_without.0 != replaced {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let origin = self.drawing.origin;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let objects = &self.drawing.objects;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let made =
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                curva_viewport::scene_faces_without(&self.outlines, objects, &replaced, origin);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let shapes =
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                curva_viewport::scene_shapes_without(&self.drawing.shapes, objects, &replaced);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            self.drawing.faces_without = (replaced, Arc::new(made), Arc::new(shapes));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        (
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            Arc::clone(&self.drawing.faces_without.1),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            Arc::clone(&self.drawing.faces_without.2),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        )
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
#[cfg(test)]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
mod tests {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    use super::*;
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    use crate::scenes::{forget_ghosts_on_move, only_hidden};
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    use eframe::egui::{pos2, vec2};
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn showselected_draws_the_hidden_objects_alone_as_if_shown() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let mut doc = curva_document::Document::default();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let line = |y: f64| curva_kernel::Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let shown = doc.add(line(0.0));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let hidden = doc.add(line(1.0));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let off_layer = doc.add(line(2.0));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let off = doc.add_layer("Off".to_owned());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        doc.move_to_layer(&[off_layer], off);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        doc.hide(&[hidden, off_layer]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        doc.set_layer_visible(off, false);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let alone = only_hidden(&doc, doc.state());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let ids: Vec<(u64, bool)> = alone.objects.iter().map(|o| (o.id, o.hidden)).collect();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(ids, vec![(hidden, false)]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert!(doc.state().objects.iter().any(|o| o.id == shown));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn area() -> egui::Rect {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        egui::Rect::from_min_size(pos2(10.0, 20.0), vec2(800.0, 600.0))
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn four_viewports_fill_the_area_without_overlapping() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let rects = pane_rects(area(), Shown::Four, Split::HALVES);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(rects.len(), VIEW_SLOTS);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        for (index, (_, one)) in rects.iter().enumerate() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            assert!(area().contains_rect(*one));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            for (_, other) in &rects[index + 1..] {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                assert!(!one.intersects(*other));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn viewports_are_arranged_as_in_rhino() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let panes = standard_panes();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let rects = pane_rects(area(), Shown::Four, Split::HALVES);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let at = |view: StandardView| {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            let index = panes.iter().position(|pane| pane.view == view).unwrap();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            rects
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .iter()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .find(|(pane, _)| *pane == index)
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .unwrap()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .1
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
                .center()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let (top, perspective) = (at(StandardView::Top), at(StandardView::Perspective));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let (front, right) = (at(StandardView::Front), at(StandardView::Right));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert!(top.x < perspective.x && top.y < front.y);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert!(front.x < right.x && perspective.y < right.y);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(panes[PERSPECTIVE].view, StandardView::Perspective);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn a_maximised_viewport_fills_the_area_alone() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            pane_rects(area(), Shown::One(2), Split::HALVES),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            [(2, area())]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        );
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn a_viewport_size_is_never_zero() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let squashed = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 0.0));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(pane_size(squashed), [1.0, 1.0]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn a_viewport_can_take_a_plane_of_its_own_and_lose_it_again() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let mut pane = Pane::new(StandardView::Top);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let raised = CPlane {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            origin: [0.0, 0.0, 5.0],
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            ..CPlane::WORLD_XY
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        };
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        pane.set_plane(raised);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(pane.plane, raised);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            pane.grid.len(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            grid_lines_in(&raised, &pane.grid_look, [0.0; 3]).len()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        );
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert!(pane.grid.iter().all(|v| v.position[2] == 5.0));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        pane.set_plane(pane.view.plane());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(pane.plane, CPlane::WORLD_XY);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn ghosts_do_not_outlive_a_preview_that_ended_when_the_origin_moves() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let drawn = ghost_faces_of(&mut ghosted, vec![body], [0.0; 3]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert!(!drawn.is_empty());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        // The command ends in the same refresh that moves the origin, so no body is previewed.
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let moved = [3000.0, 0.0, 1000.0];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        forget_ghosts_on_move(&mut ghosted, [0.0; 3], moved);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let after = ghost_faces_of(&mut ghosted, Vec::new(), moved);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert!(
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            after.is_empty(),
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            "{} ghosted corners are still drawn",
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
            after.len()
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        );
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn ghosts_of_a_still_preview_are_measured_again_from_a_moved_origin() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let (from, to) = ([0.0; 3], [3000.0, 0.0, 1000.0]);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        ghost_faces_of(&mut ghosted, vec![body.clone()], from);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        forget_ghosts_on_move(&mut ghosted, from, to);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let moved = ghost_faces_of(&mut ghosted, vec![body.clone()], to);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let meshes = vec![body.mesh().unwrap()];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(moved.as_slice(), ghost_faces(&meshes, to).as_slice());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_ne!(moved.as_slice(), ghost_faces(&meshes, from).as_slice());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn ghosts_stay_while_the_origin_stays() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let origin = [0.0; 3];
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let first = ghost_faces_of(&mut ghosted, vec![body.clone()], origin);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        forget_ghosts_on_move(&mut ghosted, origin, origin);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let again = ghost_faces_of(&mut ghosted, vec![body], origin);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert!(Arc::ptr_eq(&first, &again));
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }

                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    #[test]
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    fn curva_opens_on_the_perspective_viewport_alone() {
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        let rects = pane_rects(area(), STARTING_LAYOUT, Split::HALVES);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(rects.len(), 1);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(standard_panes()[rects[0].0].view, StandardView::Perspective);
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
        assert_eq!(rects[0].1, area());
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
    }
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
}
                // The mark finds its view by the view's id, so renaming the view keeps the link.
                let id = self.doc.saved_view(&name).map(|v| v.id);
                if let (Some(id), Some(group)) = (id, self.doc.state().group_named(&name)) {
                    self.doc.set_group_view(group, id);
                }
