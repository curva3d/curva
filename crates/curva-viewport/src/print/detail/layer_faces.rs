//! A section's cut face split into the layers it passes, with each layer's material. Works in the section
//! plane, where a point is `[s, z]`: `s` runs along the section line and `z` is height. A wall's layers are
//! upright strips, one or more stretches of the section line each; a slab's layers are level bands counted
//! down from its top. A face with no layers found gives nothing, and the caller keeps the plain cut fill.

use curva_document::clipping::PlaneCut;
use curva_document::{Shape, State};
use curva_kernel::Point;

/// A rectangle of the section plane, with the material of the layer it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Band {
    /// The corner of the band with the lowest `s` and `z`.
    pub(super) lo: [f64; 2],
    /// The corner of the band with the highest `s` and `z`.
    pub(super) hi: [f64; 2],
    /// The layer's material key.
    pub(super) material: String,
}

/// Clips a polygon to a rectangle, one side at a time. Sutherland-Hodgman: exact for a rectangle window,
/// and a concave polygon may gain zero-width edges along the window, which a fill does not show.
fn clip_to_band(poly: &[[f64; 2]], lo: [f64; 2], hi: [f64; 2]) -> Vec<[f64; 2]> {
    let sides = [
        (0, lo[0], true),
        (0, hi[0], false),
        (1, lo[1], true),
        (1, hi[1], false),
    ];
    sides
        .into_iter()
        .fold(poly.to_vec(), |poly, (axis, value, low)| {
            clip_side(&poly, axis, value, low)
        })
}

/// Keeps the part of a polygon on one side of a line `p[axis] = value`: at or above it when `low`, at or below
/// it otherwise.
fn clip_side(poly: &[[f64; 2]], axis: usize, value: f64, low: bool) -> Vec<[f64; 2]> {
    let inside = |p: [f64; 2]| {
        if low {
            p[axis] >= value
        } else {
            p[axis] <= value
        }
    };
    let cross = |a: [f64; 2], b: [f64; 2]| {
        let t = (value - a[axis]) / (b[axis] - a[axis]);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let cur = poly[i];
        let prev = poly[(i + poly.len() - 1) % poly.len()];
        match (inside(prev), inside(cur)) {
            (true, true) => out.push(cur),
            (true, false) => out.push(cross(prev, cur)),
            (false, true) => {
                out.push(cross(prev, cur));
                out.push(cur);
            }
            (false, false) => {}
        }
    }
    out
}

/// Where a line from `a` to `b` is inside a layer's area, as pairs of `t` in `0..=1` along the line. The area's
/// loops (its outline and any holes) count together, so a crossing is an entry or an exit either way.
pub(super) fn inside_intervals(
    a: [f64; 2],
    b: [f64; 2],
    loops: &[Vec<[f64; 2]>],
) -> Vec<(f64, f64)> {
    let mut crossings = Vec::new();
    let d = [b[0] - a[0], b[1] - a[1]];
    for poly in loops {
        for i in 0..poly.len() {
            let p = poly[i];
            let q = poly[(i + 1) % poly.len()];
            let e = [q[0] - p[0], q[1] - p[1]];
            let denom = cross2(d, e);
            if denom.abs() < 1e-12 {
                continue;
            }
            let ap = [p[0] - a[0], p[1] - a[1]];
            let t = cross2(ap, e) / denom;
            let u = cross2(ap, d) / denom;
            // Each edge counts its start and not its end, so a vertex the line passes is counted once.
            if (0.0..=1.0).contains(&t) && (0.0..1.0).contains(&u) {
                crossings.push(t);
            }
        }
    }
    crossings.sort_by(|x, y| x.total_cmp(y));
    crossings
        .chunks_exact(2)
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

fn cross2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// A wall's bands: each layer's stretches of the section line, `a` to `b`, as upright strips from `z_low` to
/// `z_high`. `s` is measured from `a` along the line, in the line's own units.
pub(super) fn wall_bands(
    a: [f64; 2],
    b: [f64; 2],
    z_low: f64,
    z_high: f64,
    layers: &[(Vec<Vec<[f64; 2]>>, String)],
) -> Vec<Band> {
    let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    layers
        .iter()
        .flat_map(|(loops, material)| {
            inside_intervals(a, b, loops)
                .into_iter()
                .map(move |(t0, t1)| Band {
                    lo: [t0 * length, z_low],
                    hi: [t1 * length, z_high],
                    material: material.clone(),
                })
        })
        .collect()
}

/// A slab's bands: its layers, top down, as thicknesses. Each layer is a level band from the top face down,
/// across the whole `s` range `s_low` to `s_high`.
pub(super) fn slab_bands(top: f64, s_low: f64, s_high: f64, layers: &[(f64, String)]) -> Vec<Band> {
    let mut bottom = top;
    layers
        .iter()
        .map(|(thickness, material)| {
            let band = Band {
                lo: [s_low, bottom - thickness],
                hi: [s_high, bottom],
                material: material.clone(),
            };
            bottom -= thickness;
            band
        })
        .collect()
}

/// The cut face split by layer: each band's material with the face's loops clipped to it. Empty when there are
/// no bands, so the caller keeps the plain cut fill. A band the face does not reach gives nothing.
pub(super) fn faces_by_material(
    face: &[Vec<[f64; 2]>],
    bands: &[Band],
) -> Vec<(String, Vec<Vec<[f64; 2]>>)> {
    bands
        .iter()
        .filter_map(|band| {
            let loops: Vec<Vec<[f64; 2]>> = face
                .iter()
                .map(|poly| clip_to_band(poly, band.lo, band.hi))
                .filter(|poly| poly.len() >= 3)
                .collect();
            (!loops.is_empty()).then(|| (band.material.clone(), loops))
        })
        .collect()
}

/// How far along a vertical section's line a wall's strips are looked for, in model units: past any building.
const REACH: f64 = 1e9;

/// The distance, in millimetres, from a wall's path to its front face (the left face as drawn, positive to
/// the left) for its location line. Layers run from the front face toward the right. A core line needs the
/// first core layer; without one there is no offset, and the wall gets no layer split.
pub(super) fn front_offset_mm(location: &str, layers: &[(f64, bool)]) -> Option<f64> {
    let total: f64 = layers.iter().map(|(mm, _)| mm).sum();
    let core = || {
        let mut before = 0.0;
        for (mm, is_core) in layers {
            if *is_core {
                return Some((before, *mm));
            }
            before += mm;
        }
        None
    };
    match location {
        "wall_centre" => Some(total / 2.0),
        "finish_left" => Some(0.0),
        "finish_right" => Some(total),
        "core_centre" => core().map(|(before, mm)| before + mm / 2.0),
        "core_left" => core().map(|(before, _)| before),
        "core_right" => core().map(|(before, mm)| before + mm),
        _ => None,
    }
}

/// The plan area of each layer of a straight wall, in model units: the strip between the layer's two faces
/// along the path from `p0` to `p1`. `front_mm` is the front face's offset to the left of the path, and each
/// layer is `(thickness in millimetres, material)`, from the front face.
pub(super) fn wall_layer_loops(
    path: [[f64; 2]; 2],
    front_mm: f64,
    layers: &[(f64, String)],
    unit_mm: f64,
) -> Vec<(Vec<Vec<[f64; 2]>>, String)> {
    let [p0, p1] = path;
    let d = [p1[0] - p0[0], p1[1] - p0[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if len < 1e-12 {
        return Vec::new();
    }
    let left = [-d[1] / len, d[0] / len];
    let mut before = 0.0;
    layers
        .iter()
        .map(|(mm, material)| {
            let near = (front_mm - before) / unit_mm;
            let far = (front_mm - before - mm) / unit_mm;
            before += mm;
            let at = |p: [f64; 2], k: f64| [p[0] + left[0] * k, p[1] + left[1] * k];
            let strip = vec![vec![at(p0, near), at(p1, near), at(p1, far), at(p0, far)]];
            (strip, material.clone())
        })
        .collect()
}

/// The section face split by the wall layers it passes, in model points: each layer's material with its piece
/// of the face. Empty unless the object is a wall with layers, the cut is one vertical plane and the layers
/// are found along it; the caller then keeps the plain cut fill.
pub(super) fn wall_section_layers(
    state: &State,
    object: u64,
    cuts: &[PlaneCut],
    face: &[Vec<Point>],
) -> Vec<(String, Vec<Vec<Point>>)> {
    let ([cut], Some(found)) = (cuts, state.objects.iter().find(|o| o.id == object)) else {
        return Vec::new();
    };
    let Shape::Opo(opo) = &found.shape else {
        return Vec::new();
    };
    if opo.opo_type != "Wall" || cut.keep[2].abs() > 1e-9 {
        return Vec::new();
    }
    let unit_mm = state.unit.millimetres();
    let Some(layers) = wall_layer_values(opo) else {
        return Vec::new();
    };
    let Some(front) = opo
        .values
        .get("location_line")
        .and_then(|v| v.as_str())
        .and_then(|line| front_offset_mm(line, &layers_flags(&layers)))
    else {
        return Vec::new();
    };
    let Some(path) = wall_path(opo, unit_mm) else {
        return Vec::new();
    };
    let normal_len = (cut.keep[0].powi(2) + cut.keep[1].powi(2)).sqrt();
    if normal_len < 1e-9 {
        return Vec::new();
    }
    // The section line runs along the plane's horizontal direction, through its origin.
    let dir = [-cut.keep[1] / normal_len, cut.keep[0] / normal_len];
    let a = [
        cut.origin[0] - dir[0] * REACH,
        cut.origin[1] - dir[1] * REACH,
    ];
    let b = [
        cut.origin[0] + dir[0] * REACH,
        cut.origin[1] + dir[1] * REACH,
    ];
    let face2d: Vec<Vec<[f64; 2]>> = face
        .iter()
        .map(|poly| {
            poly.iter()
                .map(|p| [(p[0] - a[0]) * dir[0] + (p[1] - a[1]) * dir[1], p[2]])
                .collect()
        })
        .collect();
    let (z_low, z_high) = face
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[2]), hi.max(p[2]))
        });
    let strips: Vec<(f64, String)> = layers
        .iter()
        .map(|(mm, material, _)| (*mm, material.clone()))
        .collect();
    let loops = wall_layer_loops(path, front, &strips, unit_mm);
    let bands = wall_bands(a, b, z_low - 1.0, z_high + 1.0, &loops);
    faces_by_material(&face2d, &bands)
        .into_iter()
        .map(|(material, polys)| {
            let back: Vec<Vec<Point>> = polys
                .into_iter()
                .map(|poly| {
                    poly.into_iter()
                        .map(|[s, z]| [a[0] + dir[0] * s, a[1] + dir[1] * s, z])
                        .collect()
                })
                .collect();
            (material, back)
        })
        .collect()
}

/// A wall's layers from its values, in order from the front face: each `(thickness in millimetres, material,
/// is core)`. `None` when a layer lacks its material or thickness.
fn wall_layer_values(opo: &curva_document::opo::OpoObject) -> Option<Vec<(f64, String, bool)>> {
    opo.values
        .get("layers")?
        .as_array()?
        .iter()
        .map(|layer| {
            let material = layer.get("material")?.as_str()?.to_owned();
            let mm = layer.get("thickness")?.as_f64()?;
            let core = layer.get("core").and_then(|v| v.as_bool()) == Some(true);
            Some((mm, material, core))
        })
        .collect()
}

/// The thickness and core flag of each layer, for the front face's offset.
fn layers_flags(layers: &[(f64, String, bool)]) -> Vec<(f64, bool)> {
    layers.iter().map(|(mm, _, core)| (*mm, *core)).collect()
}

/// A wall's path in model units, from its first and last points in millimetres. `None` for a path with fewer
/// than two points.
fn wall_path(opo: &curva_document::opo::OpoObject, unit_mm: f64) -> Option<[[f64; 2]; 2]> {
    let points = opo.inputs.get("path")?.as_array()?;
    let at = |i: usize| {
        let xy = points.get(i)?.as_array()?;
        Some([
            xy.first()?.as_f64()? / unit_mm,
            xy.get(1)?.as_f64()? / unit_mm,
        ])
    };
    let last = points.len().checked_sub(1)?;
    Some([at(0)?, at(last)?])
}

/// How close a face's point must be to its top or bottom for the slab to count as flat, in model units.
const FLAT: f64 = 1e-6;

/// The section line of a vertical cut: a point on it, far off at one end, and its unit direction. `None` for
/// a cut that is not one vertical plane.
pub(super) fn section_frame(cut: &PlaneCut) -> Option<([f64; 2], [f64; 2])> {
    let len = (cut.keep[0].powi(2) + cut.keep[1].powi(2)).sqrt();
    if cut.keep[2].abs() > 1e-9 || len < 1e-9 {
        return None;
    }
    let dir = [-cut.keep[1] / len, cut.keep[0] / len];
    Some((
        [
            cut.origin[0] - dir[0] * REACH,
            cut.origin[1] - dir[1] * REACH,
        ],
        dir,
    ))
}

/// The face's points in the section plane: `s` along the section line from `a`, and the height `z`.
fn to_section(face: &[Vec<Point>], a: [f64; 2], dir: [f64; 2]) -> Vec<Vec<[f64; 2]>> {
    face.iter()
        .map(|poly| {
            poly.iter()
                .map(|p| [(p[0] - a[0]) * dir[0] + (p[1] - a[1]) * dir[1], p[2]])
                .collect()
        })
        .collect()
}

/// Section-plane loops back in model points.
fn from_section(polys: Vec<Vec<[f64; 2]>>, a: [f64; 2], dir: [f64; 2]) -> Vec<Vec<Point>> {
    polys
        .into_iter()
        .map(|poly| {
            poly.into_iter()
                .map(|[s, z]| [a[0] + dir[0] * s, a[1] + dir[1] * s, z])
                .collect()
        })
        .collect()
}

/// The extent of section faces along the section line and in height, as `(s_low, s_high)` and `(z_low, z_high)`.
/// `None` when there are no points.
pub(super) fn face_extent(
    faces: &[Vec<Point>],
    a: [f64; 2],
    dir: [f64; 2],
) -> Option<((f64, f64), (f64, f64))> {
    let pts: Vec<[f64; 2]> = to_section(faces, a, dir).into_iter().flatten().collect();
    if pts.is_empty() {
        return None;
    }
    let (s_lo, s_hi, z_lo, z_hi) = pts.iter().fold(
        (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ),
        |(s0, s1, z0, z1), p| (s0.min(p[0]), s1.max(p[0]), z0.min(p[1]), z1.max(p[1])),
    );
    Some(((s_lo, s_hi), (z_lo, z_hi)))
}

/// The section face of a flat slab split by its layers, in model points: each layer's material with its band of
/// the face, counted down from the face's highest point. Empty for a sloped slab (a face point lies between its
/// top and bottom), for an object that is not a slab with layers, and for a cut that is not one vertical plane.
pub(super) fn slab_section_layers(
    state: &State,
    object: u64,
    cuts: &[PlaneCut],
    face: &[Vec<Point>],
) -> Vec<(String, Vec<Vec<Point>>)> {
    let ([cut], Some(found)) = (cuts, state.objects.iter().find(|o| o.id == object)) else {
        return Vec::new();
    };
    let Shape::Opo(opo) = &found.shape else {
        return Vec::new();
    };
    if opo.opo_type != "Slab" {
        return Vec::new();
    }
    let unit_mm = state.unit.millimetres();
    let Some(layers) = wall_layer_values(opo) else {
        return Vec::new();
    };
    let Some((a, dir)) = section_frame(cut) else {
        return Vec::new();
    };
    let (low, top) = face
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[2]), hi.max(p[2]))
        });
    if !top.is_finite()
        || !face
            .iter()
            .flatten()
            .all(|p| (p[2] - low).abs() < FLAT || (p[2] - top).abs() < FLAT)
    {
        return Vec::new();
    }
    let face2d = to_section(face, a, dir);
    let (s_low, s_high) = face2d
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[0]), hi.max(p[0]))
        });
    let strips: Vec<(f64, String)> = layers
        .into_iter()
        .map(|(mm, material, _)| (mm / unit_mm, material))
        .collect();
    let bands = slab_bands(top, s_low - 1.0, s_high + 1.0, &strips);
    faces_by_material(&face2d, &bands)
        .into_iter()
        .map(|(material, polys)| (material, from_section(polys, a, dir)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;
    use curva_document::Unit;
    use curva_document::clipping::SectionFill;
    use curva_document::opo::OpoObject;
    use serde_json::json;

    /// A document in metres: its OPO inputs are still millimetres, as the object files give them.
    fn metre_doc() -> Document {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        doc
    }

    /// The vertical cut through `x`, facing +x, so its section line runs along y.
    fn cut_at_x(x: f64) -> PlaneCut {
        PlaneCut {
            frame: 0,
            origin: [x, 0.0, 0.0],
            keep: [1.0, 0.0, 0.0],
            section: SectionFill::None,
        }
    }

    /// The face of a plane at `x`: y from `y_low` to `y_high`, height 0 to `z_top`.
    fn face_at_x(x: f64, y_low: f64, y_high: f64, z_top: f64) -> Vec<Vec<Point>> {
        vec![vec![
            [x, y_low, 0.0],
            [x, y_high, 0.0],
            [x, y_high, z_top],
            [x, y_low, z_top],
        ]]
    }

    /// The area of a loop in the plane of a cut at constant x: the shoelace formula in (y, z).
    fn area_yz(poly: &[Point]) -> f64 {
        let twice: f64 = (0..poly.len())
            .map(|i| {
                let p = poly[i];
                let q = poly[(i + 1) % poly.len()];
                p[1] * q[2] - q[1] * p[2]
            })
            .sum();
        twice.abs() / 2.0
    }

    /// A two-layer wall, 4 m long with 100 mm layers, cut square: each layer's piece has its own material, which
    /// the built-in table gives a hatch, and each piece is 0.1 m by 3 m.
    #[test]
    fn a_two_layer_wall_gives_each_layer_its_material_and_hatch() {
        let mut doc = metre_doc();
        let wall = doc.add_opo(
            OpoObject::new("Wall")
                .with_input("path", vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]])
                .with_value("location_line", json!("finish_left"))
                .with_value(
                    "layers",
                    json!([
                        {"material": "brick_masonry", "thickness": 100.0},
                        {"material": "mineral_wool", "thickness": 100.0}
                    ]),
                ),
        );
        let pieces = wall_section_layers(
            doc.state(),
            wall,
            &[cut_at_x(2.0)],
            &face_at_x(2.0, 0.0, -0.2, 3.0),
        );
        let materials: Vec<&str> = pieces.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(materials, ["brick_masonry", "mineral_wool"]);
        for (material, _) in &pieces {
            assert!(curva_architecture::hatch_of(material).is_some());
        }
        for (_, loops) in &pieces {
            let area: f64 = loops.iter().map(|p| area_yz(p)).sum();
            assert!((area - 0.3).abs() < 1e-3, "piece area {area}");
        }
    }

    /// The wall's path and thickness are millimetres in its inputs: in a metre model, the pieces sit at
    /// y 0 to -0.1 and -0.1 to -0.2 metres, not at the millimetre values.
    #[test]
    fn the_wired_wall_path_and_thickness_are_read_as_millimetres() {
        let mut doc = metre_doc();
        let wall = doc.add_opo(
            OpoObject::new("Wall")
                .with_input("path", vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]])
                .with_value("location_line", json!("finish_left"))
                .with_value(
                    "layers",
                    json!([
                        {"material": "brick_masonry", "thickness": 100.0},
                        {"material": "mineral_wool", "thickness": 100.0}
                    ]),
                ),
        );
        let pieces = wall_section_layers(
            doc.state(),
            wall,
            &[cut_at_x(2.0)],
            &face_at_x(2.0, 0.0, -0.2, 3.0),
        );
        let y_range = |loops: &[Vec<Point>]| {
            loops
                .iter()
                .flatten()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                    (lo.min(p[1]), hi.max(p[1]))
                })
        };
        let (first_low, first_high) = y_range(&pieces[0].1);
        let (second_low, second_high) = y_range(&pieces[1].1);
        assert!((first_low + 0.1).abs() < 1e-6 && first_high.abs() < 1e-6);
        assert!((second_low + 0.2).abs() < 1e-6 && (second_high + 0.1).abs() < 1e-6);
    }

    /// A flat three-layer slab, counted down from its top: three bands of 0.1, 0.2 and 0.1 m thick, each as
    /// wide as the face (4 m), so their areas are 0.4, 0.8 and 0.4 square metres.
    #[test]
    fn a_three_layer_slab_gives_three_bands_from_its_top() {
        let mut doc = metre_doc();
        let slab = doc.add_opo(OpoObject::new("Slab").with_value(
            "layers",
            json!([
                {"material": "mineral_wool", "thickness": 100.0},
                {"material": "concrete_block", "thickness": 200.0},
                {"material": "brick_masonry", "thickness": 100.0}
            ]),
        ));
        let face = vec![vec![
            [2.0, 0.0, 0.0],
            [2.0, 4.0, 0.0],
            [2.0, 4.0, 0.4],
            [2.0, 0.0, 0.4],
        ]];
        let pieces = slab_section_layers(doc.state(), slab, &[cut_at_x(2.0)], &face);
        let materials: Vec<&str> = pieces.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(
            materials,
            ["mineral_wool", "concrete_block", "brick_masonry"]
        );
        let areas: Vec<f64> = pieces
            .iter()
            .map(|(_, loops)| loops.iter().map(|p| area_yz(p)).sum())
            .collect();
        assert!((areas[0] - 0.4).abs() < 1e-3);
        assert!((areas[1] - 0.8).abs() < 1e-3);
        assert!((areas[2] - 0.4).abs() < 1e-3);
    }

    /// A sloped slab keeps its plain fill: a face point lies between its top and bottom, so nothing is split.
    #[test]
    fn a_sloped_slab_is_not_split() {
        let mut doc = metre_doc();
        let slab = doc.add_opo(OpoObject::new("Slab").with_value(
            "layers",
            json!([{"material": "brick_masonry", "thickness": 100.0}]),
        ));
        let face = vec![vec![
            [2.0, 0.0, 0.0],
            [2.0, 4.0, 0.0],
            [2.0, 4.0, 0.4],
            [2.0, 0.0, 0.2],
        ]];
        assert!(slab_section_layers(doc.state(), slab, &[cut_at_x(2.0)], &face).is_empty());
    }

    /// The area of a loop, by the shoelace formula, as a positive number.
    fn area(poly: &[[f64; 2]]) -> f64 {
        let twice: f64 = (0..poly.len())
            .map(|i| {
                let p = poly[i];
                let q = poly[(i + 1) % poly.len()];
                p[0] * q[1] - q[0] * p[1]
            })
            .sum();
        twice.abs() / 2.0
    }

    /// The cut face of a square wall section, s from 0 to 10 and z from 0 to 3.
    fn square_face() -> Vec<Vec<[f64; 2]>> {
        vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [0.0, 3.0]]]
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec<[f64; 2]>> {
        vec![vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]]
    }

    /// A two-layer wall cut square, along its length: its two layers are two strips of the face, each with its
    /// own material, and the two areas together give the whole face.
    #[test]
    fn a_two_layer_wall_cut_square_gives_a_strip_per_layer() {
        // The section line runs along x from -5 to 15; the layers are x 0..2 and x 2..4 of the wall.
        let layers = vec![
            (rect(0.0, -1.0, 2.0, 1.0), "brick".to_string()),
            (rect(2.0, -1.0, 4.0, 1.0), "insulation".to_string()),
        ];
        let bands = wall_bands([-5.0, 0.0], [15.0, 0.0], 0.0, 3.0, &layers);
        let faces = faces_by_material(&square_face(), &bands);
        assert_eq!(faces.len(), 2);
        assert_eq!(faces[0].0, "brick");
        assert_eq!(faces[1].0, "insulation");
        let brick: f64 = faces[0].1.iter().map(|p| area(p)).sum();
        let insulation: f64 = faces[1].1.iter().map(|p| area(p)).sum();
        // Each layer is 2 units along the line by 3 high, within the square's s 5..9.
        assert!((brick - 6.0).abs() < 1e-9);
        assert!((insulation - 6.0).abs() < 1e-9);
    }

    /// A wall cut at 45 degrees: the section line crosses the layer's area on a diagonal, so the stretch it
    /// covers is shorter than the area's width, and the band lies along the line.
    #[test]
    fn a_wall_cut_at_45_degrees_covers_the_diagonal_stretch() {
        // The layer is the square 0..4 by 0..4. The line runs from (-1,-1) to (5,5): inside for t 1/6 to 5/6.
        let loops = rect(0.0, 0.0, 4.0, 4.0);
        let intervals = inside_intervals([-1.0, -1.0], [5.0, 5.0], &loops);
        assert_eq!(intervals.len(), 1);
        assert!((intervals[0].0 - 1.0 / 6.0).abs() < 1e-9);
        assert!((intervals[0].1 - 5.0 / 6.0).abs() < 1e-9);
        let length = (6.0f64 * 6.0 * 2.0).sqrt();
        let stretch = (intervals[0].1 - intervals[0].0) * length;
        assert!((stretch - 4.0 * 2.0f64.sqrt()).abs() < 1e-9);
    }

    /// A slab with three layers, counted down from its top face: three bands, each a level band of the face.
    #[test]
    fn a_slab_with_three_layers_gives_three_bands_from_the_top() {
        let layers = vec![
            (0.1, "finish".to_string()),
            (0.2, "screed".to_string()),
            (0.1, "concrete".to_string()),
        ];
        let bands = slab_bands(3.0, 0.0, 10.0, &layers);
        let faces = faces_by_material(&square_face(), &bands);
        assert_eq!(faces.len(), 3);
        assert_eq!(
            faces.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(),
            ["finish", "screed", "concrete"]
        );
        let areas: Vec<f64> = faces
            .iter()
            .map(|f| f.1.iter().map(|p| area(p)).sum())
            .collect();
        assert!((areas[0] - 1.0).abs() < 1e-9);
        assert!((areas[1] - 2.0).abs() < 1e-9);
        assert!((areas[2] - 1.0).abs() < 1e-9);
    }

    /// With no layers found, there is nothing to hatch: the face gives no bands, and the caller keeps its fill.
    #[test]
    fn with_no_layers_the_face_gives_nothing() {
        assert!(faces_by_material(&square_face(), &[]).is_empty());
        let no_area = wall_bands(
            [-5.0, 0.0],
            [15.0, 0.0],
            0.0,
            3.0,
            &[(Vec::new(), "x".into())],
        );
        assert!(faces_by_material(&square_face(), &no_area).is_empty());
    }

    /// The front face of a wall sits where its location line puts it: the finish on the path, its far side, or
    /// the middle; a core line needs its core layer.
    #[test]
    fn the_front_face_follows_the_location_line() {
        let layers = [(100.0, false), (200.0, true), (50.0, false)];
        assert_eq!(front_offset_mm("finish_left", &layers), Some(0.0));
        assert_eq!(front_offset_mm("finish_right", &layers), Some(350.0));
        assert_eq!(front_offset_mm("wall_centre", &layers), Some(175.0));
        assert_eq!(front_offset_mm("core_centre", &layers), Some(200.0));
        assert_eq!(front_offset_mm("core_left", &[(100.0, false)]), None);
        assert_eq!(front_offset_mm("nowhere", &layers), None);
    }

    /// A straight wall's layers are strips of its path: a 4 m wall with two 100 mm layers from its finished
    /// left face has two strips of 0.1 m to its right, each 4 m long.
    #[test]
    fn a_straight_wall_gives_a_strip_per_layer_on_its_right() {
        let layers = [(100.0, "brick".to_string()), (100.0, "air".to_string())];
        let loops = wall_layer_loops([[0.0, 0.0], [4.0, 0.0]], 0.0, &layers, 1000.0);
        assert_eq!(loops.len(), 2);
        assert_eq!(loops[0].1, "brick");
        assert_eq!(loops[1].1, "air");
        let first: f64 = loops[0].0.iter().map(|p| area(p)).sum();
        // Left is +y for a path along +x, so the layers run to -y, from y = 0.
        assert!((first - 0.4).abs() < 1e-9);
        assert!(loops[0].0[0].iter().all(|p| p[1] <= 0.0 + 1e-12));
    }

    /// A metre model: a 0.2 m wall of two 0.1 m layers, cut square, gives two 0.1 m strips of the face's height.
    #[test]
    fn a_metre_model_wall_is_split_into_its_metre_layers() {
        let layers = vec![
            (rect(0.0, -0.05, 0.1, 0.05), "a".to_string()),
            (rect(0.1, -0.05, 0.2, 0.05), "b".to_string()),
        ];
        let face = vec![vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.5], [0.0, 2.5]]];
        let bands = wall_bands([-0.5, 0.0], [2.5, 0.0], 0.0, 2.5, &layers);
        let faces = faces_by_material(&face, &bands);
        assert_eq!(faces.len(), 2);
        let a: f64 = faces[0].1.iter().map(|p| area(p)).sum();
        assert!((a - 0.1 * 2.5).abs() < 1e-9);
    }
}
