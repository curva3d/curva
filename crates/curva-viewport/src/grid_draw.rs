//! The grid and axes of a construction plane as line segments, drawn in the scene and in views.

use crate::lines::{Vertex, grid_segment, narrow_from};
use crate::{CPlane, GRID_COLOUR, GRID_HALF_SIZE, GRID_STEP, X_AXIS_COLOUR, Y_AXIS_COLOUR};
use curva_kernel::Point;

/// The grid and axes of a plane as line segments.
#[must_use]
pub fn grid_lines(plane: &CPlane) -> Vec<Vertex> {
    grid_lines_from(plane, [0.0; 3])
}

/// As [`grid_lines`], measured from `origin` (#225).
pub(crate) fn grid_lines_from(plane: &CPlane, origin: Point) -> Vec<Vertex> {
    let on_plane = |u: f64, v: f64| {
        let along = |axis: usize| plane.origin[axis] + plane.x[axis] * u + plane.y[axis] * v;
        narrow_from([along(0), along(1), along(2)], origin)
    };
    let mut out = Vec::new();
    let reach = f64::from(GRID_HALF_SIZE);
    for step in (-GRID_HALF_SIZE..=GRID_HALF_SIZE).step_by(GRID_STEP as usize) {
        let at = f64::from(step);
        if step != 0 {
            grid_segment(
                &mut out,
                on_plane(at, -reach),
                on_plane(at, reach),
                GRID_COLOUR,
            );
            grid_segment(
                &mut out,
                on_plane(-reach, at),
                on_plane(reach, at),
                GRID_COLOUR,
            );
        }
    }
    grid_segment(
        &mut out,
        on_plane(-reach, 0.0),
        on_plane(reach, 0.0),
        X_AXIS_COLOUR,
    );
    grid_segment(
        &mut out,
        on_plane(0.0, -reach),
        on_plane(0.0, reach),
        Y_AXIS_COLOUR,
    );
    out
}
