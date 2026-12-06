//! What the views of a frame share on the graphics card: faces, circles, turns of curved faces,
//! meshes' wires and big turns, the overlay and the preview's faces.

use super::upload::{FACE_VERTEX_SIZE, LINE_VERTEX_SIZE, face_bytes, line_bytes, stale, upload};
use super::{Drawing, LineRenderer, circles, turns};
use egui_wgpu::wgpu;

impl LineRenderer {
    /// Sends the faces, overlay and preview faces, if they changed. The views of one frame share
    /// these, so only the first of them uploads.
    pub(super) fn update_shared(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        drawing: &Drawing,
    ) {
        let chunk = self.chunk_bytes;
        if stale(self.surfaces.as_ref(), &drawing.faces) {
            self.surfaces = Some(upload(
                device,
                queue,
                &drawing.faces,
                face_bytes,
                FACE_VERTEX_SIZE,
                3,
                chunk,
            ));
        }
        if stale(self.circles.as_ref(), &drawing.circles) {
            self.circles = Some(upload(
                device,
                queue,
                &drawing.circles,
                circles::circle_bytes,
                circles::CIRCLE_SIZE,
                1,
                chunk,
            ));
        }
        // Only views whose faces hide nothing draw turns, so others never hand them over: a
        // scene of big meshes holds hundreds of megabytes of them.
        if !drawing.style.solid() && stale(self.turns.as_ref(), &drawing.turns) {
            let bytes = turns::turn_bytes;
            let size = turns::TURN_SIZE;
            self.turns = Some(upload(device, queue, &drawing.turns, bytes, size, 1, chunk));
        }
        self.mesh_wires.update(device, queue, &drawing.mesh_wires);
        if !drawing.style.solid() {
            self.big_turns.update(device, queue, &drawing.big_turns);
            if let Some(slot) = self.slots.get_mut(drawing.slot) {
                slot.big_runs = self.big_turns.runs(&drawing.matrix);
            }
        }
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
