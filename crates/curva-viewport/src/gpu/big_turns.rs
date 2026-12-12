//! Drawing big meshes' silhouettes (#824): each mesh's points are held once, in a texture, and
//! each turn is one instance of four vertex numbers into it. A texture, not a storage buffer, so
//! the OpenGL fallback reads it too, as it does the selection table.

use std::ops::Range;
use std::sync::Arc;

use egui_wgpu::wgpu;
use rayon::prelude::*;

use super::shaders::{BIG_TURN_SHADER, table_wgsl};
use super::{CHUNK_BYTES, LINE_DEPTH_BIAS, PipelineParts, SEGMENT_CORNERS, pipeline};
use crate::PlacedBigTurns;
use crate::big_turns::eye_of;

/// Texels in a row of a mesh's points. The first row says how the mesh draws ([`header_bytes`]);
/// its points follow.
pub(crate) const POINT_ROW: u32 = 4096;

/// The bytes of a turn's four vertex numbers.
const TURN_SIZE: u64 = 16;

/// A mesh's turns on the graphics card.
struct Held {
    source: PlacedBigTurns,
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    /// The turns, in blocks of [`CHUNK_BYTES`].
    chunks: Vec<wgpu::Buffer>,
}

/// Every big mesh's turns on the graphics card, and what draws them.
pub(crate) struct BigTurnLines {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    held: Vec<Option<Held>>,
    source: Arc<Vec<PlacedBigTurns>>,
}

impl BigTurnLines {
    /// The pipeline, reading the view's bindings (`view_layout`) and then the mesh's points.
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        view_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("curva big silhouettes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("curva big silhouettes"),
            bind_group_layouts: &[Some(view_layout), Some(&layout)],
            immediate_size: 0,
        });
        let row = format!("const POINT_ROW: u32 = {POINT_ROW}u;\n");
        let parts = PipelineParts {
            label: "curva big silhouettes",
            shader: &format!("{}{row}{BIG_TURN_SHADER}", table_wgsl()),
            stride: TURN_SIZE,
            attributes: &wgpu::vertex_attr_array![0 => Uint32x4],
            topology: wgpu::PrimitiveTopology::TriangleList,
            bias: LINE_DEPTH_BIAS,
            see_through: false,
            per_instance: true,
            smooth: true,
            behind: false,
        };
        Self {
            pipeline: pipeline(device, format, &pipeline_layout, &parts),
            layout,
            held: Vec::new(),
            source: Arc::default(),
        }
    }

    /// Whether the big meshes' turns held are those of `wanted`, a view's: a sheet drawn again over its
    /// details finds its details' held (#1030).
    pub(crate) fn holds(&self, wanted: &Arc<Vec<PlacedBigTurns>>) -> bool {
        Arc::ptr_eq(&self.source, wanted)
    }

    /// Sends the meshes' turns that are not on the card yet, and lets go of those not `wanted`.
    /// A mesh moved from the scene's origin, recoloured or renumbered keeps its points and turns.
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        wanted: &Arc<Vec<PlacedBigTurns>>,
    ) {
        if Arc::ptr_eq(&self.source, wanted) {
            return;
        }
        let mut earlier: Vec<Held> = std::mem::take(&mut self.held)
            .into_iter()
            .flatten()
            .collect();
        let found: Vec<Option<Held>> = wanted
            .iter()
            .map(|placed| {
                let same = |held: &Held| Arc::ptr_eq(&held.source.turns, &placed.turns);
                let at = earlier.iter().position(same)?;
                let mut held = earlier.swap_remove(at);
                if held.source != *placed {
                    held.source = placed.clone();
                    write_rows(queue, &held.texture, 0, &header_bytes(placed));
                }
                Some(held)
            })
            .collect();
        // Those no longer wanted go first, making room.
        drop(earlier);
        self.held = found
            .into_iter()
            .zip(wanted.iter())
            .map(|(held, placed)| held.or_else(|| self.send(device, queue, placed)))
            .collect();
        self.source = Arc::clone(wanted);
    }

    /// Puts a mesh's points and turns on the card; `None` when it has none, or more points than a
    /// texture holds (33 million).
    fn send(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        placed: &PlacedBigTurns,
    ) -> Option<Held> {
        let (points, turns) = (&placed.turns.points, &placed.turns.turns);
        let height = 1 + u32::try_from(points.len()).ok()?.div_ceil(POINT_ROW);
        if turns.is_empty() || height > device.limits().max_texture_dimension_2d {
            return None;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("curva big mesh points"),
            size: wgpu::Extent3d {
                width: POINT_ROW,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_rows(queue, &texture, 0, &header_bytes(placed));
        // A thousand rows at a time, so a mesh's points are never all copied at once.
        for (index, part) in points.chunks(1024 * POINT_ROW as usize).enumerate() {
            let bytes = part
                .iter()
                .flat_map(|[x, y, z]| [*x, *y, *z, 0.0])
                .flat_map(f32::to_le_bytes)
                .collect();
            write_rows(queue, &texture, 1 + 1024 * index as u32, &filled(bytes));
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("curva big mesh points"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        let chunks = turns
            .chunks((CHUNK_BYTES / TURN_SIZE) as usize)
            .map(|part| {
                let bytes: Vec<u8> = part
                    .iter()
                    .flatten()
                    .flat_map(|v| v.to_le_bytes())
                    .collect();
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("curva big mesh turns"),
                    size: bytes.len() as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                queue.write_buffer(&buffer, 0, &bytes);
                buffer
            })
            .collect();
        Some(Held {
            source: placed.clone(),
            texture,
            bind_group,
            chunks,
        })
    }

    /// For each mesh, the runs of turns the view `matrix` draws ([`crate::big_turns`]).
    pub(crate) fn runs(&self, matrix: &[[f32; 4]; 4]) -> Vec<Vec<Range<u32>>> {
        if self.source.is_empty() {
            return Vec::new();
        }
        let [x, y, z, w] = eye_of(matrix);
        self.source
            .par_iter()
            .map(|placed| {
                let [a, b, c] = placed.offset.map(f64::from);
                placed.turns.runs([x - a * w, y - b * w, z - c * w, w])
            })
            .collect()
    }

    /// Draws each mesh's `runs` of turns; the view's bindings are set already.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, runs: &[Vec<Range<u32>>]) {
        if self.held.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        let per_chunk = (CHUNK_BYTES / TURN_SIZE) as u32;
        for (held, runs) in self.held.iter().zip(runs) {
            let Some(held) = held else { continue };
            pass.set_bind_group(1, &held.bind_group, &[]);
            for (index, buffer) in held.chunks.iter().enumerate() {
                let first = index as u32 * per_chunk;
                let last = first + (buffer.size() / TURN_SIZE) as u32;
                for run in runs {
                    let (start, end) = (run.start.max(first), run.end.min(last));
                    if start < end {
                        // From where the run starts in the buffer, as the OpenGL fallback
                        // cannot start from a later instance.
                        let from = u64::from(start - first) * TURN_SIZE;
                        pass.set_vertex_buffer(0, buffer.slice(from..));
                        pass.draw(0..SEGMENT_CORNERS, 0..end - start);
                    }
                }
            }
        }
    }
}

/// The first row of a mesh's texture: where its middle is and its object's word, then its colour
/// and line width (the default line's).
fn header_bytes(placed: &PlacedBigTurns) -> Vec<u8> {
    let object = super::upload::packed(placed.object, crate::LineKind::MeshEdge as u32);
    let width = crate::line_width(None, false);
    let [x, y, z] = placed.offset.map(f32::to_bits);
    let [r, g, b] = placed.colour.map(f32::to_bits);
    let words = [x, y, z, object, r, g, b, width.to_bits()];
    filled(words.iter().flat_map(|word| word.to_le_bytes()).collect())
}

/// `bytes` with zeros after them to fill the last row.
fn filled(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes.resize(bytes.len().next_multiple_of(POINT_ROW as usize * 16), 0);
    bytes
}

/// Writes whole rows of `bytes` into `texture` from row `from`.
fn write_rows(queue: &wgpu::Queue, texture: &wgpu::Texture, from: u32, bytes: &[u8]) {
    let height = (bytes.len() / (POINT_ROW as usize * 16)) as u32;
    let mut place = texture.as_image_copy();
    place.origin.y = from;
    queue.write_texture(
        place,
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(POINT_ROW * 16),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width: POINT_ROW,
            height,
            depth_or_array_layers: 1,
        },
    );
}
