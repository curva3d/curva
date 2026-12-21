//! Roofs (spec `docs/specs/roofs.md`, step 1): a slab whose top is a plane sloping up from its
//! low edge. OPO's slab is built as one tall prism over the footprint, and each layer is the band
//! between two parallel sloped planes, so every layer keeps its own thickness measured vertically,
//! as the layers of a flat slab do.
//!
//! Lengths are in the model's unit. `layers` are (thickness in millimetres, material), top to
//! bottom, as a slab's layers are.

use crate::convert::MM;
use crate::slabs;
use crate::walls::{WallError, failed};
use curva_kernel::{Body, Curve, Point};
use serde_json::{Value, json};

/// The roof's solids, one per layer, top to bottom, where they stand. `outline` is its closed
/// corners at the height of the low edge, `low_edge` the index of the edge (from corner `i` to
/// `i + 1`) that sits at that height, and `slope_deg` the rise of the top from the low edge.
///
/// # Errors
///
/// When the outline is not a closed flat polygon, the slope is not in [0, 89) degrees, or a cut
/// cannot be made.
pub fn solids(
    outline: &[Point],
    low_edge: usize,
    slope_deg: f64,
    layers: &[(f64, &str)],
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    if outline.len() < 3 || !(0.0..89.0).contains(&slope_deg) || layers.is_empty() {
        return Err(WallError(
            "a roof needs an outline, a slope under 89 degrees and layers".into(),
        ));
    }
    let n = outline.len();
    let (p0, p1) = (outline[low_edge % n], outline[(low_edge + 1) % n]);
    let z0 = p0[2];
    let tan = slope_deg.to_radians().tan();
    let e = unit2([p1[0] - p0[0], p1[1] - p0[1]])
        .ok_or_else(|| WallError("a zero-length low edge".into()))?;
    // The horizontal direction in from the low edge, towards the outline's middle.
    let mut d = [-e[1], e[0]];
    let centre = outline.iter().fold([0.0, 0.0], |c, p| [c[0] + p[0], c[1] + p[1]]);
    let (cx, cy) = (centre[0] / n as f64, centre[1] / n as f64);
    if (cx - p0[0]) * d[0] + (cy - p0[1]) * d[1] < 0.0 {
        d = [-d[0], -d[1]];
    }
    let reach = outline
        .iter()
        .map(|p| ((p[0] - p0[0]).powi(2) + (p[1] - p0[1]).powi(2)).sqrt())
        .fold(0.0, f64::max)
        .max(1.0);
    // Layer thicknesses are given in millimetres; the cuts work in the model's unit.
    let to_model = 1.0 / unit;
    let thickness: f64 = layers.iter().map(|(t, _)| t * to_model).sum();
    // The top rises to `rise` above the low edge at most; the prism goes above that and below
    // the bottom of the lowest layer.
    let rise = 2.0 * reach * tan + 1.0;
    let raised: Vec<Point> = outline.iter().map(|p| [p[0], p[1], z0 + rise]).collect();
    let tall = rise + thickness + 2.0 * reach;
    let mut values = serde_json::Map::new();
    values.insert(
        "layers".to_owned(),
        Value::Array(vec![json!({
            "material": "roof_prism",
            "thickness": tall * unit / MM,
            "function": "structure",
            "core": true,
        })]),
    );
    let mut prism = slabs::solids(&raised, &[], &values, unit)?
        .into_iter()
        .next()
        .ok_or_else(|| WallError("the roof prism is empty".into()))?;
    // Height of the roof's plane `cut` below its top, above the point `p`, measured vertically.
    let plane_height = |cut: f64, p: Point| -> f64 {
        let along = (p[0] - p0[0]) * d[0] + (p[1] - p0[1]) * d[1];
        z0 - cut + tan * along
    };
    let sheet = |cut: f64| -> Result<Body, WallError> {
        let at = |s_e: f64, s_d: f64| -> Point {
            [
                p0[0] + e[0] * s_e + d[0] * s_d,
                p0[1] + e[1] * s_e + d[1] * s_d,
                z0 - cut + tan * s_d,
            ]
        };
        let big = 4.0 * reach + 1.0;
        let corners = vec![
            at(-big, -big),
            at(big, -big),
            at(big, big),
            at(-big, big),
        ];
        let curve = Curve::polyline(corners, true).map_err(failed)?;
        Body::planar(&[curve]).map_err(failed)
    };
    let mut out = Vec::new();
    let mut cum = 0.0;
    for (t, _material) in layers {
        let top_cut = cum;
        cum += t * to_model;
        let bottom_cut = cum;
        // The band: below the plane at its top, and above the plane at its bottom.
        let below_top = keep_side(&prism, &sheet(top_cut)?, |c| {
            c[2] < plane_height(top_cut, c)
        })?;
        let band = keep_side(&below_top, &sheet(bottom_cut)?, |c| {
            c[2] > plane_height(bottom_cut, c)
        })?;
        out.push(band);
        // What is left for the layers below: the part below this layer's bottom plane.
        prism = keep_side(&prism, &sheet(bottom_cut)?, |c| {
            c[2] < plane_height(bottom_cut, c)
        })?;
    }
    Ok(out)
}

fn unit2(v: [f64; 2]) -> Option<[f64; 2]> {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    (l > 1e-12).then(|| [v[0] / l, v[1] / l])
}

/// The part of `body` cut by `sheet` that lies on the side `keep` accepts of the sheet.
fn keep_side(
    body: &Body,
    sheet: &Body,
    keep: impl Fn(Point) -> bool,
) -> Result<Body, WallError> {
    match body.split_by(sheet).map_err(failed)? {
        None => {
            let c = body.centroid().map_err(failed)?;
            if keep(c) {
                Ok(body.clone())
            } else {
                Err(WallError("a roof layer is cut away entirely".into()))
            }
        }
        Some((a, b)) => {
            if keep(a.centroid().map_err(failed)?) {
                Ok(a)
            } else if keep(b.centroid().map_err(failed)?) {
                Ok(b)
            } else {
                Err(WallError("neither part of a roof cut is on the kept side".into()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Shape;

    /// A 6 m by 4 m footprint at height `z`, corners counter-clockwise.
    fn footprint(z: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, z],
            [6000.0, 0.0, z],
            [6000.0, 4000.0, z],
            [0.0, 4000.0, z],
        ]
    }

    fn measured(solids: &[Body]) -> (f64, f64, f64) {
        let volume: f64 = solids.iter().map(|b| b.volume().expect("a solid")).sum();
        let bounds: Vec<_> = solids
            .iter()
            .filter_map(|b| Shape::Body(b.clone()).bounds())
            .collect();
        let low = bounds.iter().map(|b| b.0[2]).fold(f64::MAX, f64::min);
        let high = bounds.iter().map(|b| b.1[2]).fold(f64::MIN, f64::max);
        (volume, low, high)
    }

    #[test]
    fn a_roof_keeps_its_thickness_and_rises_from_the_low_edge() {
        // The low edge is the first (y = 0), at z = 0; the top rises 30 degrees towards y = 4000.
        let layers = [(60.0, "screed"), (30.0, "insulation"), (200.0, "concrete")];
        let solids = solids(&footprint(0.0), 0, 30.0, &layers, 1.0).expect("builds");
        assert_eq!(solids.len(), 3, "one solid per layer");
        let (volume, low, high) = measured(&solids);
        // Each vertical column is 290 mm thick, so the volume is the footprint times 290 mm.
        assert!((volume - 6000.0 * 4000.0 * 290.0).abs() < 1e5, "{volume}");
        // The bottom is 290 mm below the low edge; the top at the far edge is 4000 tan 30 high.
        assert!((low + 290.0).abs() < 1e-3, "{low}");
        assert!((high - 4000.0 * 30f64.to_radians().tan()).abs() < 1e-3, "{high}");
    }

    #[test]
    fn a_flat_roof_is_a_slab() {
        let layers = [(290.0, "concrete")];
        let solids = solids(&footprint(0.0), 0, 0.0, &layers, 1.0).expect("builds");
        let (volume, low, high) = measured(&solids);
        assert!((volume - 6000.0 * 4000.0 * 290.0).abs() < 1e5, "{volume}");
        // Flat, its top at the low edge (z = 0) and its bottom 290 mm below.
        assert!((low + 290.0).abs() < 1e-3 && high.abs() < 1e-3, "{low} {high}");
    }

    #[test]
    fn a_steep_slope_is_refused_past_89_degrees() {
        assert!(solids(&footprint(0.0), 0, 89.5, &[(290.0, "c")], 1.0).is_err());
    }
}
