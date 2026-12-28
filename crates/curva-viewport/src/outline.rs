//! Outlines of curved shapes (#182; spec `views-and-styles.md` §4.1): a pass over the depth
//! picture, after surfaces are drawn and before lines, marking where the depth jumps: the rim of
//! a sphere, the sides of a cylinder, one object in front of another.
//!
//! The test: for each pixel and each of the four directions, the depth a step further on is
//! compared with where the surface's own slope would carry it. Depth values in a perspective or
//! flat view change evenly across any flat surface on screen, so a flat surface seen at however
//! steep an angle never counts; a jump well past the slope does. The outline is drawn on the near
//! side of the jump, as wide as the view's style says, so it sits on the object, not on what is
//! behind it.
//! (Depth discontinuities as outlines: Saito and Takahashi, "Comprehensible rendering of 3-D
//! shapes", SIGGRAPH 1990.)

use egui_wgpu::wgpu;

/// Whether the backend can read the depth picture in the outline pass (not OpenGL). Set once by the
/// app at start, from the adapter it chose; the pass is skipped where it cannot.
static SUPPORTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Says whether the outline pass can be made on this backend.
pub fn set_supported(on: bool) {
    SUPPORTED.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn supported() -> bool {
    SUPPORTED.load(std::sync::atomic::Ordering::Relaxed)
}

/// How far back, as a share of the distance, the depth must step to count as an outline.
const JUMP: f32 = 0.01;

const SHADER: &str = "
// How much ink a pixel beside the outline takes: on one side of it, and in the notch of a step.
const EDGE_SIDE: f32 = 0.2;
const EDGE_NOTCH: f32 = 0.55;
@group(0) @binding(0) var depth: texture_depth_2d;
// The ink, and in its alpha the width; how thick each kind's outlines draw (0 not at all, 1 as
// the style says, 2 twice as thick) for objects drawn as given, surfaces and solids, meshes and
// SubDs; and where the view starts in `kinds`' own pixels, and in z whether `kinds` is there.
struct Look { colour: vec4<f32>, factors: vec4<f32>, origin: vec4<f32> };
@group(0) @binding(1) var<uniform> look: Look;
// The kind of object each pixel shows, marked in the alpha of Bevy's picture of the view
// (`kind_mark`); without one, everything outlines as objects drawn as given.
@group(0) @binding(2) var kinds: texture_2d<f32>;

@vertex fn vertex_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // One triangle covering the view.
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}

fn depth_at(p: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth));
    return textureLoad(depth, clamp(p, vec2<i32>(0), size - 1), 0);
}

// How thick the outline on the object at `p` draws, from the kind its surface marked: the marks
// are 1, 0.75, 0.5 and 0.25 (`kind_mark`), read to the nearest, except that a pixel only partly
// covered by an object (its smoothed edge) counts as that object unless nearly all background.
fn factor_at(p: vec2<i32>) -> i32 {
    let size = vec2<i32>(textureDimensions(kinds));
    let at = clamp(p - vec2<i32>(look.origin.xy), vec2<i32>(0), size - 1);
    let mark = textureLoad(kinds, at, 0).a;
    var factor = look.factors.w;
    if (look.origin.z < 0.5 || mark >= 0.95) {
        factor = look.factors.x;
    } else if (mark >= 0.625) {
        factor = look.factors.y;
    } else if (mark >= 0.375) {
        factor = look.factors.z;
    }
    return i32(factor + 0.5);
}

// Whether the depth jumps between `a` and `b`, further than the slope from `before` to `a`
// carries on: `b` lies well behind where the surface through `before` and `a` would be. One
// minus a depth value goes as one over the distance, so the jump is also measured against it:
// it must be a real step back in distance (a few hundredths of the distance), not the stored
// depth's limited precision, which grows with distance.
fn jumps(before: f32, a: f32, b: f32) -> bool {
    // Against the empty background every step is an outline, however steeply the surface
    // turns away just before it (a sphere's rim seen straight on).
    if (b >= 1.0) { return a < 1.0; }
    let slope = a - before;
    let past = (b - a) - slope;
    let near = max(1.0 - a, 0.000001);
    return past > 4.0 * abs(slope) && past > JUMP * near;
}

// Whether the outline, `wide` pixels wide, covers pixel `p`.
fn outline_at(p: vec2<i32>, wide: i32) -> bool {
    // Only on objects: the background is never outlined, the object beside it is.
    if (depth_at(p) >= 1.0) { return false; }
    // Ending in a return: DirectX 12's older shader compiler (FXC) refuses to unroll a loop that
    // leaves early, and does not count `discard` as leaving the function. Curva must run there
    // (Windows CI caught both).
    return near_step(p, vec2<i32>(1, 0), wide) || near_step(p, vec2<i32>(-1, 0), wide)
        || near_step(p, vec2<i32>(0, 1), wide) || near_step(p, vec2<i32>(0, -1), wide);
}

@fragment fn fragment_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    // How many pixels wide the outlines are, in the look's alpha: one for Shaded, two, as wide as
    // the default line, for most; three for the Massing display mode's profiles (#551).
    let wide = clamp(i32(look.colour.a + 0.5), 1, MOST_PIXELS);
    if (outline_at(p, wide)) { return vec4<f32>(look.colour.rgb, 1.0); }
    // Smooth edges (spec `display-pipeline.md` §2.5): a pixel beside the outline takes a little
    // of its ink, and more in the notch of a step, where it touches the outline on two sides, so
    // a slanting or round outline reads as a smooth line rather than a staircase.
    let touching = u32(outline_at(p + vec2<i32>(1, 0), wide))
        + u32(outline_at(p - vec2<i32>(1, 0), wide))
        + u32(outline_at(p + vec2<i32>(0, 1), wide))
        + u32(outline_at(p - vec2<i32>(0, 1), wide));
    if (touching == 0u) { discard; }
    return vec4<f32>(look.colour.rgb, select(EDGE_SIDE, EDGE_NOTCH, touching > 1u));
}

// Whether a step back lies within `wide` pixels of `p` in direction `step`: between `p` and
// the next pixel, between the next and the one after, and so on. The loop runs its full length
// and never leaves early, for FXC (above).
fn near_step(p: vec2<i32>, step: vec2<i32>, wide: i32) -> bool {
    // As wide as the kind of object on the near side says, read a pixel further in, clear of the
    // smoothed edge where the object and what lies behind it mix.
    let far = wide * factor_at(p - step);
    var found = false;
    var before = depth_at(p - step);
    var here = depth_at(p);
    for (var k = 0; k < MOST_PIXELS; k = k + 1) {
        let next = depth_at(p + step * (k + 1));
        found = found || (k < far && jumps(before, here, next));
        before = here;
        here = next;
    }
    return found;
}";

/// The mark a surface of `kind` leaves in the alpha of Bevy's picture, for the outline pass to
/// draw each kind's outlines as the style says (#828): 1 for objects drawn as given, as an
/// opaque picture holds everywhere (Bevy's previews too), then a quarter less for each kind.
pub(crate) fn kind_mark(kind: crate::FaceKind) -> f32 {
    match kind {
        crate::FaceKind::Given | crate::FaceKind::Annotation => 1.0,
        crate::FaceKind::Nurbs => 0.75,
        crate::FaceKind::Mesh => 0.5,
        crate::FaceKind::Subd => 0.25,
    }
}

/// How the outlines draw: their ink, how many pixels wide (one to
/// [`crate::MOST_OUTLINE_PIXELS`]), and how thick for surfaces and solids, meshes and SubDs
/// ([`crate::OutlineLook::kinds`]).
pub(crate) type Ink = ([f32; 3], u32, [f32; 3]);

/// Draws outlines from a view's depth picture onto its colour picture.
pub(crate) struct Outliner {
    pipeline: Option<wgpu::RenderPipeline>,
    layout: wgpu::BindGroupLayout,
    look: wgpu::Buffer,
    /// One pixel bound where no picture marks the kinds, and not read then.
    no_kinds: wgpu::TextureView,
}

/// What the outline pass reads: the depth picture, the look, and the kinds of object.
fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("curva outlines"),
        entries: &[
            texture(0, wgpu::TextureSampleType::Depth),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            texture(2, wgpu::TextureSampleType::Float { filterable: false }),
        ],
    })
}

impl Outliner {
    /// Prepares the pass for a colour picture in `format`.
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = bind_layout(device);
        // Depth is read as a texture the OpenGL translation cannot load (textureLoad from a depth
        // texture), so where the backend is OpenGL no outline pass is made: objects draw without outlines.
        let pipeline = supported().then(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("curva outlines"),
                source: wgpu::ShaderSource::Wgsl(
                    SHADER
                        .replace("JUMP", &format!("{JUMP:?}"))
                        .replace("MOST_PIXELS", &crate::MOST_OUTLINE_PIXELS.to_string())
                        .into(),
                ),
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("curva outlines"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("curva outlines"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let look = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("curva outlines look"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let no_kinds = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("curva outlines no kinds"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            pipeline,
            layout,
            look,
            no_kinds,
        }
    }

    /// Draws the outlines found in `depth` onto `colour` as `ink` says, within the view's area
    /// `[x, y, width, height]` in pixels; each kind as thick as the ink says where `kinds`, Bevy's
    /// picture of the view (its top left at the area's), marks the kind of each pixel, and all
    /// as objects drawn as given without it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        [colour, depth]: [&wgpu::TextureView; 2],
        kinds: Option<&wgpu::TextureView>,
        area: [f32; 4],
        (ink, pixels, factors): Ink,
    ) {
        let [nurbs, mesh, subd] = factors;
        let bytes: Vec<u8> = ink
            .iter()
            .chain(&[
                pixels as f32,
                1.0,
                nurbs,
                mesh,
                subd,
                area[0],
                area[1],
                if kinds.is_some() { 1.0 } else { 0.0 },
                0.0,
            ])
            .flat_map(|value| value.to_le_bytes())
            .collect();
        queue.write_buffer(&self.look, 0, &bytes);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("curva outlines"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.look.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(kinds.unwrap_or(&self.no_kinds)),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("curva outlines"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: colour,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let [x, y, width, height] = area;
        pass.set_viewport(x, y, width, height, 0.0, 1.0);
        pass.set_scissor_rect(x as u32, y as u32, width as u32, height as u32);
        let Some(pipeline) = self.pipeline.as_ref() else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
