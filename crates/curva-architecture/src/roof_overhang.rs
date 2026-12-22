//! A roof's overhang: its outline moved outward, and its eaves lowered by `overhang × tan(slope)`,
//! so the sloped planes still pass through the drawn outline. A gable's ends move outward and go
//! no lower. This needs every sloped side to share one slope; otherwise it is refused, because a
//! single drop cannot keep both slopes through the drawn outline.

use crate::roofs::{self, Values, gable_ends};
use curva_kernel::Point;
use serde_json::Value;

/// Why a roof cannot take an overhang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverhangRefusal {
    /// Two sloped sides have different slopes.
    Slopes,
    /// A shed or a roof set by its ridge height, or an outline with no usable sides.
    Shape,
}

impl OverhangRefusal {
    /// The message key of this refusal.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Slopes => "error.roofoverhang.slopes",
            Self::Shape => "error.roofoverhang.shape",
        }
    }
}

/// The slope of each edge of a roof on `boundary`, in degrees (90 for a gable end), edge 1 first.
/// A roof's own slope is given to every edge the edge list does not name.
///
/// # Errors
///
/// When the roof is a shed or set by its ridge height, or a gable on an outline that is not an
/// axis-aligned rectangle.
pub fn edge_angles(values: &Values, boundary: &[Point]) -> Result<Vec<f64>, OverhangRefusal> {
    if values.get("slope_mode").and_then(Value::as_str) == Some("height") {
        return Err(OverhangRefusal::Shape);
    }
    let form = values
        .get("form")
        .and_then(Value::as_str)
        .unwrap_or("gable");
    let slope = values
        .get("slope")
        .and_then(Value::as_f64)
        .unwrap_or(roofs::DEFAULT_SLOPE);
    let count = boundary.len();
    let mut angles = vec![slope; count];
    match form {
        "gable" => {
            let along = values
                .get("ridge_along")
                .and_then(Value::as_str)
                .unwrap_or("auto");
            let ends = gable_ends(boundary, along).ok_or(OverhangRefusal::Shape)?;
            for end in ends {
                angles[end as usize - 1] = 90.0;
            }
        }
        "hip" | "by_edge" => {}
        _ => return Err(OverhangRefusal::Shape),
    }
    if let Some(list) = values.get("edge_slopes").and_then(Value::as_array) {
        for entry in list {
            let edge = entry.get(0).and_then(Value::as_u64);
            let angle = entry.get(1).and_then(Value::as_f64);
            let (Some(edge), Some(angle)) = (edge, angle) else {
                continue;
            };
            if (1..=count as u64).contains(&edge) {
                angles[edge as usize - 1] = angle;
            }
        }
    }
    Ok(angles)
}

/// The outline of a roof with `overhang` mm of overhang: each side moved outward by `overhang`,
/// its corners where the moved sides meet, and its height lowered by `overhang × tan(slope)` at
/// the sloped sides. A gable end (90°) moves outward at the height of its corners, which sit on
/// the eaves. `angles` is each side's slope, edge 1 first, as [`edge_angles`] gives it.
///
/// # Errors
///
/// [`OverhangRefusal::Slopes`] when two sloped sides differ; [`OverhangRefusal::Shape`] when the
/// outline has fewer than three sides, a side has no length, or the counts disagree.
pub fn overhang_outline(
    boundary: &[Point],
    angles: &[f64],
    overhang: f64,
) -> Result<Vec<Point>, OverhangRefusal> {
    let n = boundary.len();
    if n < 3 || angles.len() != n || overhang < 0.0 {
        return Err(OverhangRefusal::Shape);
    }
    let sloped: Vec<f64> = angles.iter().copied().filter(|a| *a < 90.0).collect();
    let differ = sloped
        .first()
        .is_some_and(|first| sloped.iter().any(|a| (a - first).abs() > 1e-9));
    if differ {
        return Err(OverhangRefusal::Slopes);
    }
    let sides = sides(boundary, angles, overhang)?;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = &sides[(i + n - 1) % n];
        let this = &sides[i];
        let (x, y) = corner(prev, this);
        let drop = prev.drop.min(this.drop);
        out.push([x, y, boundary[i][2] + drop]);
    }
    Ok(out)
}

/// One side of the outline moved out: a point on it, its direction, and its drop in height.
struct Side {
    base: (f64, f64),
    dir: (f64, f64),
    drop: f64,
}

/// The sides of `boundary` moved outward by `overhang`, with their drops.
fn sides(boundary: &[Point], angles: &[f64], overhang: f64) -> Result<Vec<Side>, OverhangRefusal> {
    let n = boundary.len();
    let twice_area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (boundary[i], boundary[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if twice_area >= 0.0 { 1.0 } else { -1.0 };
    let mut sides = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = (boundary[i], boundary[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            return Err(OverhangRefusal::Shape);
        }
        // Outward for a counter-clockwise outline; the sign turns a clockwise one round.
        let (nx, ny) = (sign * dy / length, -sign * dx / length);
        let drop = if angles[i] >= 90.0 {
            0.0
        } else {
            -overhang * angles[i].to_radians().tan()
        };
        sides.push(Side {
            base: (a[0] + overhang * nx, a[1] + overhang * ny),
            dir: (dx, dy),
            drop,
        });
    }
    Ok(sides)
}

/// Where two moved sides meet, in plan. Parallel sides (a straight run) meet at the moved point of
/// the later side.
fn corner(prev: &Side, this: &Side) -> (f64, f64) {
    let (d0, d1) = (prev.dir, this.dir);
    let cross = d0.0 * d1.1 - d0.1 * d1.0;
    if cross.abs() < 1e-9 {
        return this.base;
    }
    let (ox, oy) = (this.base.0 - prev.base.0, this.base.1 - prev.base.1);
    let t = (ox * d1.1 - oy * d1.0) / cross;
    (prev.base.0 + t * d0.0, prev.base.1 + t * d0.1)
}

#[cfg(test)]
mod tests {
    use super::{OverhangRefusal, edge_angles, overhang_outline};
    use crate::roofs::values;
    use curva_kernel::Point;
    use serde_json::json;

    /// A 6 × 4 m outline in millimetres, counter-clockwise from the origin.
    const RECT: [Point; 4] = [
        [0.0, 0.0, 0.0],
        [6000.0, 0.0, 0.0],
        [6000.0, 4000.0, 0.0],
        [0.0, 4000.0, 0.0],
    ];

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_hip_moves_out_and_its_eaves_drop_by_overhang_times_tan() {
        let drop = -500.0 * 30f64.to_radians().tan();
        let out = overhang_outline(&RECT, &[30.0; 4], 500.0).expect("a rectangle");
        let corners = [
            [-500.0, -500.0],
            [6500.0, -500.0],
            [6500.0, 4500.0],
            [-500.0, 4500.0],
        ];
        for (p, c) in out.iter().zip(corners) {
            assert!(close(p[0], c[0]) && close(p[1], c[1]), "{p:?} vs {c:?}");
            assert!(close(p[2], drop), "drop {} vs {drop}", p[2]);
        }
    }

    #[test]
    fn a_gable_end_moves_out_without_lowering_its_side() {
        // Ridge along x: sides 1 and 3 slope, the gable ends 2 and 4 are at 90°.
        let values = values("gable", 30.0);
        let angles = edge_angles(&values, &RECT).expect("a gable");
        assert_eq!(angles, vec![30.0, 90.0, 30.0, 90.0]);
        let drop = -500.0 * 30f64.to_radians().tan();
        let out = overhang_outline(&RECT, &angles, 500.0).expect("a rectangle");
        // The end at x = 6000 moves to x = 6500; its corners are on the eaves, so they sit at the
        // eaves' drop, and the end itself is not lowered further.
        assert!(close(out[1][0], 6500.0) && close(out[2][0], 6500.0));
        assert!(close(out[1][2], drop) && close(out[2][2], drop));
    }

    #[test]
    fn zero_overhang_leaves_the_outline_as_drawn() {
        let out = overhang_outline(&RECT, &[30.0; 4], 0.0).expect("a rectangle");
        for (p, q) in out.iter().zip(RECT) {
            assert!(close(p[0], q[0]) && close(p[1], q[1]) && close(p[2], q[2]));
        }
    }

    #[test]
    fn sides_with_different_slopes_are_refused_and_nothing_is_made() {
        let refused = overhang_outline(&RECT, &[30.0, 45.0, 30.0, 45.0], 500.0);
        assert_eq!(refused, Err(OverhangRefusal::Slopes));
    }

    #[test]
    fn an_edge_list_names_its_own_slopes_and_gable_ends_stay_at_90() {
        let mut values = values("hip", 30.0);
        values.insert("edge_slopes".to_owned(), json!([[3, 40.0]]));
        let angles = edge_angles(&values, &RECT).expect("a hip");
        assert_eq!(angles, vec![30.0, 30.0, 40.0, 30.0]);
        assert_eq!(
            overhang_outline(&RECT, &angles, 500.0),
            Err(OverhangRefusal::Slopes),
            "a side at another slope is refused"
        );
    }

    #[test]
    fn a_shed_and_a_roof_set_by_height_are_refused() {
        assert_eq!(
            edge_angles(&values("shed", 10.0), &RECT),
            Err(OverhangRefusal::Shape)
        );
        let mut by_height = values("hip", 30.0);
        by_height.insert("slope_mode".to_owned(), json!("height"));
        assert_eq!(edge_angles(&by_height, &RECT), Err(OverhangRefusal::Shape));
    }
}
