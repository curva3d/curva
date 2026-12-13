//! Drawing meshes' wires from each mesh's points (`mesh_wires.rs`): a vertex buffer of the points, an
//! index buffer of the wires, and one instance saying where the mesh sits, its colour and its object.
//! They draw as plain one-pixel lines, as before, in the look the view's style gives a mesh's wires.

use std::sync::Arc;

use egui_wgpu::wgpu;
use wgpu::util::DeviceExt;

use super::shaders::{WIRE_SHADER, table_wgsl};
use super::{Ink, PipelineParts, pipeline_reading};
use crate::PlacedWires;

/// The bytes of a point.
const POINT_SIZE: u64 = 12;
/// The bytes of the instance: where the mesh's middle is, its colour and its object word.
const PLACED_SIZE: u64 = 28;

/// A mesh's wires on the graphics card.
struct Held {
    source: PlacedWires,
    points: wgpu::Buffer,
    wires: wgpu::Buffer,
    placed: wgpu::Buffer,
    count: u32,
}

/// Every mesh's wires on the graphics card, and what draws them.
pub(crate) struct WireLines {
    /// In [`Ink`] order: their own look, and dotted where faces hide them.
    pipelines: [wgpu::RenderPipeline; 2],
    held: Vec<Option<Held>>,
    source: Arc<Vec<PlacedWires>>,
}

impl WireLines {
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        pipeline_layout: &wgpu::PipelineLayout,
    ) -> Self {
        let made = |ink: Ink| {
            let shader = format!("{}{}", table_wgsl(), ink.shader(WIRE_SHADER));
            let parts = PipelineParts {
                label: "curva mesh wires",
                shader: &shader,
                stride: POINT_SIZE,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                topology: wgpu::PrimitiveTopology::LineList,
                // Plain one-pixel lines may take no depth bias; they still show on their own faces
                // (`pilot/tests/wires.rs`).
                bias: wgpu::DepthBiasState::default(),
                see_through: false,
                per_instance: false,
                smooth: false,
                behind: ink == Ink::Hidden,
            };
            pipeline_with_placement(device, format, pipeline_layout, &parts)
        };
        Self {
            pipelines: [made(Ink::Own), made(Ink::Hidden)],
            held: Vec::new(),
            source: Arc::default(),
        }
    }

    /// Whether the meshes' wires held are those of `wanted`, a view's: a sheet drawn again over its
    /// details finds its details' held (#1030).
    pub(crate) fn holds(&self, wanted: &Arc<Vec<PlacedWires>>) -> bool {
        Arc::ptr_eq(&self.source, wanted)
    }

    /// Sends the meshes' wires that are not on the card yet, and lets go of those not `wanted`. A
    /// mesh recoloured, renumbered or moved from the scene's origin keeps its points and wires.
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        wanted: &Arc<Vec<PlacedWires>>,
    ) {
        if Arc::ptr_eq(&self.source, wanted) {
            return;
        }
        let mut earlier: Vec<Held> = std::mem::take(&mut self.held)
            .into_iter()
            .flatten()
            .collect();
        let mut kept: Vec<Option<Held>> = Vec::with_capacity(wanted.len());
        for placed in wanted.iter() {
            let same = |held: &Held| Arc::ptr_eq(&held.source.wires, &placed.wires);
            kept.push(earlier.iter().position(same).map(|at| {
                let mut held = earlier.swap_remove(at);
                if held.source != *placed {
                    queue.write_buffer(&held.placed, 0, &placed_bytes(placed));
                    held.source = placed.clone();
                }
                held
            }));
        }
        // Those no longer wanted go first, making room.
        drop(earlier);
        self.held = kept
            .into_iter()
            .zip(wanted.iter())
            .map(|(held, placed)| held.or_else(|| send(device, placed)))
            .collect();
        self.source = Arc::clone(wanted);
    }

    /// Draws every mesh's wires in `ink`; the view's bindings are set already.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, ink: Ink) {
        if self.held.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipelines[ink as usize]);
        for held in self.held.iter().flatten() {
            pass.set_vertex_buffer(0, held.points.slice(..));
            pass.set_vertex_buffer(1, held.placed.slice(..));
            pass.set_index_buffer(held.wires.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..held.count, 0, 0..1);
        }
    }
}

/// Puts a mesh's points and wires on the card; `None` for one too big for a single buffer.
fn send(device: &wgpu::Device, placed: &PlacedWires) -> Option<Held> {
    let most = device.limits().max_buffer_size;
    let (points, wires) = (&placed.wires.points, &placed.wires.wires);
    let point_bytes = points.len() as u64 * POINT_SIZE;
    let wire_bytes = wires.len() as u64 * 8;
    if point_bytes > most || wire_bytes > most || wires.is_empty() {
        return None;
    }
    let buffer = |label, contents: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage: usage | wgpu::BufferUsages::COPY_DST,
        })
    };
    let point_data: Vec<u8> = points
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let wire_data: Vec<u8> = wires
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    Some(Held {
        source: placed.clone(),
        points: buffer("curva mesh points", &point_data, wgpu::BufferUsages::VERTEX),
        wires: buffer("curva mesh wires", &wire_data, wgpu::BufferUsages::INDEX),
        placed: buffer(
            "curva mesh placed",
            &placed_bytes(placed),
            wgpu::BufferUsages::VERTEX,
        ),
        count: u32::try_from(wires.len() * 2).ok()?,
    })
}

/// Where a mesh sits, its colour and its object word, as the instance holds them.
fn placed_bytes(placed: &PlacedWires) -> Vec<u8> {
    let object = super::upload::packed(placed.object, placed.kind as u32);
    let floats = placed.offset.iter().chain(&placed.colour);
    let mut bytes: Vec<u8> = floats.flat_map(|v| v.to_le_bytes()).collect();
    bytes.extend_from_slice(&object.to_le_bytes());
    bytes
}

/// [`super::pipeline`]'s pipeline, reading a second buffer once per draw: the mesh's placement.
fn pipeline_with_placement(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    parts: &PipelineParts<'_>,
) -> wgpu::RenderPipeline {
    let placement = [wgpu::VertexBufferLayout {
        array_stride: PLACED_SIZE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![1 => Float32x3, 2 => Float32x3, 3 => Uint32],
    }];
    pipeline_reading(device, format, layout, parts, &placement)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meshs_placement_takes_its_size_in_bytes() {
        let wires = MeshWiresForTest::ring();
        let placed = PlacedWires {
            wires,
            offset: [1.0, 2.0, 3.0],
            colour: [0.5; 3],
            object: 7,
            kind: crate::LineKind::MeshWire,
        };
        let bytes = placed_bytes(&placed);
        assert_eq!(bytes.len() as u64, PLACED_SIZE);
        let kind = crate::LineKind::MeshWire as u32;
        assert_eq!(&bytes[24..28], &((kind << 24) | 7).to_le_bytes());
    }

    struct MeshWiresForTest;

    impl MeshWiresForTest {
        fn ring() -> Arc<crate::MeshWires> {
            let frame = curva_mesh::Frame::world();
            let mesh = curva_mesh::Mesh::mesh_torus(&frame, 10.0, 3.0, (4, 8));
            Arc::new(crate::MeshWires::of(&mesh).unwrap())
        }
    }
}
