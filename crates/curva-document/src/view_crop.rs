//! A saved view's crop by position: the box it shows in its own plane, what of a drawn line lies inside
//! it, whether a point is kept, and the size of a detail that shows it. Drawing, printing, picking and
//! snapping use these; none of them is changed here.

use crate::drawing::clip_segment;
use crate::views::ViewCrop;

/// A point in a view's plane: across, then up, in millimetres.
pub type Point2 = [f64; 2];

/// The crop's box: its lower left and upper right corners.
#[must_use]
pub fn box_of(crop: ViewCrop) -> [Point2; 2] {
    [crop.min, crop.max]
}

/// The size of a detail that shows the crop: across and up, in millimetres.
#[must_use]
pub fn detail_size(crop: ViewCrop) -> Point2 {
    [crop.max[0] - crop.min[0], crop.max[1] - crop.min[1]]
}

/// Whether `p` lies inside the crop (edges included). Picking and snapping find nothing outside it.
#[must_use]
pub fn keeps_point(crop: ViewCrop, p: Point2) -> bool {
    (crop.min[0]..=crop.max[0]).contains(&p[0]) && (crop.min[1]..=crop.max[1]).contains(&p[1])
}

/// The part of each line from `a` to `b` that lies inside the crop, as the pieces left; a line wholly
/// outside leaves nothing.
#[must_use]
pub fn cut_lines(crop: ViewCrop, lines: &[(Point2, Point2)]) -> Vec<(Point2, Point2)> {
    lines
        .iter()
        .filter_map(|&(a, b)| clip_segment(a, b, box_of(crop)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A crop from (0, 0) to (20, 10) mm: a 20 by 10 mm window on the view.
    fn crop() -> ViewCrop {
        ViewCrop {
            min: [0.0, 0.0],
            max: [20.0, 10.0],
        }
    }

    #[test]
    fn a_line_is_cut_at_the_crop_edge() {
        let cut = cut_lines(crop(), &[([-10.0, 5.0], [30.0, 5.0])]);
        assert_eq!(cut, vec![([0.0, 5.0], [20.0, 5.0])]);
    }

    #[test]
    fn a_line_wholly_outside_leaves_nothing() {
        assert!(cut_lines(crop(), &[([30.0, 0.0], [40.0, 0.0])]).is_empty());
    }

    #[test]
    fn an_anchor_outside_is_not_kept_and_one_inside_is() {
        assert!(keeps_point(crop(), [20.0, 10.0]));
        assert!(!keeps_point(crop(), [25.0, 5.0]));
    }

    #[test]
    fn a_detail_takes_the_crops_size() {
        assert_eq!(detail_size(crop()), [20.0, 10.0]);
    }
}
