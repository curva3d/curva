//! Matching an object's own record to its geometry as it is now (22 December 2026, the owner's
//! rule through the coordinator). A record stores the points its object had when it was saved and
//! the object's own data. When the file is opened again:
//! - if the points only moved, turned or were scaled evenly, the record applies, moved the same way;
//! - if the shape changed, the geometry stays as it is in the file, the record is dropped, and the
//!   import report says so, so an edit made in Rhino is never overwritten.

/// A point.
pub type Point = [f64; 3];

/// A movement that takes one set of points to another: scale, turn, then move.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    /// The uniform scale (1 when only moved or turned).
    pub scale: f64,
    /// The turn, as a 3 by 3 matrix, rows first.
    pub turn: [[f64; 3]; 3],
    /// The move, after the scale and turn.
    pub translation: Point,
}

impl Motion {
    /// The movement of one point.
    #[must_use]
    pub fn apply(&self, p: Point) -> Point {
        let r = self.turn;
        let v = [self.scale * p[0], self.scale * p[1], self.scale * p[2]];
        std::array::from_fn(|i| {
            r[i][0] * v[0] + r[i][1] * v[1] + r[i][2] * v[2] + self.translation[i]
        })
    }
}

/// What to do with a record when its object is opened.
#[derive(Clone, Debug, PartialEq)]
pub enum Reconciled {
    /// The points are where they were: the record applies as it is.
    Same,
    /// The points moved, turned or were scaled evenly: the record applies, moved the same way.
    Moved(Motion),
    /// The shape changed, or the points cannot be matched: the record is dropped.
    Changed,
}

/// Compares the points a record was saved with (`old`) with the object's points now (`new`).
#[must_use]
pub fn reconcile(old: &[Point], new: &[Point]) -> Reconciled {
    if old.len() != new.len() || old.is_empty() {
        return Reconciled::Changed;
    }
    let size = extent(old).max(1e-12);
    let tolerance = 1e-6 * size.max(extent(new));
    if old.iter().zip(new).all(|(a, b)| dist(*a, *b) <= tolerance) {
        return Reconciled::Same;
    }
    let Some(motion) = motion_between(old, new) else {
        return Reconciled::Changed;
    };
    let fits = old
        .iter()
        .zip(new)
        .all(|(a, b)| dist(motion.apply(*a), *b) <= tolerance);
    if fits {
        Reconciled::Moved(motion)
    } else {
        Reconciled::Changed
    }
}

/// The movement that takes the first points of `old` onto those of `new`, found from a frame of
/// up to three points that are not in a line. `None` when the points cannot make a frame.
fn motion_between(old: &[Point], new: &[Point]) -> Option<Motion> {
    let f_old = frame(old)?;
    let f_new = frame(new)?;
    let scale = dist(new[0], new[1]) / dist(old[0], old[1]).max(1e-300);
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        return None;
    };
    // Turn: the matrix that takes old's frame axes onto new's.
    let turn = mul(&transpose(&f_new), &f_old);
    let translation = {
        let turned = apply3(
            &turn,
            [scale * old[0][0], scale * old[0][1], scale * old[0][2]],
        );
        std::array::from_fn(|i| new[0][i] - turned[i])
    };
    Some(Motion {
        scale,
        turn,
        translation,
    })
}

/// An orthonormal frame (rows) from the first points of a set that are not in a line.
fn frame(points: &[Point]) -> Option<[[f64; 3]; 3]> {
    let a = *points.first()?;
    let b = *points.get(1)?;
    let x = unit(sub(b, a))?;
    let rest = points.iter().skip(2).map(|p| sub(*p, a));
    let mut y = None;
    for v in rest {
        let perp = sub(v, scaled(x, dot(v, x)));
        if let Some(u) = unit(perp) {
            y = Some(u);
            break;
        }
    }
    let y = y.unwrap_or_else(|| {
        // Only two points, or all in a line: any axis at right angles to the line will do.
        let helper = if x[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        unit(sub(helper, scaled(x, dot(helper, x)))).unwrap_or([0.0, 1.0, 0.0])
    });
    let z = cross(x, y);
    Some([x, y, z])
}

fn extent(points: &[Point]) -> f64 {
    let mut worst: f64 = 0.0;
    for p in points {
        for q in points {
            worst = worst.max(dist(*p, *q));
        }
    }
    worst
}

fn dist(a: Point, b: Point) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scaled(a: Point, k: f64) -> Point {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Point) -> Option<Point> {
    let n = dot(a, a).sqrt();
    (n > 1e-12).then(|| scaled(a, 1.0 / n))
}

fn transpose(m: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}

fn mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn apply3(m: &[[f64; 3]; 3], p: Point) -> Point {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [2.0, 7.0, 1.0],
            [-3.0, 4.0, 5.0],
        ]
    }

    /// A rotation about z by 30 degrees, then a move, then an even scale by 2.
    fn move_turn_scale(points: &[Point]) -> Vec<Point> {
        let (s, c) = 30f64.to_radians().sin_cos();
        points
            .iter()
            .map(|p| {
                let r = [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]];
                [2.0 * r[0] + 5.0, 2.0 * r[1] - 3.0, 2.0 * r[2] + 1.0]
            })
            .collect()
    }

    #[test]
    fn unchanged_points_are_the_same() {
        assert_eq!(reconcile(&triangle(), &triangle()), Reconciled::Same);
    }

    #[test]
    fn moved_turned_and_scaled_points_are_moved_the_same_way() {
        let old = triangle();
        let new = move_turn_scale(&old);
        match reconcile(&old, &new) {
            Reconciled::Moved(motion) => {
                assert!((motion.scale - 2.0).abs() < 1e-9, "{motion:?}");
                for (a, b) in old.iter().zip(&new) {
                    assert!(dist(motion.apply(*a), *b) < 1e-7);
                }
            }
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn a_changed_shape_is_changed() {
        let old = triangle();
        let mut new = move_turn_scale(&old);
        new[3][1] += 4.0;
        assert_eq!(reconcile(&old, &new), Reconciled::Changed);
    }

    #[test]
    fn a_different_count_is_changed() {
        assert_eq!(
            reconcile(&triangle(), &triangle()[..3]),
            Reconciled::Changed
        );
    }

    #[test]
    fn a_line_moved_along_its_length_is_moved() {
        let old = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        let new = vec![[1.0, 2.0, 0.0], [11.0, 2.0, 0.0]];
        assert!(matches!(reconcile(&old, &new), Reconciled::Moved(_)));
    }
}

/// What the import does with an object's own record, once its points are compared.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    /// The object's own data, when its record applies (moved as the object was, when it moved).
    pub data: Option<Vec<u8>>,
    /// The movement the data went through, when the object moved, turned or scaled.
    pub motion: Option<Motion>,
    /// True when the shape changed: the record is dropped and the import report names the object.
    pub detached: bool,
}

/// Matches an object's Curva record among its records with its points now. Records of other
/// classes are left alone. A record that cannot be read counts as changed, so the geometry stays.
#[must_use]
pub fn apply_to_object(
    records: &[(crate::archive::Uuid, Vec<u8>)],
    points_now: &[Point],
) -> Option<Applied> {
    let (_, bytes) = records
        .iter()
        .find(|(class, _)| *class == crate::own_record::CURVA_CLASS)?;
    let decoded = match crate::own_record::decode(bytes) {
        crate::own_record::Decoded::Current { body, .. } => body,
        crate::own_record::Decoded::Newer { .. } | crate::own_record::Decoded::Damaged(_) => {
            return Some(Applied {
                data: None,
                motion: None,
                detached: true,
            });
        }
    };
    let Some((old, data)) = crate::own_record::read_shape_body(&decoded) else {
        return Some(Applied {
            data: None,
            motion: None,
            detached: true,
        });
    };
    Some(match reconcile(&old, points_now) {
        Reconciled::Same => Applied {
            data: Some(data),
            motion: None,
            detached: false,
        },
        Reconciled::Moved(motion) => Applied {
            data: Some(data),
            motion: Some(motion),
            detached: false,
        },
        Reconciled::Changed => Applied {
            data: None,
            motion: None,
            detached: true,
        },
    })
}

#[cfg(test)]
mod apply_tests {
    use super::*;
    use crate::own_record::{CURVA_CLASS, encode, shape_body};

    fn record(points: &[Point]) -> Vec<(crate::archive::Uuid, Vec<u8>)> {
        vec![(CURVA_CLASS, encode(0, &shape_body(points, b"wall type")))]
    }

    #[test]
    fn a_moved_object_keeps_its_data_and_the_movement() {
        let old = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        let new = vec![[100.0, 0.0, 0.0], [5100.0, 0.0, 0.0]];
        let applied = apply_to_object(&record(&old), &new).unwrap();
        assert_eq!(applied.data.as_deref(), Some(&b"wall type"[..]));
        assert!(applied.motion.is_some());
        assert!(!applied.detached);
    }

    #[test]
    fn a_reshaped_object_is_detached_and_its_data_dropped() {
        // Three points, one of them moved on its own: no movement of the whole fits.
        let old = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0], [5000.0, 3000.0, 0.0]];
        let new = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0], [5000.0, 3800.0, 0.0]];
        let applied = apply_to_object(&record(&old), &new).unwrap();
        assert!(applied.detached);
        assert_eq!(applied.data, None);
    }

    /// Two points define a movement, turn and scale alone, so a single line whose end moves is
    /// taken as moved, turned and scaled: a line has no shape of its own to tell them apart.
    #[test]
    fn a_line_whose_end_moved_is_taken_as_moved() {
        let old = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        let new = vec![[0.0, 0.0, 0.0], [5000.0, 800.0, 0.0]];
        assert!(!apply_to_object(&record(&old), &new).unwrap().detached);
    }

    #[test]
    fn an_object_without_its_record_gets_nothing() {
        assert_eq!(apply_to_object(&[], &[[0.0; 3]]), None);
    }
}
