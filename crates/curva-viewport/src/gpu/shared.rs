//! What the views of a frame share on the graphics card: faces, circles, turns of curved faces,
//! meshes' wires and big turns, the overlay and the preview's faces.

use super::upload::{
    FACE_VERTEX_SIZE, LINE_VERTEX_SIZE, Uploaded, face_bytes, line_bytes, stale, upload,
};
use super::{Drawing, LineRenderer, circles, turns};
use crate::{MeshVertex, PlacedCircle, PlacedTurn};
use egui_wgpu::wgpu;
use std::sync::Arc;

/// What a view draws of its own model: its faces, circles and turns of curved faces, shared with
/// the views showing the same ones, as its lines are; and which meshes' wires and big turns it
/// wants. A sheet's own stay apart from its details': the sheet is drawn again over its details
/// after they are prepared, and one copy for all views then held the last detail's (#1030).
#[derive(Default)]
pub(super) struct ViewData {
    pub(super) faces: Option<Arc<Uploaded<MeshVertex>>>,
    pub(super) circles: Option<Arc<Uploaded<PlacedCircle>>>,
    /// Only for views whose faces hide nothing: the others never draw them.
    pub(super) turns: Option<Arc<Uploaded<PlacedTurn>>>,
    /// The meshes' wires it wants, drawn only while the renderer holds these.
    pub(super) mesh_wires: Arc<Vec<crate::PlacedWires>>,
    /// The big meshes' turns it wants, the same way.
    pub(super) big_turns: Arc<Vec<crate::PlacedBigTurns>>,
}

impl LineRenderer {
    /// Sends the view's faces, circles and turns, unless a view showing the same ones has already
    /// sent them, the meshes' wires and big turns, and the overlay and preview faces, if they
    /// changed. The views of one model share these, so only the first of them uploads.
    pub(super) fn update_shared(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        drawing: &Drawing,
    ) {
        let chunk = self.chunk_bytes;
        let faces = self
            .held(|data| data.faces.as_ref(), &drawing.faces)
            .unwrap_or_else(|| {
                let sent = upload(
                    device,
                    queue,
                    &drawing.faces,
                    face_bytes,
                    FACE_VERTEX_SIZE,
                    3,
                    chunk,
                );
                Arc::new(sent)
            });
        let circles = self
            .held(|data| data.circles.as_ref(), &drawing.circles)
            .unwrap_or_else(|| {
                let (bytes, size) = (circles::circle_bytes, circles::CIRCLE_SIZE);
                Arc::new(upload(
                    device,
                    queue,
                    &drawing.circles,
                    bytes,
                    size,
                    1,
                    chunk,
                ))
            });
        // Only views whose faces hide nothing draw turns, so others never hand them over: a
        // scene of big meshes holds hundreds of megabytes of them.
        let turns = (!drawing.style.solid()).then(|| {
            self.held(|data| data.turns.as_ref(), &drawing.turns)
                .unwrap_or_else(|| {
                    let (bytes, size) = (turns::turn_bytes, turns::TURN_SIZE);
                    Arc::new(upload(device, queue, &drawing.turns, bytes, size, 1, chunk))
                })
        });
        self.mesh_wires.update(device, queue, &drawing.mesh_wires);
        if !drawing.style.solid() {
            self.big_turns.update(device, queue, &drawing.big_turns);
        }
        let big_runs = (!drawing.style.solid()).then(|| self.big_turns.runs(&drawing.matrix));
        if let Some(slot) = self.slots.get_mut(drawing.slot) {
            slot.data.faces = Some(faces);
            slot.data.circles = Some(circles);
            slot.data.turns = turns;
            slot.data.mesh_wires = Arc::clone(&drawing.mesh_wires);
            if let Some(runs) = big_runs {
                slot.data.big_turns = Arc::clone(&drawing.big_turns);
                slot.big_runs = runs;
            }
        }
        self.update_overlay(device, queue, drawing);
    }

    /// The copy of `wanted` some view, `pick`ed from its data, already holds.
    fn held<T>(
        &self,
        pick: impl Fn(&ViewData) -> Option<&Arc<Uploaded<T>>>,
        wanted: &Arc<Vec<T>>,
    ) -> Option<Arc<Uploaded<T>>> {
        self.slots
            .iter()
            .filter_map(|slot| pick(&slot.data))
            .find(|held| !stale(Some(held.as_ref()), wanted))
            .cloned()
    }

    /// Sends the overlay and the preview's faces, if they changed: every view draws the same.
    fn update_overlay(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, drawing: &Drawing) {
        let chunk = self.chunk_bytes;
        if stale(self.overlay.as_ref(), &drawing.overlay) {
            self.overlay = Some(upload(
                device,
                queue,
                &drawing.overlay,
                line_bytes,
                LINE_VERTEX_SIZE,
                2,
                chunk,
            ));
        }
        if stale(self.preview_faces.as_ref(), &drawing.preview_faces) {
            self.preview_faces = Some(upload(
                device,
                queue,
                &drawing.preview_faces,
                face_bytes,
                FACE_VERTEX_SIZE,
                3,
                chunk,
            ));
        }
    }
}
