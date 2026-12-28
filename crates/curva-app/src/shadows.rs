//! Crisp shadows on a plan: the footprint source (spec `live-plans.md` §11). An object's shadow on
//! the ground is taken from its own data where it has any: a wall from its path and its layers, a
//! slab from its outline, holes and thickness, both through `shadow_on_ground`. Any other object
//! with a mesh is shadowed by its sun-facing faces, projected onto the ground along the sun and
//! joined by Curva's 2D union, so a pitched roof casts its slope, not its outline.

use curva_architecture::walls::{self, Detail, WALL_TYPE, WallSettings};
use curva_architecture::{levels, slabs};
use curva_document::drawing::Mark;
use curva_document::opo::{BOUNDARY, OpoObject, PATH};
use curva_document::{Object, Shape, State};
use curva_kernel::Point;
use curva_viewport::print::shadow::{shadow_on_ground, union_polygons};
use std::collections::HashMap;
use std::sync::Arc;

/// The shadow of object `id` on the ground at height `ground` (model units), cast by a sun in
/// direction `sun` (from the ground toward the sun, z up). Loops fill even-odd. `None` when the
/// object casts no shadow, or is not a kind this reads (instances, doors and furniture for now).
#[must_use]
pub fn object_shadow(
    state: &State,
    id: u64,
    ground: f64,
    sun: [f64; 3],
) -> Option<Vec<Vec<[f64; 2]>>> {
    let object = state.object(id)?;
    match &object.shape {
        Shape::Opo(opo) if opo.opo_type == WALL_TYPE => wall_shadow(state, opo, ground, sun),
        Shape::Opo(opo) if opo.opo_type == slabs::SLAB_TYPE => slab_shadow(state, opo, ground, sun),
        Shape::Opo(_) | Shape::Instance(_) => None,
        other => {
            let mesh = other.mesh()?;
            let faces: Vec<Vec<u32>> = mesh.faces().map(<[u32]>::to_vec).collect();
            flat_faces_shadow(mesh.vertices(), &faces, ground, sun)
        }
    }
}

/// A wall's shadow: its layers' outlines as the build draws them, from its path, standing from
/// its base to its height (its level's, where it reaches the level above).
fn wall_shadow(
    state: &State,
    opo: &OpoObject,
    ground: f64,
    sun: [f64; 3],
) -> Option<Vec<Vec<[f64; 2]>>> {
    let unit = state.unit.millimetres();
    let path = opo.inputs.get(PATH)?;
    let base = path.first()?[2];
    let path_mm: Vec<Point> = path.iter().map(|p| scale(*p, unit)).collect();
    let values = levels::values_on_level(&state.levels, unit, opo.level, &opo.values, base * unit);
    let settings = WallSettings::from_values(&values);
    let built = walls::build_walls(&[path_mm], &settings, Detail::Medium).ok()?;
    let rings: Vec<Vec<[f64; 2]>> = built
        .hatches
        .iter()
        .flat_map(|hatch| hatch.loops.iter())
        .filter_map(|curve| curve.sample().ok())
        .map(|points| flat(&points, unit))
        .filter(|ring| ring.len() >= 3)
        .collect();
    let top = base + settings.height / unit;
    shadow_from_rings(&rings, base, top, ground, sun)
}

/// A slab's shadow: its outline and holes, standing from its outline's height up its thickness.
fn slab_shadow(
    state: &State,
    opo: &OpoObject,
    ground: f64,
    sun: [f64; 3],
) -> Option<Vec<Vec<[f64; 2]>>> {
    let unit = state.unit.millimetres();
    let boundary = opo.inputs.get(BOUNDARY)?;
    let base = boundary.first()?[2];
    let mut rings = vec![flat(boundary, unit)];
    rings.extend(
        (0..)
            .map_while(|n| opo.inputs.get(&slabs::hole(n)))
            .map(|hole| flat(hole, unit)),
    );
    let thickness = slabs::thickness(boundary, &opo.values, unit).ok()? / unit;
    shadow_from_rings(&rings, base, base + thickness, ground, sun)
}

/// The shadow of a flat-faced body: each face that looks at the sun, projected onto the ground
/// along the sun, joined by the 2D union. Faces are counter-clockwise seen from outside, as a mesh
/// keeps them. `None` when no face looks at the sun, or the union cannot be made.
#[must_use]
pub fn flat_faces_shadow(
    vertices: &[Point],
    faces: &[Vec<u32>],
    ground: f64,
    sun: [f64; 3],
) -> Option<Vec<Vec<[f64; 2]>>> {
    if sun[2] <= 0.0 || !sun[2].is_finite() {
        return None;
    }
    let mut pieces: Vec<Vec<[f64; 2]>> = Vec::new();
    for face in faces {
        let points: Vec<Point> = face
            .iter()
            .filter_map(|&i| vertices.get(i as usize).copied())
            .collect();
        if points.len() < 3 || dot(newell(&points), sun) <= 0.0 {
            continue;
        }
        pieces.push(points.iter().map(|p| on_ground(*p, ground, sun)).collect());
    }
    union_polygons(&pieces)
}

/// The shadows of a plan's objects as page marks, under the plan's lines: one fill per object's
/// shadow, in page millimetres, the light grey of the plan's shadows. Empty when `on` is false.
/// The ground is the current level's elevation, the sun the plan's sun (see [`sun_direction`]).
#[must_use]
pub fn page_shadows(state: &State, on: bool, sun: [f64; 3]) -> Vec<Mark> {
    if !on {
        return Vec::new();
    }
    let unit = state.unit.millimetres();
    let ground = state.levels.current().map_or(0.0, |level| level.elevation);
    let mut marks = Vec::new();
    for object in state.objects.iter().filter(|o| o.space.is_none()) {
        let Some(loops) = object_shadow(state, object.id, ground, sun) else {
            continue;
        };
        let contours = loops
            .iter()
            .map(|ring| ring.iter().map(|p| [p[0] * unit, p[1] * unit]).collect())
            .collect();
        marks.push(Mark::Fill {
            contours,
            colour: SHADOW_GREY,
            source: None,
        });
    }
    marks
}

/// The shadow's light grey, #D9D9D9. It is not put through the print ink rule, which would print
/// it black (a light colour above 0.85 brightness prints black as white does).
const SHADOW_GREY: [f32; 3] = [217.0 / 255.0; 3];

/// The direction from the ground toward a sun `compass` degrees clockwise from north and `height`
/// degrees above the horizon (z up, north is +y, east is +x), as the shadows take it. Curva's sun
/// settings are these two angles, on the view or on its style (spec `views-and-styles.md` §1.5).
#[must_use]
pub fn sun_direction(compass: f64, height: f64) -> [f64; 3] {
    let (bearing, up) = (compass.to_radians(), height.to_radians());
    [bearing.sin() * up.cos(), bearing.cos() * up.cos(), up.sin()]
}

/// The shadow of rings standing from `base` to `top`, where `base` is the height of the rings
/// (not necessarily the ground). `shadow_on_ground` works from the rings' own height, so its loops
/// are moved from `base` down to `ground` along the sun.
fn shadow_from_rings(
    rings: &[Vec<[f64; 2]>],
    base: f64,
    top: f64,
    ground: f64,
    sun: [f64; 3],
) -> Option<Vec<Vec<[f64; 2]>>> {
    let loops = shadow_on_ground(rings, base, top, sun)?;
    let shift = -(base - ground) / sun[2];
    let (dx, dy) = (sun[0] * shift, sun[1] * shift);
    Some(
        loops
            .into_iter()
            .map(|ring| ring.into_iter().map(|p| [p[0] + dx, p[1] + dy]).collect())
            .collect(),
    )
}

/// The plan position of point `p` cast onto the ground at height `ground` along the sun.
fn on_ground(p: Point, ground: f64, sun: [f64; 3]) -> [f64; 2] {
    let drop = (p[2] - ground) / sun[2];
    [p[0] - sun[0] * drop, p[1] - sun[1] * drop]
}

/// The normal of a planar polygon by Newell's method: its length is twice the area, its direction
/// follows the winding.
fn newell(points: &[Point]) -> Point {
    let mut normal = [0.0; 3];
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        normal[0] += (a[1] - b[1]) * (a[2] + b[2]);
        normal[1] += (a[2] - b[2]) * (a[0] + b[0]);
        normal[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    normal
}

fn dot(a: Point, b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A point scaled from model units to millimetres (`unit` is millimetres per model unit).
fn scale(p: Point, unit: f64) -> Point {
    [p[0] * unit, p[1] * unit, p[2] * unit]
}

/// The plan outline of points in model units, without a repeated last point.
fn flat(points: &[Point], unit: f64) -> Vec<[f64; 2]> {
    let mut ring: Vec<[f64; 2]> = points.iter().map(|p| [p[0] / unit, p[1] / unit]).collect();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

/// The shadows of objects, kept per object until the object, the ground or the sun changes. An
/// object's entry holds the object's `Arc`, so a change to the object (a new `Arc`) misses it.
#[derive(Default)]
pub struct ShadowCache {
    entries: HashMap<u64, Entry>,
}

struct Entry {
    object: Arc<Object>,
    ground: f64,
    sun: [f64; 3],
    loops: Option<Vec<Vec<[f64; 2]>>>,
}

impl ShadowCache {
    /// The shadow loops of object `id`, from the cache when it is still current.
    pub fn loops(
        &mut self,
        state: &State,
        id: u64,
        ground: f64,
        sun: [f64; 3],
    ) -> Option<Vec<Vec<[f64; 2]>>> {
        let object = state.object(id)?;
        if let Some(entry) = self.entries.get(&id) {
            if Arc::ptr_eq(&entry.object, object) && entry.ground == ground && entry.sun == sun {
                return entry.loops.clone();
            }
        }
        let loops = object_shadow(state, id, ground, sun);
        let entry = Entry {
            object: Arc::clone(object),
            ground,
            sun,
            loops: loops.clone(),
        };
        self.entries.insert(id, entry);
        loops
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area of a loop by the shoelace formula, unsigned.
    fn area(polygon: &[[f64; 2]]) -> f64 {
        let n = polygon.len();
        let twice: f64 = (0..n)
            .map(|i| {
                let (a, b) = (polygon[i], polygon[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        twice.abs() / 2.0
    }

    fn areas(loops: &[Vec<[f64; 2]>]) -> Vec<f64> {
        let mut all: Vec<f64> = loops.iter().map(|l| area(l)).collect();
        all.sort_by(f64::total_cmp);
        all
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    const SUN: [f64; 3] = [1.0, 0.0, 1.0];

    #[test]
    fn a_wall_like_prism_casts_its_known_area() {
        // A 10 by 2 footprint three high, the sun at 45 degrees from +x: the top of the prism sweeps
        // 3 to -x, so the shadow is 13 by 2 = 26.
        let loops =
            shadow_from_rings(&[rect(0.0, 0.0, 10.0, 2.0)], 0.0, 3.0, 0.0, SUN).expect("a shadow");
        assert_eq!(loops.len(), 1, "{loops:?}");
        assert!(
            (areas(&loops)[0] - 26.0).abs() < 1e-6,
            "{:?}",
            areas(&loops)
        );
    }

    #[test]
    fn a_wall_standing_above_the_ground_is_shifted_down_to_it() {
        // The same wall with its base at 2 and its top at 5, the ground at 0. Its shadow is 26 as
        // before, but it lands 2 further to -x: from x -5 to 8.
        let loops =
            shadow_from_rings(&[rect(0.0, 0.0, 10.0, 2.0)], 2.0, 5.0, 0.0, SUN).expect("a shadow");
        assert!(
            (areas(&loops)[0] - 26.0).abs() < 1e-6,
            "{:?}",
            areas(&loops)
        );
        let low = loops
            .iter()
            .flatten()
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min);
        assert!((low + 5.0).abs() < 1e-6, "{low}");
    }

    #[test]
    fn a_slab_with_a_hole_keeps_its_hole_open() {
        // A 20 mm square with a 4 mm square hole, three thick, the sun as above: the outer shadow
        // is 23 by 20 = 460, and a 4 mm strip of the hole stays open.
        let hole = vec![[5.0, 5.0], [5.0, 9.0], [9.0, 9.0], [9.0, 5.0]];
        let rings = [rect(0.0, 0.0, 20.0, 20.0), hole];
        let loops = shadow_from_rings(&rings, 0.0, 3.0, 0.0, SUN).expect("a shadow");
        let found = areas(&loops);
        assert_eq!(found.len(), 2, "{loops:?}");
        assert!((found[0] - 4.0).abs() < 1e-6, "{found:?}");
        assert!((found[1] - 460.0).abs() < 1e-6, "{found:?}");
    }

    /// A house-like prism: a 10 by 6 footprint, walls 3 high, a gable roof to a ridge at 5, in
    /// millimetres. Faces are counter-clockwise seen from outside. The sun at 45 degrees from +x.
    fn gable() -> (Vec<Point>, Vec<Vec<u32>>) {
        let vertices = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 0.0, 3.0],
            [5.0, 0.0, 5.0],
            [0.0, 0.0, 3.0],
            [0.0, 6.0, 0.0],
            [10.0, 6.0, 0.0],
            [10.0, 6.0, 3.0],
            [5.0, 6.0, 5.0],
            [0.0, 6.0, 3.0],
        ];
        let faces = vec![
            vec![1, 6, 7, 2],
            vec![2, 7, 8, 3],
            vec![3, 8, 9, 4],
            vec![0, 4, 9, 5],
            vec![0, 5, 6, 1],
            vec![0, 1, 2, 3, 4],
            vec![5, 9, 8, 7, 6],
        ];
        (vertices, faces)
    }

    #[test]
    fn a_pitched_roof_casts_its_slope_not_its_outline() {
        // The ground outline is 60. Along the sun the profile runs from x -3 to 10, so the shadow
        // is 13 by 6 = 78, one loop. The sun-facing faces are the east wall, both roof slopes.
        let (vertices, faces) = gable();
        let loops = flat_faces_shadow(&vertices, &faces, 0.0, SUN).expect("a shadow");
        assert_eq!(loops.len(), 1, "{loops:?}");
        assert!(
            (areas(&loops)[0] - 78.0).abs() < 1e-6,
            "{:?}",
            areas(&loops)
        );
    }

    #[test]
    fn no_sun_above_the_ground_casts_no_flat_faces_shadow() {
        let (vertices, faces) = gable();
        assert!(flat_faces_shadow(&vertices, &faces, 0.0, [1.0, 0.0, 0.0]).is_none());
    }

    #[test]
    fn a_sun_angle_gives_its_direction_north_is_plus_y() {
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
        assert!(near(sun_direction(0.0, 90.0), [0.0, 0.0, 1.0]));
        assert!(near(sun_direction(0.0, 0.0), [0.0, 1.0, 0.0]));
        assert!(near(sun_direction(90.0, 0.0), [1.0, 0.0, 0.0]));
        // The view's sun at 150 degrees is from the south-south-east: east and south of it.
        let sse = sun_direction(150.0, 40.0);
        assert!(sse[0] > 0.0 && sse[1] < 0.0 && sse[2] > 0.0, "{sse:?}");
    }
}
