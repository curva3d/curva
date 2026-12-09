//! The Finish layer over each view's whole picture (spec `views-and-styles.md` §2.1, #226):
//! paper grain, a darkened border (vignette) and a soft gradient from the top (wash). Applied as
//! the view is copied from the scene texture to the screen, so it lies over faces, lines and
//! background alike. With all three at nought the copy is the plain one, pixel for pixel.

use crate::FinishLook;
use crate::gpu::{DETAIL_SLOTS, VIEW_SLOTS};

/// Every view slot: the window's views, then sheets' details.
const SLOTS: usize = VIEW_SLOTS + DETAIL_SLOTS;
use egui_wgpu::wgpu;

/// Copies the scene texture to the screen with the view's finish. Colours are as stored, as
/// every colour Curva draws.
const SHADER: &str = "
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var filtered: sampler;
// The view's corners in pixels, then grain, vignette and wash, each 0 to 1.
struct Finish { area: vec4<f32>, amounts: vec4<f32> };
@group(1) @binding(0) var<uniform> finish: Finish;
@vertex fn vertex_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}
// A grain from -0.5 to 0.5 for each pixel, fixed to the view's own pixels.
fn grain_at(p: vec2<f32>) -> f32 {
    var q = fract(floor(p) * vec2<f32>(0.1031, 0.1030));
    q = q + dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x) - 0.5;
}
// Opaque: the alpha of a view Bevy drew holds the kind of object each pixel shows, for the
// outlines (#828).
@fragment fn fragment_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    var colour = textureLoad(scene, vec2<i32>(at.xy), 0).rgb;
    let size = max(finish.area.zw - finish.area.xy, vec2<f32>(1.0));
    let along = clamp((at.xy - finish.area.xy) / size, vec2<f32>(0.0), vec2<f32>(1.0));
    // Wash: towards white from the top, half way at most, gone by the bottom.
    let from_top = 1.0 - along.y;
    colour = mix(colour, vec3<f32>(1.0), finish.amounts.z * 0.5 * from_top * from_top);
    // Vignette: darker towards the corners, by half at most, untouched in the middle.
    let from_middle = length((along - 0.5) * 2.0) / sqrt(2.0);
    colour = colour * (1.0 - finish.amounts.y * 0.5 * smoothstep(0.3, 1.0, from_middle));
    // Grain: lighter and darker specks, a sixth of the range at most.
    colour = colour + finish.amounts.x * 0.16 * grain_at(at.xy - finish.area.xy);
    return vec4<f32>(clamp(colour, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}";

/// The copy to the screen, and each view's finish: one uniform for each view slot, and a last
/// one with no finish for anything else.
pub(crate) struct FinishedCopy {
    pipeline: wgpu::RenderPipeline,
    views: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
}

/// `values` as the graphics card reads them.
fn bytes(values: [f32; 8]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// One view's finish as the shader reads it: its corners in pixels, then the three amounts.
fn uniform(area: [f32; 4], finish: FinishLook) -> [f32; 8] {
    let [x0, y0, x1, y1] = area;
    [
        x0,
        y0,
        x1,
        y1,
        finish.grain,
        finish.vignette,
        finish.wash,
        0.0,
    ]
}

impl FinishedCopy {
    /// The copy for a screen of `format`, reading the scene texture through `scene` (its texture
    /// and sampler).
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        scene: &wgpu::BindGroupLayout,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("curva finish"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let views = (0..=SLOTS)
            .map(|_| {
                let buffer = wgpu::util::DeviceExt::create_buffer_init(
                    device,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("curva finish"),
                        contents: &bytes(uniform([0.0; 4], FinishLook::default())),
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    },
                );
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("curva finish"),
                    layout: &layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                });
                (buffer, group)
            })
            .collect();
        Self {
            pipeline: pipeline(device, format, scene, &layout),
            views,
        }
    }

    /// Sets view slot `slot`'s finish, its corners `area` in the window's pixels.
    pub(crate) fn set(&self, queue: &wgpu::Queue, slot: usize, area: [f32; 4], finish: FinishLook) {
        if let Some((buffer, _)) = self.views.get(slot).filter(|_| slot < SLOTS) {
            queue.write_buffer(buffer, 0, &bytes(uniform(area, finish)));
        }
    }

    /// Copies view slot `slot` to the screen with its finish, inside egui's pass, which keeps to
    /// the view's place.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        scene: &wgpu::BindGroup,
        slot: usize,
    ) {
        let group = &self.views[slot.min(SLOTS)].1;
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, scene, &[]);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The copy's pipeline, drawn in egui's pass, which has the window's depth buffer.
fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    scene: &wgpu::BindGroupLayout,
    finish: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("curva finish"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("curva finish"),
        bind_group_layouts: &[Some(scene), Some(finish)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("curva finish"),
        layout: Some(&layout),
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
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: crate::gpu::DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests;
