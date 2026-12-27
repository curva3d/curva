//! A roof's overhang: its outline moved outward in plan, and its whole base lowered by
//! `overhang × tan(slope)`. With one slope all round every eave goes down by the same amount, so the
//! planes keep their slope and the ridge stays where it was; only the edges reach further. A gable's
//! ends move outward with the rest. Sides with different slopes are refused, since one drop could not
//! keep both slopes.

use crate::convert::MM;
use crate::roofs::{self, Values, gable_ends};
use crate::walls::WallError;
use curva_kernel::Point;
use serde_json::{Value, json};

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

/// How far the whole base of a roof comes down for `overhang`: `overhang × tan(slope)`, for the one
/// slope every sloped side shares. Zero when no side is sloped.
///
/// # Errors
///
/// [`OverhangRefusal::Slopes`] when two sloped sides differ; [`OverhangRefusal::Shape`] when the
/// overhang is negative.
pub fn overhang_drop(angles: &[f64], overhang: f64) -> Result<f64, OverhangRefusal> {
    if overhang < 0.0 {
        return Err(OverhangRefusal::Shape);
    }
    let sloped: Vec<f64> = angles.iter().copied().filter(|a| *a < 90.0).collect();
    let differ = sloped
        .first()
        .is_some_and(|first| sloped.iter().any(|a| (a - first).abs() > 1e-9));
    if differ {
        return Err(OverhangRefusal::Slopes);
    }
    Ok(sloped
        .first()
        .map_or(0.0, |a| overhang * a.to_radians().tan()))
}

/// The outline of `boundary` moved outward in plan by `overhang`, each side moved and its corners
/// where the moved sides meet. The heights are the drawn ones: the drop is applied to the whole
/// base by the caller (see [`overhang_drop`]).
///
/// # Errors
///
/// [`OverhangRefusal::Shape`] when the outline has fewer than three sides, a side has no length, or
/// the overhang is negative.
pub fn offset_outline(boundary: &[Point], overhang: f64) -> Result<Vec<Point>, OverhangRefusal> {
    let n = boundary.len();
    if n < 3 || overhang < 0.0 {
        return Err(OverhangRefusal::Shape);
    }
    let sides = sides(boundary, overhang)?;
    Ok((0..n)
        .map(|i| {
            let (x, y) = corner(&sides[(i + n - 1) % n], &sides[i]);
            [x, y, boundary[i][2]]
        })
        .collect())
}

/// One side of the outline moved out: a point on it and its direction.
struct Side {
    base: (f64, f64),
    dir: (f64, f64),
}

/// The sides of `boundary` moved outward by `overhang`.
fn sides(boundary: &[Point], overhang: f64) -> Result<Vec<Side>, OverhangRefusal> {
    let n = boundary.len();
    let twice_area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (boundary[i], boundary[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    // Outward for a counter-clockwise outline; the sign turns a clockwise one round.
    let sign = if twice_area >= 0.0 { 1.0 } else { -1.0 };
    let mut sides = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = (boundary[i], boundary[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            return Err(OverhangRefusal::Shape);
        }
        let (nx, ny) = (sign * dy / length, -sign * dx / length);
        sides.push(Side {
            base: (a[0] + overhang * nx, a[1] + overhang * ny),
            dir: (dx, dy),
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

/// The settings key of a roof's overhang, in metres. Taken out before the roof is evaluated.
pub const OVERHANG_KEY: &str = "overhang";

/// Sets a roof's overhang to `metres`; zero, or less, takes it away, so the roof is as it was.
pub fn set_overhang(values: &mut Values, metres: f64) {
    if metres > 0.0 {
        values.insert(OVERHANG_KEY.to_owned(), json!(metres));
    } else {
        values.remove(OVERHANG_KEY);
    }
}

/// The outline and settings a roof is built from with its overhang: the outline moved out in plan,
/// and the base lowered by the drop, which is the one slope's `tan` times the overhang. A roof
/// without an overhang is built as it is.
///
/// # Errors
///
/// When the roof's shape refuses the overhang, as [`OverhangRefusal`] says.
pub(crate) fn overhung(
    outline: &[Point],
    values: &Values,
    unit: f64,
) -> Result<(Vec<Point>, Values), WallError> {
    let overhang = values
        .get(OVERHANG_KEY)
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if overhang <= 0.0 {
        return Ok((outline.to_vec(), values.clone()));
    }
    let refused = |r: OverhangRefusal| WallError(r.key().to_owned());
    // The overhang is in metres, as the roof's lengths are; the outline is in the model's unit.
    let model = overhang * MM / unit;
    let angles = edge_angles(values, outline).map_err(refused)?;
    let drop = overhang_drop(&angles, model).map_err(refused)?;
    let moved = offset_outline(outline, model).map_err(refused)?;
    let mut settings = values.clone();
    let base = settings
        .get("elevation_offset")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    settings.insert(
        "elevation_offset".to_owned(),
        json!(base - drop * unit / MM),
    );
    Ok((moved, settings))
}

/// The courtyard holes a roof leaves open with these settings: each edge moved into its courtyard by the overhang,
/// so the eaves going out over a courtyard shrink its opening. The holes are kept as the walls give them, and only
/// the roof's own build shrinks them.
///
/// # Errors
///
/// A message when the overhang leaves a courtyard no opening: it is at least half the courtyard's width or depth.
pub(crate) fn holes_overhung(
    holes: &[Vec<Point>],
    values: &Values,
    unit: f64,
) -> Result<Vec<Vec<Point>>, WallError> {
    let overhang = values
        .get(OVERHANG_KEY)
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if overhang <= 0.0 {
        return Ok(holes.to_vec());
    }
    let model = overhang * MM / unit;
    holes
        .iter()
        .map(|hole| {
            let xs = hole.iter().map(|p| p[0]);
            let ys = hole.iter().map(|p| p[1]);
            let width = xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min);
            let depth = ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min);
            if 2.0 * model >= width.min(depth) {
                return Err(WallError(
                    "the overhang leaves no opening in a courtyard".to_owned(),
                ));
            }
            Ok(curva_document::follows_walls::hole_after_overhang(
                hole, model,
            ))
        })
        .collect()
}

/// Whether a roof with these settings can take its overhang on `outline`: the reason it cannot, as
/// the Properties panel and the command both show it. A roof without an overhang always can.
///
/// # Errors
///
/// As [`edge_angles`] and [`overhang_drop`] refuse.
pub fn check(values: &Values, outline: &[Point]) -> Result<(), OverhangRefusal> {
    let overhang = values
        .get(OVERHANG_KEY)
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if overhang <= 0.0 {
        return Ok(());
    }
    let angles = edge_angles(values, outline)?;
    overhang_drop(&angles, 1.0).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::{OverhangRefusal, edge_angles, offset_outline, overhang_drop};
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
    fn a_hip_moves_out_at_the_drawn_height_and_the_base_drops_by_overhang_times_tan() {
        let out = offset_outline(&RECT, 500.0).expect("a rectangle");
        let corners = [
            [-500.0, -500.0],
            [6500.0, -500.0],
            [6500.0, 4500.0],
            [-500.0, 4500.0],
        ];
        for (p, c) in out.iter().zip(corners) {
            assert!(close(p[0], c[0]) && close(p[1], c[1]), "{p:?} vs {c:?}");
            assert!(close(p[2], 0.0), "the outline stays flat: {}", p[2]);
        }
        let drop = overhang_drop(&[30.0; 4], 500.0).expect("one slope");
        assert!(close(drop, 500.0 * 30f64.to_radians().tan()), "drop {drop}");
    }

    #[test]
    fn a_gable_end_moves_out_with_the_rest_and_the_drop_is_the_same() {
        // Ridge along x: sides 1 and 3 slope, the gable ends 2 and 4 are at 90°.
        let values = values("gable", 30.0);
        let angles = edge_angles(&values, &RECT).expect("a gable");
        assert_eq!(angles, vec![30.0, 90.0, 30.0, 90.0]);
        let out = offset_outline(&RECT, 500.0).expect("a rectangle");
        assert!(close(out[1][0], 6500.0) && close(out[2][0], 6500.0));
        assert_eq!(
            overhang_drop(&angles, 500.0),
            overhang_drop(&[30.0; 4], 500.0),
            "a gable end does not change the drop"
        );
    }

    #[test]
    fn zero_overhang_leaves_the_outline_and_the_base_as_drawn() {
        let out = offset_outline(&RECT, 0.0).expect("a rectangle");
        for (p, q) in out.iter().zip(RECT) {
            assert!(close(p[0], q[0]) && close(p[1], q[1]) && close(p[2], q[2]));
        }
        assert!(close(
            overhang_drop(&[30.0; 4], 0.0).expect("one slope"),
            0.0
        ));
    }

    #[test]
    fn sides_with_different_slopes_are_refused() {
        assert_eq!(
            overhang_drop(&[30.0, 45.0, 30.0, 45.0], 500.0),
            Err(OverhangRefusal::Slopes)
        );
    }

    #[test]
    fn an_edge_list_naming_another_slope_is_refused() {
        let mut values = values("hip", 30.0);
        values.insert("edge_slopes".to_owned(), json!([[3, 40.0]]));
        let angles = edge_angles(&values, &RECT).expect("a hip");
        assert_eq!(angles, vec![30.0, 30.0, 40.0, 30.0]);
        assert_eq!(
            overhang_drop(&angles, 500.0),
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

#[cfg(test)]
mod courtyard_tests {
    use super::*;
    use curva_document::follows_walls::loop_area;

    fn court(side: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [side, 0.0, 0.0],
            [side, side, 0.0],
            [0.0, side, 0.0],
        ]
    }

    fn overhang(metres: f64) -> Values {
        serde_json::from_value(json!({ (OVERHANG_KEY): metres })).expect("values")
    }

    #[test]
    fn a_six_metre_courtyard_under_500_mm_eaves_leaves_a_five_metre_opening() {
        // Millimetre model: the 6 m court is 6000 mm square; 0.5 m of eave moves each edge 500 mm in.
        let shrunk =
            holes_overhung(&[court(6000.0)], &overhang(0.5), 1.0).expect("an opening is left");
        assert!(
            (loop_area(&shrunk[0]) - 25e6).abs() < 1.0,
            "{}",
            loop_area(&shrunk[0])
        );
    }

    #[test]
    fn eaves_that_close_a_courtyard_are_refused_and_no_roof_without_overhang_changes_it() {
        assert!(holes_overhung(&[court(6000.0)], &overhang(3.5), 1.0).is_err());
        let kept = holes_overhung(&[court(6000.0)], &Values::new(), 1.0).expect("no overhang");
        assert!((loop_area(&kept[0]) - 36e6).abs() < 1.0);
    }
}
