//! A wall's net quantities: its body less what the columns standing in it take. The wall's body
//! stays as it is; only the reading changes. Properties, the measure and the schedules read a
//! wall's volume from here, so a number reads the same wherever it is shown.

use crate::{Document, Shape};
use curva_kernel::{Body, Combine, KernelError, Point};

/// A wall's net volume in cubic metres. `failed` is set when a boolean failed: then nothing is
/// taken off and the gross volume is shown, so a wrong number is never shown silently.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetVolume {
    /// The net volume, in cubic metres.
    pub m3: f64,
    /// Whether a boolean failed, so the gross volume is shown instead.
    pub failed: bool,
}

/// The volume of the wall's bodies less the part of them that the columns share, in cubic metres.
/// `millimetres` is the document unit in millimetres. The columns are joined first, so two columns
/// overlapping inside the wall take their shared part off once.
#[must_use]
pub fn net_volume_m3(wall: &[Body], columns: &[Body], millimetres: f64) -> NetVolume {
    let scale = (millimetres / 1000.0).powi(3);
    let gross = match sum_volumes(wall) {
        Ok(gross) => gross,
        Err(_) => {
            return NetVolume {
                m3: 0.0,
                failed: true,
            };
        }
    };
    let shared = match shared_volume(wall, columns) {
        Ok(shared) => shared,
        Err(_) => {
            return NetVolume {
                m3: gross * scale,
                failed: true,
            };
        }
    };
    NetVolume {
        m3: (gross - shared).max(0.0) * scale,
        failed: false,
    }
}

fn sum_volumes(bodies: &[Body]) -> Result<f64, KernelError> {
    bodies.iter().map(Body::volume).sum()
}

/// The volume the wall's bodies share with the columns, counted once: the wall against the union
/// of the columns. Nothing shared is 0.
fn shared_volume(wall: &[Body], columns: &[Body]) -> Result<f64, KernelError> {
    let mut union: Option<Body> = None;
    for column in columns {
        union = Some(match union {
            None => column.clone(),
            Some(so_far) => match so_far.combined(column, Combine::Union)? {
                Some(joined) => joined,
                None => return Ok(0.0),
            },
        });
    }
    let Some(union) = union else {
        return Ok(0.0);
    };
    let mut shared = 0.0;
    for body in wall {
        if let Some(part) = body.combined(&union, Combine::Intersection)? {
            shared += part.volume()?;
        }
    }
    Ok(shared)
}

/// The OPO type of a column, whose built solids the wall gives up their shared volume to.
use crate::opo::COLUMN_TYPE;

/// A wall's net volume read from the document: its built solids in their places (the bodies the
/// cuts take), less what the columns standing in it share. Columns are found by their bounding
/// boxes first. `None` when the wall is not built.
#[must_use]
pub fn of_wall(doc: &Document, wall: u64) -> Option<NetVolume> {
    let walls = world_bodies(doc, wall)?;
    let (lo, hi) = bounds_of(&walls)?;
    let columns: Vec<Body> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.id != wall && matches!(&o.shape, Shape::Opo(x) if x.opo_type == COLUMN_TYPE))
        .filter_map(|o| world_bodies(doc, o.id))
        .flatten()
        .filter(|body| {
            bounds_of(std::slice::from_ref(body))
                .is_some_and(|(a, b)| boxes_overlap((a, b), (lo, hi)))
        })
        .collect();
    Some(net_volume_m3(
        &walls,
        &columns,
        doc.state().unit.millimetres(),
    ))
}

/// The solids an object's built copy draws, in their places in the model.
fn world_bodies(doc: &Document, id: u64) -> Option<Vec<Body>> {
    let instance = doc.opo_object(id)?.instance()?;
    Some(
        doc.instance_shapes(&instance)
            .into_iter()
            .filter_map(|(shape, _)| shape.body().filter(|b| b.is_solid()).cloned())
            .collect(),
    )
}

/// The box round a set of solids, or `None` when one has no bounds.
fn bounds_of(bodies: &[Body]) -> Option<(Point, Point)> {
    let mut out: Option<(Point, Point)> = None;
    for body in bodies {
        let (a, b) = body.bounds().ok()?;
        out = Some(match out {
            None => (a, b),
            Some((lo, hi)) => (
                std::array::from_fn(|k| lo[k].min(a[k])),
                std::array::from_fn(|k| hi[k].max(b[k])),
            ),
        });
    }
    out
}

/// Whether two boxes meet or overlap on every axis.
fn boxes_overlap((a_lo, a_hi): (Point, Point), (b_lo, b_hi): (Point, Point)) -> bool {
    (0..3).all(|k| a_lo[k] <= b_hi[k] && b_lo[k] <= a_hi[k])
}

/// A wall's length in metres, and its gross and net areas in square metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallFigures {
    /// The length of its path, in metres.
    pub length_m: f64,
    /// Its length times its height, in square metres.
    pub gross_m2: f64,
    /// Its gross area less the openings in it, in square metres, never below zero.
    pub net_m2: f64,
}

/// The length of a path in the document's units: the sum of its segments.
#[must_use]
pub fn path_length_units(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum()
}

/// A wall's length, gross area and net area. `height_m` is the wall's height in metres,
/// `openings_m2` the area of the openings in it, and `millimetres` the document's unit in
/// millimetres.
#[must_use]
pub fn wall_figures(
    path: &[Point],
    height_m: f64,
    millimetres: f64,
    openings_m2: f64,
) -> WallFigures {
    let length_m = path_length_units(path) * millimetres / 1000.0;
    let gross_m2 = length_m * height_m;
    WallFigures {
        length_m,
        gross_m2,
        net_m2: (gross_m2 - openings_m2).max(0.0),
    }
}

#[cfg(test)]
mod figure_tests {
    use super::wall_figures;

    #[test]
    fn a_metre_wall_of_four_metres_three_high_with_two_square_metres_of_openings() {
        let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let figures = wall_figures(&path, 3.0, 1.0, 2.0);
        assert!((figures.length_m - 4.0).abs() < 1e-9);
        assert!((figures.gross_m2 - 12.0).abs() < 1e-9);
        assert!((figures.net_m2 - 10.0).abs() < 1e-9);
    }

    #[test]
    fn a_wall_of_four_metres_in_a_metre_model_is_four_metres_long() {
        let path = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let figures = wall_figures(&path, 3.0, 1000.0, 2.0);
        assert!(
            (figures.length_m - 4.0).abs() < 1e-9,
            "{}",
            figures.length_m
        );
        assert!((figures.gross_m2 - 12.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall 1000 long, 300 thick and 3000 high in millimetres, built in a model whose unit is
    /// `unit_mm` millimetres.
    fn wall(unit_mm: f64) -> Body {
        let s = 1.0 / unit_mm;
        Body::cuboid([0.0, 0.0, 0.0], [1000.0 * s, 300.0 * s, 3000.0 * s]).expect("a wall")
    }

    /// A 300 by 300 by 3000 mm column standing at `(x, y)` mm, in a model whose unit is `unit_mm`.
    fn column(unit_mm: f64, x: f64, y: f64) -> Body {
        let s = 1.0 / unit_mm;
        Body::cuboid([x * s, y * s, 0.0], [300.0 * s, 300.0 * s, 3000.0 * s]).expect("a column")
    }

    #[test]
    fn a_column_in_the_wall_takes_off_0_27_m3_in_millimetres() {
        // Wall 1000 x 300 x 3000 mm = 0.9 m³. A 300 x 300 x 3000 mm column in it is 0.27 m³.
        let net = net_volume_m3(&[wall(1.0)], &[column(1.0, 400.0, 0.0)], 1.0);
        assert!(!net.failed);
        assert!((net.m3 - (0.9 - 0.27)).abs() < 1e-9, "got {}", net.m3);
    }

    #[test]
    fn a_column_in_the_wall_takes_off_0_27_m3_in_metres() {
        let net = net_volume_m3(&[wall(1000.0)], &[column(1000.0, 400.0, 0.0)], 1000.0);
        assert!(!net.failed);
        assert!((net.m3 - (0.9 - 0.27)).abs() < 1e-9, "got {}", net.m3);
    }

    #[test]
    fn a_column_half_in_the_wall_takes_off_0_135_m3() {
        // Half its thickness (150 of 300 mm) is in the wall: 300 x 150 x 3000 mm = 0.135 m³.
        let net = net_volume_m3(&[wall(1.0)], &[column(1.0, 400.0, 150.0)], 1.0);
        assert!((net.m3 - (0.9 - 0.135)).abs() < 1e-9, "got {}", net.m3);
    }

    #[test]
    fn a_column_that_only_touches_the_wall_takes_off_nothing() {
        // Its face on the wall's far face (y = 300): no volume is shared.
        let net = net_volume_m3(&[wall(1.0)], &[column(1.0, 400.0, 300.0)], 1.0);
        assert!((net.m3 - 0.9).abs() < 1e-9, "got {}", net.m3);
    }

    #[test]
    fn two_columns_overlapping_in_the_wall_take_their_shared_part_off_once() {
        // The same column twice: its 0.27 m³ is taken off once, not twice.
        let net = net_volume_m3(
            &[wall(1.0)],
            &[column(1.0, 400.0, 0.0), column(1.0, 400.0, 0.0)],
            1.0,
        );
        assert!((net.m3 - (0.9 - 0.27)).abs() < 1e-9, "got {}", net.m3);
    }

    #[test]
    fn moving_the_column_away_gives_the_full_volume_back() {
        let net = net_volume_m3(&[wall(1.0)], &[column(1.0, 5000.0, 0.0)], 1.0);
        assert!((net.m3 - 0.9).abs() < 1e-9, "got {}", net.m3);
    }
}
