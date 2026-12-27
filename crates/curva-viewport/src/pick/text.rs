//! A click inside an annotation's text picks the annotation. The text's letters, as points along
//! them, give the area: its convex hull on the screen, so turned text is turned with its area.
//! Picking reads these; snapping never does.

use crate::{Camera, Outlines};
use curva_kernel::Point;

impl Outlines {
    /// The annotation whose text the screen position `at` lies in, if it can be picked. Lines and
    /// faces are tried first by the caller, so a line of another object under the pointer wins.
    pub(crate) fn text_at(&self, camera: &Camera, at: [f64; 2], size: [f64; 2]) -> Option<u64> {
        let view = camera.projector(size);
        self.texts.iter().find_map(|(id, points)| {
            if !self.can_pick(*id) {
                return None;
            }
            let projected = projected(&view, points);
            inside_hull(at, &projected).then_some(*id)
        })
    }

    /// Every annotation whose text holds the screen position `at`, for picking several at once.
    pub(crate) fn texts_at(&self, camera: &Camera, at: [f64; 2], size: [f64; 2]) -> Vec<u64> {
        let view = camera.projector(size);
        self.texts
            .iter()
            .filter(|(id, _)| self.can_pick(*id))
            .filter(|(_, points)| inside_hull(at, &projected(&view, points)))
            .map(|(id, _)| *id)
            .collect()
    }
}

/// The screen positions of some points, leaving out those behind the camera.
fn projected(view: &crate::camera::Projector, points: &[Point]) -> Vec<[f64; 2]> {
    points.iter().filter_map(|p| view.project(*p)).collect()
}

/// Whether `at` lies inside, or on, the convex hull of `points`.
fn inside_hull(at: [f64; 2], points: &[[f64; 2]]) -> bool {
    let hull = convex_hull(points);
    if hull.len() < 3 {
        return false;
    }
    // Counter-clockwise: inside is to the left of every edge.
    (0..hull.len()).all(|i| {
        let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
        (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0]) >= 0.0
    })
}

/// The convex hull of screen points, counter-clockwise (Andrew's monotone chain).
fn convex_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted: Vec<[f64; 2]> = points
        .iter()
        .copied()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .collect();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f64; 2]> = Vec::with_capacity(sorted.len() * 2);
    for pass in [
        sorted.iter().collect::<Vec<_>>(),
        sorted.iter().rev().collect(),
    ] {
        let start = hull.len();
        for &p in pass {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}
