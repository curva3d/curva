//! Interior elevations: one section cut per wall of a closed room, looking into the room from
//! that wall. The cut's keep direction points at the room's inside, whatever way the outline
//! runs, and the depth reaches across the room.

use crate::section_view::SectionCut;
use curva_kernel::Point;

/// One cut for each side of a closed room outline (the outer outline, not its holes), in the
/// order the outline runs. `height` limits how high each view sees, in model units from the
/// ground; `None` keeps the whole model, as the section cuts do.
#[must_use]
pub fn interior_cuts(outline: &[Point], height: Option<f64>) -> Vec<SectionCut> {
    let points = closed_ring(outline);
    if points.len() < 2 {
        return Vec::new();
    }
    let depth = room_depth(&points);
    let ccw = signed_area(&points) > 0.0;
    points
        .windows(2)
        .filter_map(|w| {
            // The room lies to the left of a counter-clockwise outline and to the right of a
            // clockwise one, so `flip` turns the keep side into the room.
            SectionCut::of(w, !ccw, depth, 0).map(|mut cut| {
                cut.height = height;
                cut
            })
        })
        .collect()
}

/// The outline with its first point repeated at the end, once.
fn closed_ring(outline: &[Point]) -> Vec<Point> {
    let mut points: Vec<Point> = outline.iter().map(|p| [p[0], p[1], 0.0]).collect();
    if let (Some(first), Some(last)) = (points.first().copied(), points.last().copied())
        && (first[0] - last[0]).hypot(first[1] - last[1]) > 0.0
    {
        points.push(first);
    }
    points
}

/// Shoelace area: positive for a counter-clockwise outline.
fn signed_area(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1])
        .sum::<f64>()
        / 2.0
}

/// The room's diagonal, so a view across it sees the far wall.
pub fn room_depth(points: &[Point]) -> f64 {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in points {
        for axis in 0..2 {
            lo[axis] = lo[axis].min(p[axis]);
            hi[axis] = hi[axis].max(p[axis]);
        }
    }
    (hi[0] - lo[0]).hypot(hi[1] - lo[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(ccw: bool) -> Vec<Point> {
        let mut v = vec![
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ];
        if !ccw {
            v.reverse();
        }
        v
    }

    /// Each cut's keep side points at the room's centre, from its own wall.
    fn looks_inside(cut: &SectionCut, centre: Point) -> bool {
        let to = [centre[0] - cut.origin[0], centre[1] - cut.origin[1]];
        cut.keep[0] * to[0] + cut.keep[1] * to[1] > 0.0
    }

    #[test]
    fn a_rectangle_gives_four_cuts_all_looking_into_the_room_either_way_round() {
        for ccw in [true, false] {
            let cuts = interior_cuts(&square(ccw), None);
            assert_eq!(cuts.len(), 4, "ccw {ccw}");
            for cut in &cuts {
                assert!(
                    looks_inside(cut, [2000.0, 1500.0, 0.0]),
                    "ccw {ccw}: {cut:?}"
                );
            }
        }
    }

    #[test]
    fn depth_reaches_across_the_room_and_height_is_passed_on() {
        let cuts = interior_cuts(&square(true), Some(2700.0));
        let diagonal = 4000f64.hypot(3000.0);
        for cut in &cuts {
            assert!(cut.depth >= diagonal - 1e-6, "depth {}", cut.depth);
            assert_eq!(cut.height, Some(2700.0));
        }
    }

    #[test]
    fn a_degenerate_outline_gives_no_cuts() {
        assert!(interior_cuts(&[], None).is_empty());
        assert!(interior_cuts(&[[0.0, 0.0, 0.0]], None).is_empty());
    }
}

impl crate::Document {
    /// Works out again the cut of each interior view that follows one of `ids` (a mark's circle),
    /// after that circle moved: the room round its new centre, and the side each view's letter names.
    pub(crate) fn refresh_interior_views(&mut self, ids: &[u64]) {
        let updates: Vec<(usize, u64, crate::section_view::SectionCut, Point)> = self
            .views
            .iter()
            .enumerate()
            .filter_map(|(index, view)| {
                let cut = view.section_cut.as_ref()?;
                let link = cut.line;
                if link == 0 || !ids.contains(&link) || !view.name.starts_with("Interior ") {
                    return None;
                }
                let centre = self.circle_centre(link)?;
                let walls = crate::rooms::level_walls(self, None);
                let crate::room_finding::Room::Closed { outline, .. } =
                    crate::room_finding::room_at(&walls, &[], centre)?
                else {
                    return None;
                };
                let letter = view.name.trim_start_matches("Interior ");
                let ring: Vec<Point> = outline.iter().map(|p| [p[0], p[1], 0.0]).collect();
                let depth = room_depth(&ring);
                let side = crate::interior::sides_clockwise(&outline)
                    .into_iter()
                    .find(|side| side.reference == letter)?;
                let mut fresh = crate::interior::side_cut(&side, depth)?;
                fresh.line = link;
                Some((index, link, fresh, side.middle()))
            })
            .collect();
        for (index, _, cut, middle) in updates {
            self.views[index].section_cut = Some(cut);
            self.views[index].target = middle;
        }
    }

    /// The middle of a circle's sampled outline: its centre, for a circle made by a mark.
    fn circle_centre(&self, id: u64) -> Option<Point> {
        let curve = self.state.object(id)?.shape.curve()?;
        let points = curve.sample().ok()?;
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &points {
            for axis in 0..2 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, 0.0])
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;
    use crate::{Document, SavedView};
    use curva_kernel::Curve;

    fn view(name: &str, line: u64) -> SavedView {
        SavedView {
            id: 0,
            name: name.to_owned(),
            kind: "Section".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            crop: None,
            folder: None,
            scale: None,
            section_cut: SectionCut::of(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], false, 1.0, line),
        }
    }

    #[test]
    fn a_view_with_no_room_round_its_mark_keeps_its_cut() {
        let mut doc = Document::default();
        let circle = doc.add_shape(crate::Shape::Curve(
            Curve::circle([5000.0, 5000.0, 0.0], 300.0).unwrap(),
        ));
        doc.put_view(view("Interior A", circle));
        let before = doc.views().to_vec();
        doc.refresh_interior_views(&[circle]);
        assert_eq!(doc.views(), before.as_slice());
    }

    #[test]
    fn a_view_of_another_mark_is_left_alone() {
        let mut doc = Document::default();
        let circle = doc.add_shape(crate::Shape::Curve(
            Curve::circle([5000.0, 5000.0, 0.0], 300.0).unwrap(),
        ));
        doc.put_view(view("Interior A", circle));
        let before = doc.views().to_vec();
        doc.refresh_interior_views(&[circle + 1000]);
        assert_eq!(doc.views(), before.as_slice());
    }
}
