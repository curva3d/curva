//! A section's cut face split into the layers it passes, with each layer's material. Works in the section
//! plane, where a point is `[s, z]`: `s` runs along the section line and `z` is height. A wall's layers are
//! upright strips, one or more stretches of the section line each; a slab's layers are level bands counted
//! down from its top. A face with no layers found gives nothing, and the caller keeps the plain cut fill.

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

#[cfg(test)]
mod tests {
    use super::*;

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
