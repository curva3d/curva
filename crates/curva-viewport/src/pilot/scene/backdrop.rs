//! Curva's own background behind a view Bevy draws: a flat, unlit square just inside the farthest
//! distance, shaded from the style's top colour to its bottom one, and, for a paper background
//! (spec `views-and-styles.md` §2.1), the grain the style asks for behind the model (#226).

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::PrimitiveTopology,
    prelude::*,
};

use super::super::clip::{Clipping, CurvaMaterial};
use crate::Drawing;

/// Bands the backdrop's gradient is made of; Curva's background blends the colours as stored,
/// so each band's colour is worked out that way, and Bevy only blends within a thin band.
const BACKDROP_BANDS: usize = 32;

/// Curva's background behind one view: what it was made with, and its material, which carries
/// the paper background's grain.
pub(super) struct Backdrop {
    entity: Entity,
    material: Handle<CurvaMaterial>,
    /// The two colours the backdrop's mesh was made with.
    colours: Option<(epaint::Color32, epaint::Color32)>,
    /// The paper background's grain the material last carried.
    grain: Option<f32>,
}

impl Backdrop {
    /// Makes this view's background on `layer`, with no colour yet. Its square stays
    /// unplaced until `show`.
    pub(super) fn new(world: &mut World, layer: RenderLayers) -> Self {
        // The same extended surface as the faces, so it can carry the paper background's grain
        // (`clip.wesl`'s `paper`); its kind mark stays 1, as Bevy's opaque standard material left
        // it.
        let material = world
            .resource_mut::<Assets<CurvaMaterial>>()
            .add(CurvaMaterial {
                base: StandardMaterial {
                    base_color: Color::WHITE,
                    unlit: true,
                    ..default()
                },
                extension: Clipping {
                    kind: Vec4::ONE,
                    ..Clipping::default()
                },
            });
        let entity = world
            .spawn((
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                layer,
                NotShadowCaster,
                NotShadowReceiver,
            ))
            .id();
        Self {
            entity,
            material,
            colours: None,
            grain: None,
        }
    }

    /// Brings the background up to `drawing`: its colours and place, and the paper background's
    /// grain (`drawing.style.paper_grain`).
    pub(super) fn show(&mut self, world: &mut World, drawing: &Drawing) {
        let colours = (drawing.background, drawing.background_low);
        if self.colours != Some(colours) {
            self.colours = Some(colours);
            let mesh = world
                .resource_mut::<Assets<Mesh>>()
                .add(backdrop_mesh(colours.0, colours.1));
            world.entity_mut(self.entity).insert(Mesh3d(mesh));
        }
        let lens = drawing.camera.lens();
        let v = |p: [f64; 3]| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
        let (eye, forward, up) = (v(lens.eye), v(lens.forward), v(lens.up));
        let distance = (lens.near + crate::camera::BACKDROP_DEPTH * (lens.far - lens.near)) as f32;
        let height = if lens.parallel {
            2.0 * lens.half_height as f32
        } else {
            2.0 * distance * (lens.fov as f32 / 2.0).tan()
        };
        let aspect = drawing.area.width() / drawing.area.height().max(1.0);
        // A little larger than the view, so its edges never show.
        let scale = Vec3::new(height * aspect * 1.05, height * 1.05, 1.0);
        world.entity_mut(self.entity).insert(
            Transform::from_translation(eye + forward * distance)
                .looking_to(forward, up)
                .with_scale(scale),
        );
        let grain = drawing.style.paper_grain;
        if self.grain != Some(grain) {
            self.grain = Some(grain);
            let mut assets = world.resource_mut::<Assets<CurvaMaterial>>();
            if let Some(mut material) = assets.get_mut(&self.material) {
                material.extension.paper = Vec4::new(grain, 0.0, 0.0, 0.0);
            }
        }
    }
}

/// A square of side 1 facing +Z, shading from `top` to `bottom` in horizontal bands.
fn backdrop_mesh(top: epaint::Color32, bottom: epaint::Color32) -> Mesh {
    let mut positions = Vec::new();
    let mut colours = Vec::new();
    for row in 0..=BACKDROP_BANDS {
        let t = row as f32 / BACKDROP_BANDS as f32;
        let stored = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) / 255.0;
        let colour = Color::srgb(
            stored(top.r(), bottom.r()),
            stored(top.g(), bottom.g()),
            stored(top.b(), bottom.b()),
        )
        .to_linear()
        .to_f32_array();
        for x in [-0.5, 0.5] {
            positions.push([x, 0.5 - t, 0.0]);
            colours.push(colour);
        }
    }
    let mut indices = Vec::new();
    for row in 0..BACKDROP_BANDS as u32 {
        let (a, b, c, d) = (2 * row, 2 * row + 1, 2 * row + 2, 2 * row + 3);
        indices.extend([a, c, b, b, c, d]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 0.0, 1.0]; 2 * (BACKDROP_BANDS + 1)],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}
