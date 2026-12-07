//! Drawing lines and shaded surfaces on the graphics card, on screen and into a picture file.

use crate::{MeshVertex, Vertex};
use egui_wgpu::wgpu;
use std::sync::Arc;

mod big_turns;
mod circles;
mod depth;
mod drawing;
mod frame_log;
mod over;
mod picture;
mod shaders;
mod turns;
mod upload;
mod wires;

pub use drawing::*;
pub use picture::*;
use shaders::{
    FACE_SHADER, GRID_SHADER, LINE_SHADER, PICK_ROW, dotted, preview_faces, see_through_faces,
    table_wgsl, thin,
};
pub use upload::*;

/// How the model's lines are drawn: as the view's style gives each kind of line, or dotted where
/// faces hide them, in the style's hidden-lines look (the Technical display mode, #164).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    Own,
    Hidden,
}

impl Ink {
    /// The line or circle `shader` as this way of drawing needs it.
    pub(crate) fn shader(self, shader: &str) -> String {
        match self {
            Self::Own => shader.to_owned(),
            Self::Hidden => dotted(shader),
        }
    }
}

/// What each view keeps for itself on the graphics card.
struct ViewSlot {
    uniforms: wgpu::Buffer,
    /// Its camera and its selection table, bound together.
    bind_group: wgpu::BindGroup,
    /// Its own selection table: views of one frame can number different objects, as a sheet and
    /// its details do, and the frame's writes all land before it is drawn, so a table shared by
    /// every view would hold only the last view's (#1003).
    picks: Picks,
    grid: Option<Uploaded<Vertex>>,
    /// Shared between views drawing the same lines: shaded and wireframe views draw edges in
    /// different colours, so there are at most two different ones.
    scene: Option<Arc<Uploaded<Vertex>>>,
    /// Meshes' wires from those lines, drawn as plain one-pixel lines; shared the same way.
    wires: Option<Arc<Uploaded<Vertex>>>,
    /// The hatch patterns' lines on this view's sections (#284).
    section_lines: Option<Uploaded<Vertex>>,
    /// The turns of each big mesh that may be on its silhouette in this view (#824).
    big_runs: Vec<Vec<std::ops::Range<u32>>>,
    /// How this view draws the model.
    style: crate::Style,
}

/// The graphics card's side of the viewport.
pub struct LineRenderer {
    /// Hands Bevy's depth to Curva's lines, for views Bevy draws; made when first needed.
    pub(crate) handover: Option<depth::Handover>,
    grid: wgpu::RenderPipeline,
    /// The model's lines, and whole circles drawn from their centre and axes (#153), each in
    /// their own colours, in ink and dotted behind faces, in [`Ink`] order (#164).
    lines: [wgpu::RenderPipeline; 2],
    /// Meshes' wires as plain one-pixel lines, in the same [`Ink`] order.
    thin_lines: [wgpu::RenderPipeline; 2],
    circle_lines: [wgpu::RenderPipeline; 2],
    /// Silhouettes of curved faces drawn from their turns, where faces hide nothing.
    turn_lines: wgpu::RenderPipeline,
    faces: wgpu::RenderPipeline,
    /// The faces a style makes see-through, drawn over the lines.
    see_through_faces: wgpu::RenderPipeline,
    /// A command's preview, ghosted in every display mode.
    ghost_faces: wgpu::RenderPipeline,
    slots: Vec<ViewSlot>,
    surfaces: Option<Uploaded<MeshVertex>>,
    /// The whole circles, shared by every view drawing the model's lines.
    circles: Option<Uploaded<crate::PlacedCircle>>,
    /// The turns of curved faces, shared the same way.
    turns: Option<Uploaded<crate::PlacedTurn>>,
    /// Big meshes' turns, shared the same way, and what draws them (#824).
    big_turns: big_turns::BigTurnLines,
    /// Meshes' wires drawn from each mesh's points (`mesh_wires.rs`).
    mesh_wires: wires::WireLines,
    overlay: Option<Uploaded<Vertex>>,
    /// The ghosted faces of a command's preview.
    preview_faces: Option<Uploaded<MeshVertex>>,
    /// Draws the viewports through a texture, which glass panels blur.
    pub(crate) compositor: crate::glass::Compositor,
    /// The graphics card's timer for the benchmark, once asked for and if the card has one.
    timer: Option<crate::timer::GpuTimer>,
    /// Draws outlines of curved shapes from the depth picture (#182).
    outliner: crate::outline::Outliner,
    /// The bindings every view uses, kept to bind a view again when its selection table grows.
    layout: wgpu::BindGroupLayout,
    /// The largest block one upload is split into ([`CHUNK_BYTES`]; smaller in tests).
    chunk_bytes: u64,
}

struct PipelineParts<'a> {
    label: &'static str,
    shader: &'a str,
    stride: u64,
    attributes: &'a [wgpu::VertexAttribute],
    topology: wgpu::PrimitiveTopology,
    bias: wgpu::DepthBiasState,
    /// See-through: blended over what is already drawn, and not hiding what comes after.
    see_through: bool,
    /// Drawn only where something nearer is already drawn, writing no depth: hidden lines, for
    /// the Technical display mode (#164).
    behind: bool,
    /// Whether the buffer is read once per instance (a segment) rather than per vertex.
    per_instance: bool,
    /// Blended over what is already drawn while still hiding what comes after: lines, whose
    /// edges fade out (spec `display-pipeline.md` §2.5).
    smooth: bool,
}

fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    parts: &PipelineParts<'_>,
) -> wgpu::RenderPipeline {
    pipeline_reading(device, format, layout, parts, &[])
}

/// As [`pipeline`], reading `more` buffers after the first, such as a mesh's placement.
fn pipeline_reading(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    parts: &PipelineParts<'_>,
    more: &[wgpu::VertexBufferLayout<'_>],
) -> wgpu::RenderPipeline {
    let first = wgpu::VertexBufferLayout {
        array_stride: parts.stride,
        step_mode: if parts.per_instance {
            wgpu::VertexStepMode::Instance
        } else {
            wgpu::VertexStepMode::Vertex
        },
        attributes: parts.attributes,
    };
    let buffers: Vec<Option<wgpu::VertexBufferLayout<'_>>> = std::iter::once(first)
        .chain(more.iter().cloned())
        .map(Some)
        .collect();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(parts.label),
        source: wgpu::ShaderSource::Wgsl(parts.shader.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(parts.label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: (parts.see_through || parts.smooth)
                    .then_some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: parts.topology,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(!parts.see_through && !parts.behind),
            depth_compare: Some(if parts.behind {
                wgpu::CompareFunction::Greater
            } else {
                wgpu::CompareFunction::LessEqual
            }),
            stencil: wgpu::StencilState::default(),
            bias: parts.bias,
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl LineRenderer {
    /// Prepares the drawing programs for a target image format, drawn with a depth buffer in
    /// [`DEPTH_FORMAT`].
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = Self::camera_layout(device);
        let slots = (0..VIEW_SLOTS + DETAIL_SLOTS)
            .map(|_| {
                let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("curva camera"),
                    size: UNIFORM_SIZE,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let picks = Picks::new(device, 1);
                let bind_group = bind_view(device, &layout, &uniforms, &picks);
                ViewSlot {
                    uniforms,
                    bind_group,
                    picks,
                    grid: None,
                    scene: None,
                    wires: None,
                    section_lines: None,
                    big_runs: Vec::new(),
                    style: crate::Style::wireframe(),
                }
            })
            .collect();
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("curva drawing"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let (grid, lines, thin_lines) = Self::line_pipelines(device, format, &pipeline_layout);
        let face = |label, shader, see_through| {
            Self::face_pipeline(device, format, &pipeline_layout, label, shader, see_through)
        };
        let faces = face("curva faces", FACE_SHADER, false);
        let (see_through, preview) = (see_through_faces(), preview_faces());
        let see_through_faces = face("curva see-through faces", &see_through, true);
        let ghost_faces = face("curva preview faces", &preview, true);
        let big_turns = big_turns::BigTurnLines::new(device, format, &layout);
        let mesh_wires = wires::WireLines::new(device, format, &pipeline_layout);
        let circle = |ink| circles::circle_pipeline(device, format, &pipeline_layout, ink);
        Self {
            grid,
            lines,
            thin_lines,
            circle_lines: [Ink::Own, Ink::Hidden].map(circle),
            turn_lines: turns::turn_pipeline(device, format, &pipeline_layout),
            faces,
            see_through_faces,
            ghost_faces,
            timer: None,
            chunk_bytes: CHUNK_BYTES,
            outliner: crate::outline::Outliner::new(device, format),
            handover: None,
            layout,
            slots,
            surfaces: None,
            circles: None,
            turns: None,
            big_turns,
            mesh_wires,
            overlay: None,
            preview_faces: None,
            compositor: crate::glass::Compositor::new(device, format),
        }
    }

    /// What every drawing reads: the camera and the selection table.
    fn camera_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("curva camera"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // The selection table (`table_wgsl`).
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        })
    }

    /// The grid's pipeline, and the model lines' as their style gives them, and dotted where faces
    /// hide them (Technical's hidden lines).
    fn line_pipelines(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        pipeline_layout: &wgpu::PipelineLayout,
    ) -> (
        wgpu::RenderPipeline,
        [wgpu::RenderPipeline; 2],
        [wgpu::RenderPipeline; 2],
    ) {
        let grid = pipeline(
            device,
            format,
            pipeline_layout,
            &PipelineParts {
                label: "curva grid",
                shader: GRID_SHADER,
                stride: LINE_VERTEX_SIZE,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                topology: wgpu::PrimitiveTopology::LineList,
                bias: wgpu::DepthBiasState::default(),
                // Writes no depth, so model lines lying on it always draw over it. Blending at full
                // strength changes nothing else.
                see_through: true,
                per_instance: false,
                smooth: false,
                behind: false,
            },
        );
        // Thin: plain one-pixel lines (meshes' wires), which may take no depth bias; they still
        // show on their own faces (`pilot/tests/wires.rs`).
        let segments = |label, ink: Ink, one_pixel: bool| {
            let shader = ink.shader(LINE_SHADER);
            let shader = if one_pixel { thin(&shader) } else { shader };
            pipeline(
                device,
                format,
                pipeline_layout,
                &PipelineParts {
                    label,
                    shader: &format!("{}{}", table_wgsl(), shader),
                    stride: SEGMENT_SIZE,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32x3, 2 => Float32, 6 => Uint32,
                        3 => Float32x3, 4 => Float32x3, 5 => Float32, 7 => Uint32
                    ],
                    topology: if one_pixel {
                        wgpu::PrimitiveTopology::LineList
                    } else {
                        wgpu::PrimitiveTopology::TriangleList
                    },
                    // Pulled a little toward the camera, so a line wins over a face or grid at its own depth.
                    bias: if one_pixel {
                        wgpu::DepthBiasState::default()
                    } else {
                        LINE_DEPTH_BIAS
                    },
                    see_through: false,
                    per_instance: true,
                    smooth: !one_pixel,
                    behind: ink == Ink::Hidden,
                },
            )
        };
        let lines = [
            segments("curva lines", Ink::Own, false),
            segments("curva hidden lines", Ink::Hidden, false),
        ];
        let thin_lines = [
            segments("curva wires", Ink::Own, true),
            segments("curva hidden wires", Ink::Hidden, true),
        ];
        (grid, lines, thin_lines)
    }

    /// A pipeline shading faces with `shader`, which reads the selection table.
    fn face_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        pipeline_layout: &wgpu::PipelineLayout,
        label: &'static str,
        shader: &str,
        see_through: bool,
    ) -> wgpu::RenderPipeline {
        let face_attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Uint32
        ];
        pipeline(
            device,
            format,
            pipeline_layout,
            &PipelineParts {
                label,
                shader: &format!("{}{shader}", table_wgsl()),
                stride: FACE_VERTEX_SIZE,
                attributes: &face_attributes,
                topology: wgpu::PrimitiveTopology::TriangleList,
                bias: FACE_DEPTH_BIAS,
                see_through,
                per_instance: false,
                smooth: false,
                behind: false,
            },
        )
    }

    /// Turns the glass blur on or off; off where the graphics card is a software one, so glass
    /// panels show their tint alone.
    pub fn set_blur(&mut self, on: bool) {
        self.compositor.blur = on;
    }

    /// Starts or stops timing the viewports on the graphics card, for the benchmark. Returns
    /// whether the card has a timer; without one nothing is measured.
    pub fn time_gpu(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, on: bool) -> bool {
        if self.timer.is_none() {
            self.timer = crate::timer::GpuTimer::new(device, queue);
        }
        match &mut self.timer {
            Some(timer) => {
                timer.switch(on);
                true
            }
            None => false,
        }
    }

    /// The graphics card's average time per frame for drawing the viewports, in milliseconds,
    /// since [`Self::time_gpu`] switched timing on; `None` before any reading has come back.
    #[must_use]
    pub fn gpu_frame_ms(&self) -> Option<f64> {
        self.timer.as_ref()?.per_frame_ms()
    }

    /// Writes view `slot`'s selection table again when its numbered objects or its selection
    /// changed: one byte per object, so even a large scene's table is a small, quick copy. Each
    /// view writes its own, as a sheet's details number other objects than the sheet (#1003).
    fn update_picks(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: usize,
        (objects, selection): (&Arc<Vec<u64>>, &Arc<Vec<u64>>),
    ) {
        let Some(view) = self.slots.get_mut(slot) else {
            return;
        };
        let held = &view.picks;
        let same = Arc::ptr_eq(&held.objects, objects) && Arc::ptr_eq(&held.selection, selection);
        // With nothing selected, before or now, the table is all zeros either way, as a detail's
        // always is.
        if same || (selection.is_empty() && held.selection.is_empty()) {
            return;
        }
        let rows = (objects.len() as u32).div_ceil(PICK_ROW).max(1);
        if rows > view.picks.rows {
            // Grown with room to spare, so a model growing object by object rarely binds again;
            // only this view is bound again.
            view.picks = Picks::new(device, rows.next_power_of_two());
            view.bind_group = bind_view(device, &self.layout, &view.uniforms, &view.picks);
        }
        let bytes = table_bytes(view.picks.rows, objects, selection);
        view.picks.write(queue, &bytes);
        view.picks.objects = Arc::clone(objects);
        view.picks.selection = Arc::clone(selection);
    }

    /// Sends one view's camera and grid, and anything that changed, to the graphics card.
    fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        drawing: &Drawing,
        pixel: [f32; 3],
    ) {
        // Before the view's own bindings are used: growing its table binds it again.
        let lists = (&drawing.objects, &drawing.selection);
        self.update_picks(device, queue, drawing.slot, lists);
        let Some(slot) = self.slots.get_mut(drawing.slot) else {
            return;
        };
        queue.write_buffer(
            &slot.uniforms,
            0,
            &uniform_bytes(
                &drawing.matrix,
                drawing.light,
                pixel,
                &drawing.clips,
                (
                    &drawing.style,
                    crate::view_style::distance_plane(&drawing.camera),
                ),
            ),
        );
        slot.style = drawing.style;
        let chunk = self.chunk_bytes;
        if stale(slot.grid.as_ref(), &drawing.grid) {
            slot.grid = Some(upload(
                device,
                queue,
                &drawing.grid,
                line_bytes,
                LINE_VERTEX_SIZE,
                2,
                chunk,
            ));
        }
        if stale(slot.section_lines.as_ref(), &drawing.section_lines) {
            let (lines, size) = (&drawing.section_lines, LINE_VERTEX_SIZE);
            slot.section_lines = Some(upload(device, queue, lines, line_bytes, size, 2, chunk));
        }
        if stale(slot.scene.as_deref(), &drawing.scene) {
            self.update_scene(device, queue, drawing);
        }
        self.update_shared(device, queue, drawing);
    }

    /// Sends the view's model lines, or shares the copy another view showing the same lines has
    /// already sent.
    fn update_scene(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, drawing: &Drawing) {
        let chunk = self.chunk_bytes;
        let shared = self.slots.iter().find_map(|other| {
            let held = other.scene.as_ref()?;
            Arc::ptr_eq(&held.source, &drawing.scene)
                .then(|| (Arc::clone(held), other.wires.clone()))
        });
        let (scene, wires) = shared.unwrap_or_else(|| {
            // Both are known by the lines they came from, so a view with the same lines shares
            // them and an unchanged view sends nothing.
            let send = |lines: &Arc<Vec<Vertex>>| {
                let mut sent = upload(device, queue, lines, line_bytes, LINE_VERTEX_SIZE, 2, chunk);
                sent.source = Arc::clone(&drawing.scene);
                Arc::new(sent)
            };
            match apart_wires(&drawing.scene) {
                Some((lines, wires)) => (send(&Arc::new(lines)), Some(send(&Arc::new(wires)))),
                None => (send(&drawing.scene), None),
            }
        });
        if let Some(slot) = self.slots.get_mut(drawing.slot) {
            slot.scene = Some(scene);
            slot.wires = wires;
        }
    }

    /// Sends the faces, overlay and preview faces, if they changed. The views of one frame share
    /// these, so only the first of them uploads.
    fn update_shared(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, drawing: &Drawing) {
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

    /// Whether this view's depth picture holds surfaces to find outlines in (#182): shaded, not
    /// ghosted (ghosted faces write no depth), with faces to show: Curva's own, or with `shapes`,
    /// shapes Bevy draws (#828: a model of solids alone drew no outlines on Bevy's views).
    fn outlines_wanted(&self, slot: usize, shapes: bool) -> bool {
        self.slots.get(slot).is_some_and(|slot| {
            slot.style.solid()
                && slot.style.outlines.shown
                && (shapes || self.surfaces.as_ref().is_some_and(|faces| faces.count > 0))
        })
    }

    /// Draws faces with `pipeline`, block by block.
    fn draw_faces(
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        faces: &Uploaded<MeshVertex>,
    ) {
        pass.set_pipeline(pipeline);
        for (buffer, count) in &faces.chunks {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..*count, 0..1);
        }
    }

    /// The first part of a view: the grid and solid surfaces. The outline pass reads the depth
    /// they leave before lines are drawn over them, so lines never count as outlines.
    fn draw_under(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        let Some(slot) = self.slots.get(slot) else {
            return;
        };
        pass.set_bind_group(0, &slot.bind_group, &[]);
        let faces = self.surfaces.as_ref().filter(|faces| faces.count > 0);
        // The grid goes first, writing no depth, so whatever lies on it or near it draws over
        // it, as in Rhino; drawn after faces, it showed through faces lying exactly on it.
        Self::grid_lines(pass, &self.grid, slot);
        // Opaque faces go next and hide the lines behind them, each kind as the style says.
        if slot.style.solid()
            && let Some(faces) = faces
        {
            Self::draw_faces(pass, &self.faces, faces);
        }
    }

    /// The colour of the outlines of curved shapes in view `slot` (#182), and how many pixels
    /// wide they draw on a screen with `per_mm` pixels to a millimetre, as its style's Outlines
    /// layer says, with how thick for each kind of object.
    fn outline_look(&self, slot: usize, per_mm: f32) -> crate::outline::Ink {
        let look = self
            .slots
            .get(slot)
            .map_or(crate::OutlineLook::EDGES, |slot| slot.style.outlines);
        (look.colour, look.pixels(per_mm), look.kinds)
    }
    /// Whether view `slot` has a grid to draw.
    fn grid_wanted(&self, slot: usize) -> bool {
        self.slots
            .get(slot)
            .and_then(|slot| slot.grid.as_ref())
            .is_some_and(|grid| grid.count > 0)
    }

    /// A view's grid alone, on a view Bevy drew, before its outlines: the grid's shader puts it
    /// at the far end of the depth, so it shows only where the depth Bevy handed over is empty,
    /// and whatever lies on or near it covers it, as in [`Self::draw_under`] (#344).
    fn draw_grid(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        if let Some(slot) = self.slots.get(slot) {
            pass.set_bind_group(0, &slot.bind_group, &[]);
            Self::grid_lines(pass, &self.grid, slot);
        }
    }

    /// The grid's lines, a pixel wide; the model's lines have their own widths.
    fn grid_lines(
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        slot: &ViewSlot,
    ) {
        if let Some(grid) = slot.grid.as_ref().filter(|lines| lines.count > 0) {
            pass.set_pipeline(pipeline);
            for (buffer, count) in &grid.chunks {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..*count, 0..1);
            }
        }
    }

    /// The second part of a view, after the outline pass: lines, ghosted surfaces, previews.
    fn draw_over(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        let Some(slot) = self.slots.get(slot) else {
            return;
        };
        pass.set_bind_group(0, &slot.bind_group, &[]);
        let faces = self.surfaces.as_ref().filter(|faces| faces.count > 0);
        // The model's lines take each kind's look from the view's style, and a style with hidden
        // lines draws them dotted where faces hide them; previews and markers (the overlay) are
        // drawn as given.
        let mut inks = vec![Ink::Own];
        if slot.style.hidden_lines {
            inks.push(Ink::Hidden);
        }
        for ink in inks {
            if let Some(scene) = slot.scene.as_deref() {
                Self::draw_segments(pass, &self.lines[ink as usize], scene);
            }
            if let Some(wires) = slot.wires.as_deref() {
                Self::draw_thin(pass, &self.thin_lines[ink as usize], wires);
            }
            self.mesh_wires.draw(pass, ink);
            if let Some(circles) = self.circles.as_ref() {
                circles::draw_circles(pass, &self.circle_lines[ink as usize], circles);
            }
        }
        if let Some(lines) = slot.section_lines.as_ref() {
            Self::draw_segments(pass, &self.lines[Ink::Own as usize], lines);
        }
        // Where faces hide nothing, curved ones show their silhouettes as lines, as in Rhino.
        if !slot.style.solid() {
            if let Some(turns) = self.turns.as_ref() {
                turns::draw_turns(pass, &self.turn_lines, turns);
            }
            self.big_turns.draw(pass, &slot.big_runs);
        }
        // Ghosted faces go over the lines, so lines behind a face show through it, dimmed,
        // while lines on its near side stay in front.
        if slot.style.see_through()
            && let Some(faces) = faces
        {
            Self::draw_faces(pass, &self.see_through_faces, faces);
        }
        // A command's solid preview is ghosted in every display mode, over the model.
        if let Some(preview) = self.preview_faces.as_ref().filter(|faces| faces.count > 0) {
            Self::draw_faces(pass, &self.ghost_faces, preview);
        }
        if let Some(overlay) = self.overlay.as_ref() {
            Self::draw_segments(pass, &self.lines[Ink::Own as usize], overlay);
        }
    }

    /// Draws meshes' wires as plain lines with `pipeline`, one instance a segment, its two ends.
    fn draw_thin(
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        lines: &Uploaded<Vertex>,
    ) {
        pass.set_pipeline(pipeline);
        for (buffer, count) in &lines.chunks {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..2, 0..count / 2);
        }
    }

    /// Draws lines as quads with `pipeline`, one instance a segment, block by block.
    fn draw_segments(
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        lines: &Uploaded<Vertex>,
    ) {
        if lines.count < 2 {
            return;
        }
        pass.set_pipeline(pipeline);
        for (buffer, count) in &lines.chunks {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..SEGMENT_CORNERS, 0..count / 2);
        }
    }
}

#[cfg(test)]
mod face_tests;
#[cfg(test)]
mod kind_tests;
#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod pattern_tests;
#[cfg(test)]
mod priority_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod wire_tests;
