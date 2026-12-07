//! Backs of closed shapes left out where none can show (`scene/backs.rs`): the window shows the
//! same picture as with every back drawn, both where Bevy leaves the backs out and in each case
//! where a back could show, which keeps it.

use super::{SIZE, drawing, one_at_a_time};
use crate::pilot::Pilot;
use crate::{Drawing, FaceKind, Lighting, Look, PlacedShape, StandardView, Style};
use curva_document::style::ViewStyle;
use curva_kernel::{Body, Point};
use std::sync::Arc;

/// The background [`drawing`] gives views.
const BACKGROUND: [u8; 3] = [200, 120, 40];

/// What the views below are aimed to fit.
const ROOM: (Point, Point) = ([-5.0; 3], [5.0; 3]);

/// `body` where it sits, as a shape of `kind` in grey, free to have its back left out.
fn shape_of(body: &Body, kind: FaceKind) -> PlacedShape {
    PlacedShape {
        object: 0,
        colour: [0.6; 3],
        mesh: body.shared_mesh().unwrap(),
        placement: body.placement(),
        colours: None,
        kind,
        closed: true,
    }
}

/// The box from `low` to `high`.
fn cuboid(low: Point, high: Point) -> Body {
    Body::cuboid(low, std::array::from_fn(|k| high[k] - low[k])).unwrap()
}

/// A clipping plane through the middle of [`ROOM`], cutting away its half towards [`camera`].
fn cut() -> Vec<[f32; 4]> {
    let forward = camera().forward().map(|v| v as f32);
    vec![[-forward[0], -forward[1], -forward[2], 0.0]]
}

/// The perspective camera aimed so [`ROOM`] fits.
fn camera() -> crate::Camera {
    let mut camera = StandardView::Perspective.camera();
    camera.frame(ROOM.0, ROOM.1);
    camera
}

/// A perspective view of `shapes` from [`camera`], cut by `clips`, in Shaded.
fn view_of(shapes: Vec<PlacedShape>, clips: Vec<[f32; 4]>) -> Drawing {
    let mut view = drawing(StandardView::Perspective, Vec::new());
    let camera = camera();
    view.camera = camera;
    view.matrix = camera.matrix(f64::from(SIZE[0]) / f64::from(SIZE[1]));
    view.light = camera.forward().map(|value| value as f32);
    view.shapes = Arc::new(shapes);
    view.clips = clips;
    view
}

/// What the window shows of `view` in `look` once settled, and how many copies Bevy leaves the
/// backs out of. `None` without a graphics adapter.
fn shown(view: &mut Drawing, look: Look) -> Option<(Vec<u8>, usize)> {
    super::super::with_pictures(|pictures| {
        pictures.resources.get_mut::<Pilot>().ok_or("no Bevy")?.look = look;
        // Bevy's first picture of a new scene comes ready on a later update.
        for _ in 0..4 {
            pictures.draw(view, SIZE);
        }
        let pixels = pictures.pixels(SIZE)?;
        let pilot = pictures.resources.get::<Pilot>().ok_or("no Bevy")?;
        let left_out = pilot
            .views
            .get(&view.slot)
            .map_or(0, |shown| shown.scene.backless_count());
        Ok((pixels, left_out))
    })
    .ok()
}

/// What the window shows of `view` in `look`: with its shapes' backs free to be left out, then
/// with every back drawn; and how many copies the first left the back out of.
fn both_ways(mut view: Drawing, look: Look) -> Option<(Vec<u8>, Vec<u8>, usize)> {
    let (free, left_out) = shown(&mut view, look)?;
    let drawn = view
        .shapes
        .iter()
        .map(|shape| PlacedShape {
            closed: false,
            ..shape.clone()
        })
        .collect();
    view.shapes = Arc::new(drawn);
    let (drawn, _) = shown(&mut view, look)?;
    Some((free, drawn, left_out))
}

/// How many pixels differ between pictures `a` and `b`.
fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count()
}

/// How many pixels of `picture` show something besides the background.
fn covered(picture: &[u8]) -> usize {
    picture
        .chunks(4)
        .filter(|pixel| (0..3).any(|k| pixel[k].abs_diff(BACKGROUND[k]) > 8))
        .count()
}

/// A closed solid seen from outside has its back left out, and the picture is the same as with
/// its back drawn.
#[test]
fn a_closed_solid_seen_from_outside_leaves_its_back_out_and_looks_the_same() {
    let _turn = one_at_a_time();
    let sphere = Body::sphere([0.0; 3], 10.0).unwrap();
    let view = view_of(vec![shape_of(&sphere, FaceKind::Nurbs)], Vec::new());
    let Some((free, drawn, left_out)) = both_ways(view, Look::default()) else {
        return;
    };
    assert_eq!(left_out, 1, "the sphere's back is left out");
    assert!(covered(&drawn) > 200, "the sphere shows");
    assert_eq!(differing(&free, &drawn), 0, "the same picture");
}

/// Where a back could show, it is kept, and the picture is the same as with every back drawn:
/// from inside a closed box, in a box a clipping plane cuts open, for a mirrored copy and a mesh
/// read inside out (whose triangles wind the other way), through see-through faces, and in
/// sunlight, whose shadows Bevy draws from the same triangles.
#[test]
fn where_a_back_could_show_it_is_kept_and_the_picture_is_the_same() {
    let _turn = one_at_a_time();
    let sphere = Body::sphere([0.0; 3], 10.0).unwrap();
    let solid = shape_of(&sphere, FaceKind::Nurbs);
    let eye = camera().lens().eye;
    let around = cuboid(eye.map(|v| v - 30.0), eye.map(|v| v + 30.0));
    let off_middle = Body::sphere([5.0, 0.0, 0.0], 6.0).unwrap();
    let mut mirrored = shape_of(&off_middle, FaceKind::Nurbs);
    // X made -X after its own placement (points written as rows).
    for row in &mut mirrored.placement {
        row[0] = -row[0];
    }
    let mut inside_out = (*sphere.shared_mesh().unwrap()).clone();
    for triangle in &mut inside_out.triangles {
        triangle.swap(1, 2);
    }
    for normal in &mut inside_out.normals {
        *normal = normal.map(|v| -v);
    }
    let turned = PlacedShape {
        mesh: Arc::new(inside_out),
        ..shape_of(&sphere, FaceKind::Mesh)
    };
    let mut see_through = view_of(vec![solid.clone()], Vec::new());
    let mut faint = ViewStyle::shaded();
    faint.nurbs.faces.opacity = 0.5;
    see_through.style = Style::of(&faint);
    let sunlit = Look {
        lighting: Lighting::Sunlit,
        shadows: true,
        occlusion: None,
        ..Look::default()
    };
    let cases = [
        (
            "from inside a box",
            view_of(vec![shape_of(&around, FaceKind::Nurbs)], Vec::new()),
            Look::default(),
        ),
        (
            "a box cut open",
            view_of(
                vec![shape_of(&cuboid(ROOM.0, ROOM.1), FaceKind::Nurbs)],
                cut(),
            ),
            Look::default(),
        ),
        (
            "a mirrored copy",
            view_of(vec![mirrored], Vec::new()),
            Look::default(),
        ),
        (
            "a mesh inside out",
            view_of(vec![turned], Vec::new()),
            Look::default(),
        ),
        ("see-through faces", see_through, Look::default()),
        ("sunlight", view_of(vec![solid], Vec::new()), sunlit),
    ];
    for (case, view, look) in cases {
        let see_through = case == "see-through faces";
        let Some((free, drawn, left_out)) = both_ways(view, look) else {
            return;
        };
        // See-through faces are drawn with their backs whatever the copy may do.
        if !see_through {
            assert_eq!(left_out, 0, "{case}: no back left out");
        }
        assert!(covered(&drawn) > 200, "{case}: the shape shows");
        assert_eq!(differing(&free, &drawn), 0, "{case}: the same picture");
    }
}

/// Bevy's pipelines once `view` has settled.
fn pipelines_after(pilot: &mut Pilot, view: &Drawing) -> usize {
    for _ in 0..3 {
        pilot.draw(view, SIZE);
    }
    pilot.pipelines()
}

/// Leaving a back out, or drawing it again, needs no new pipeline: each view readied both as it
/// was made, so a solid appearing, cut open by a clipping plane or turned into an open surface does
/// not stop Curva while Bevy makes one (seconds on Windows, #699).
#[test]
fn leaving_a_back_out_or_drawing_it_again_needs_no_new_pipeline() {
    let _turn = one_at_a_time();
    let Some((mut pilot, _device, _queue)) = super::pilot() else {
        return;
    };
    let mut view = view_of(Vec::new(), Vec::new());
    let made = pipelines_after(&mut pilot, &view);
    let sphere = Body::sphere([0.0; 3], 10.0).unwrap();
    view.shapes = Arc::new(vec![shape_of(&sphere, FaceKind::Nurbs)]);
    assert_eq!(pipelines_after(&mut pilot, &view), made, "a closed solid");
    let left_out = pilot
        .views
        .get(&view.slot)
        .map_or(0, |shown| shown.scene.backless_count());
    assert_eq!(left_out, 1, "its back is left out");
    view.clips = cut();
    assert_eq!(pipelines_after(&mut pilot, &view), made, "cut open");
    view.clips = Vec::new();
    view.shapes = Arc::new(vec![PlacedShape {
        closed: false,
        ..shape_of(&sphere, FaceKind::Nurbs)
    }]);
    assert_eq!(pipelines_after(&mut pilot, &view), made, "an open surface");
}
