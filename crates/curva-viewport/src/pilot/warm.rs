//! Starting Bevy while Curva opens, on a thread of its own, so the first view drawn does not wait
//! for it. Starting Bevy and making the graphics pipelines its first picture needs took about a
//! second, all in the first frame, after the model was worked out; on its own thread it happens
//! while the window opens and the model is worked out.

use std::thread::JoinHandle;

use egui_wgpu::wgpu;

use super::{Pilot, PilotSeed};
use crate::{Drawing, MeshVertex, StandardView};

/// Bevy being started on a thread of its own, for the window's first Bevy view to take
/// ([`PilotStarting::start`]); kept with the window's other drawing resources.
pub struct PilotStarting(JoinHandle<Pilot>);

impl PilotStarting {
    /// Starts Bevy on `device` and `queue` for pictures of `format`, as the first view would, and
    /// has it draw two small views, flat and in perspective, so the pipelines views' surfaces need
    /// are made; `None` if no thread can be started, when the first view starts Bevy itself.
    #[must_use]
    pub fn start(
        seed: PilotSeed,
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Option<Self> {
        std::thread::Builder::new()
            .name("curva bevy start".to_owned())
            .spawn(move || {
                let mut pilot = Pilot::new(&seed, &device, &queue, format);
                // Flat and perspective views are drawn by pipelines of their own.
                let flat = first_view(0, StandardView::Top);
                let perspective = first_view(1, StandardView::Perspective);
                pilot.draw_all(&[(&flat, [64, 64]), (&perspective, [64, 64])]);
                // Again at another size, so each view's first update with a new picture, which has
                // pipelines of its own, comes once the sky that lights it is ready.
                pilot.draw_all(&[(&flat, [48, 48]), (&perspective, [48, 48])]);
                pilot
            })
            .ok()
            .map(Self)
    }

    /// Bevy, once started; `None` if starting it failed, when the view starts it again.
    pub(crate) fn finish(self) -> Option<Pilot> {
        self.0.join().ok()
    }
}

/// A view like those the window opens with, in `slot`, from `view`: shaded, a grey square of each
/// kind of face. The window's own views take the same slots, so little of it is left over.
fn first_view(slot: usize, view: StandardView) -> Drawing {
    // A square of each kind of face, as each kind is drawn by pipelines of its own.
    let faces: Vec<MeshVertex> = (0_u32..)
        .zip(crate::FaceKind::ALL)
        .flat_map(|(object, kind)| {
            let corner = move |(x, y): (f32, f32)| MeshVertex {
                position: [x + 30.0 * object as f32, y, 0.0],
                normal: [0.0, 0.0, 1.0],
                colour: [0.5; 3],
                object,
                kind,
            };
            [
                (-1.0, -1.0),
                (1.0, -1.0),
                (1.0, 1.0),
                (-1.0, -1.0),
                (1.0, 1.0),
                (-1.0, 1.0),
            ]
            .map(|(x, y)| corner((x * 10.0, y * 10.0)))
        })
        .collect();
    let camera = view.camera();
    Drawing {
        slot,
        grid: std::sync::Arc::default(),
        scene: std::sync::Arc::default(),
        faces: std::sync::Arc::new(faces),
        shapes: std::sync::Arc::default(),
        circles: std::sync::Arc::default(),
        turns: std::sync::Arc::default(),
        section_lines: std::sync::Arc::default(),
        big_turns: std::sync::Arc::default(),
        mesh_wires: std::sync::Arc::default(),
        objects: std::sync::Arc::new((1..=4).collect()),
        selection: std::sync::Arc::default(),
        hidden: std::sync::Arc::default(),
        overlay: std::sync::Arc::default(),
        preview_faces: std::sync::Arc::default(),
        matrix: camera.matrix(1.0),
        light: camera.forward().map(|value| value as f32),
        clips: Vec::new(),
        style: crate::Style::shaded(),
        area: epaint::Rect::from_min_size(epaint::Pos2::ZERO, epaint::vec2(64.0, 64.0)),
        frame: 0,
        background: epaint::Color32::WHITE,
        background_low: epaint::Color32::WHITE,
        camera,
        over: Vec::new(),
    }
}
