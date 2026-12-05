//! Leaving out the backs of closed shapes where no back can show (`display-on-bevy.md` step 5).
//! Curva's surfaces are seen from both sides, as an open surface can be, so Bevy drew the far side
//! of every closed shape too, only for its near side to hide it: on the *meshes* scene, about a
//! quarter of the frame. A closed shape wound outward, lying wholly beyond the near cut of a view
//! that cuts nothing away, can show no back: every line of sight reaches its front first. Only then
//! is its back left out, so the picture is the same.
//!
//! Not left out: open surfaces; see-through faces; a mirrored copy, whose triangles wind the other
//! way; a shape whose triangles do not all wind outward (one read inside out, say); a view cut by
//! clipping planes, which can open a shape; a copy the camera is inside of or close to, or the near
//! cut slices; and views lit by the sun, whose shadows Bevy draws from the same triangles.
//!
//! Leaving a back out takes a pipeline of its own, which Bevy makes the first time it is needed and
//! Curva waits for (seconds on Windows, #699), so each view readies both at its start
//! ([`spawn_standby_surfaces`]).

use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers},
    light::NotShadowCaster,
    prelude::*,
    render::render_resource::Face,
};
use curva_kernel::{BodyMesh, Point};

use super::ViewScene;
use crate::pilot::clip::{Clipping, CurvaMaterial};

/// Two surfaces with no area on `layer`, laid out as shapes are, one drawn from both sides and one
/// with its back left out, shown and never left out as off screen: Bevy makes the pipelines for
/// both as the view is made, with the rest, so a copy whose back starts or stops being left out
/// (the camera going inside it, a clipping plane coming) needs no new one then. Nothing is drawn
/// for them. Only a surface's cull and see-through choices and its mesh's layout pick its pipeline;
/// colours, lighting and planes are numbers handed over.
pub(super) fn spawn_standby_surfaces(world: &mut World, layer: &RenderLayers) {
    let mesh = super::bevy_mesh(vec![[0.0; 3]; 3], vec![[0.0, 0.0, 1.0]; 3]);
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    for backless in [false, true] {
        let material = CurvaMaterial {
            base: StandardMaterial {
                double_sided: !backless,
                cull_mode: backless.then_some(Face::Back),
                ..default()
            },
            extension: Clipping::default(),
        };
        let material = world.resource_mut::<Assets<CurvaMaterial>>().add(material);
        world.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            Transform::IDENTITY,
            Visibility::Visible,
            NoFrustumCulling,
            layer.clone(),
            NotShadowCaster,
        ));
    }
}

/// Whether `mesh`'s triangles all wind outward: together they enclose a positive volume, and each
/// turns the way its corners' normals point. Worked out once for each shape.
pub(super) fn wound_outward(mesh: &BodyMesh) -> bool {
    let corner = |i: u32| mesh.positions.get(i as usize).copied();
    let normal = |i: u32| mesh.normals.get(i as usize).copied();
    let mut volume = 0.0;
    for triangle in &mesh.triangles {
        let (Some(a), Some(b), Some(c)) = (
            corner(triangle[0]),
            corner(triangle[1]),
            corner(triangle[2]),
        ) else {
            return false;
        };
        volume += dot(a, cross(b, c));
        let turn = cross(minus(b, a), minus(c, a));
        let normals = triangle.map(normal);
        let along: f64 = normals.iter().flatten().map(|n| dot(turn, *n)).sum();
        // A triangle with no area turns no way; one that turns against its normals is wound in.
        if dot(turn, turn) > 0.0 && along <= 0.0 {
            return false;
        }
    }
    volume > 0.0
}

/// The box round `low` to `high` as `placement` (points written as rows) puts it.
pub(super) fn placed_box((low, high): (Point, Point), placement: &[[f64; 4]; 4]) -> (Point, Point) {
    let mut out = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for corner in 0..8 {
        let p: Point = std::array::from_fn(|k| {
            if corner & (1 << k) == 0 {
                low[k]
            } else {
                high[k]
            }
        });
        let q: Point = std::array::from_fn(|k| {
            (0..3).map(|i| p[i] * placement[i][k]).sum::<f64>() + placement[3][k]
        });
        out = (
            std::array::from_fn(|k| out.0[k].min(q[k])),
            std::array::from_fn(|k| out.1[k].max(q[k])),
        );
    }
    out
}

/// The ball round the box `low` to `high`: its middle, and half its diagonal.
pub(super) fn ball_round((low, high): (Point, Point)) -> (Point, f64) {
    let middle = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
    let half = minus(high, middle);
    (middle, dot(half, half).sqrt())
}

/// Whether the ball round `middle` of `radius` lies wholly beyond the near cut of `lens`, with room
/// to spare for rounding on the graphics card: then the camera is outside it and the near cut
/// slices nothing of it. One measure for each copy, as every copy is asked every frame.
pub(super) fn beyond_near((middle, radius): (Point, f64), lens: &crate::camera::Lens) -> bool {
    let spare = lens.near.abs() * 0.1;
    dot(minus(middle, lens.eye), lens.forward) - radius > lens.near + spare
}

impl ViewScene {
    /// Decides afresh for each copy whether its back can be left out in this view, now that the
    /// camera is where it is, and shows again those that changed. `open` is whether the view can
    /// show the inside of a shape: cut by clipping planes, or lit by the sun.
    pub(super) fn leave_out_backs(
        &mut self,
        world: &mut World,
        lens: &crate::camera::Lens,
        objects: &[u64],
        open: bool,
    ) {
        // Asked every frame, as the camera moves: nothing is made unless a copy changes.
        let changed: Vec<(Entity, [u32; 3], crate::FaceKind, u32, bool)> = self
            .shape_parts
            .values_mut()
            .filter_map(|part| {
                let backless = !open && part.closed && beyond_near(part.reach, lens);
                (backless != part.backless).then(|| {
                    part.backless = backless;
                    (part.entity, part.colour, part.kind, part.object, backless)
                })
            })
            .collect();
        for (entity, colour, kind, number, backless) in changed {
            if backless {
                self.backless.insert(entity);
            } else {
                self.backless.remove(&entity);
            }
            let id = objects.get(number as usize);
            let picked = id.is_some_and(|id| self.picked.contains(id));
            self.show(world, entity, colour, kind, picked);
        }
    }

    /// How many copies' backs are left out in this view now.
    #[cfg(test)]
    pub(in crate::pilot) fn backless_count(&self) -> usize {
        self.backless.len()
    }
}

fn minus(a: Point, b: Point) -> Point {
    std::array::from_fn(|k| a[k] - b[k])
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A solid's mesh winds outward; turned inside out, or with one triangle turned round, it does
    /// not.
    #[test]
    fn a_solids_mesh_winds_outward_and_one_turned_round_does_not() {
        let sphere = curva_kernel::Body::sphere([3.0, 4.0, 5.0], 7.0).unwrap();
        let mesh = (*sphere.shared_mesh().unwrap()).clone();
        assert!(wound_outward(&mesh));
        let mut inside_out = mesh.clone();
        for triangle in &mut inside_out.triangles {
            triangle.swap(1, 2);
        }
        inside_out
            .normals
            .iter_mut()
            .for_each(|n| *n = n.map(|v| -v));
        assert!(!wound_outward(&inside_out), "inside out");
        let mut one_round = mesh;
        one_round.triangles[0].swap(1, 2);
        assert!(!wound_outward(&one_round), "one triangle turned round");
    }

    /// The ball round a box beyond the near cut is beyond it; round one the camera is in, or the
    /// near cut slices, it is not.
    #[test]
    fn a_box_beyond_the_near_cut_is_and_one_round_the_camera_is_not() {
        let mut camera = crate::StandardView::Perspective.camera();
        camera.frame([-10.0; 3], [10.0; 3]);
        let lens = camera.lens();
        assert!(beyond_near(ball_round(([-10.0; 3], [10.0; 3])), &lens));
        let eye = lens.eye;
        let round_eye = (eye.map(|v| v - 1.0), eye.map(|v| v + 1.0));
        assert!(
            !beyond_near(ball_round(round_eye), &lens),
            "the camera is inside"
        );
        let at_near: Point = std::array::from_fn(|k| eye[k] + lens.forward[k] * lens.near);
        let sliced = (at_near.map(|v| v - 0.5), at_near.map(|v| v + 0.5));
        assert!(
            !beyond_near(ball_round(sliced), &lens),
            "the near cut slices it"
        );
    }

    /// A box turned a quarter round and moved stays a box round the same corners.
    #[test]
    fn a_placed_box_holds_the_placed_corners() {
        let placement = [
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [10.0, 20.0, 30.0, 1.0],
        ];
        let (low, high) = placed_box(([0.0; 3], [2.0, 3.0, 4.0]), &placement);
        assert_eq!((low, high), ([7.0, 20.0, 30.0], [10.0, 22.0, 34.0]));
    }
}
