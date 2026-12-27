//! The direction a page looks at the model from, and the mapping between a page's points and the
//! model's, both ways. A plan, an elevation and a section are each a page with its own axes; a point on
//! the page is its components along the page's right and up, and the model point it stands for lies on
//! the plane through the model's origin that the page is drawn on.

use curva_kernel::Point;

use crate::StandardView;

/// The direction a page looks at the model from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageDirection {
    /// From above: a plan.
    #[default]
    Top,
    /// From the front, along +Y.
    Front,
    /// From the back, along -Y.
    Back,
    /// From the left, along +X.
    Left,
    /// From the right, along -X.
    Right,
    /// A section, along a view the section line gives: its own right and up.
    Section(PageAxes),
}

/// A page's axes in model space: a page's x runs along `right` and its y along `up`, both unit vectors
/// and square to each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageAxes {
    pub right: Point,
    pub up: Point,
}

impl PageDirection {
    /// The standard view this direction is, or `None` for a section, which has its own axes.
    #[must_use]
    pub fn standard_view(self) -> Option<StandardView> {
        match self {
            Self::Top => Some(StandardView::Top),
            Self::Front => Some(StandardView::Front),
            Self::Back => Some(StandardView::Back),
            Self::Left => Some(StandardView::Left),
            Self::Right => Some(StandardView::Right),
            Self::Section(_) => None,
        }
    }

    /// The axes of this direction: the standard views' own, so a page matches the screen's view, or a
    /// section's own.
    #[must_use]
    pub fn axes(self) -> PageAxes {
        let standard = |view: StandardView| {
            let (_forward, right, up) = view.camera().axes();
            PageAxes { right, up }
        };
        match self {
            Self::Top => standard(StandardView::Top),
            Self::Front => standard(StandardView::Front),
            Self::Back => standard(StandardView::Back),
            Self::Left => standard(StandardView::Left),
            Self::Right => standard(StandardView::Right),
            Self::Section(axes) => axes,
        }
    }
}

impl PageAxes {
    /// The page point of a model point: its components along the page's right and up, from the model's
    /// origin.
    #[must_use]
    pub fn to_page(self, p: Point) -> [f64; 2] {
        [dot(p, self.right), dot(p, self.up)]
    }

    /// The model point of a page point: on the plane through the model's origin, at the page point's
    /// right and up.
    #[must_use]
    pub fn to_model(self, q: [f64; 2]) -> Point {
        std::array::from_fn(|i| self.right[i] * q[0] + self.up[i] * q[1])
    }
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    /// A point on each direction's own plane through the origin, at page coordinates (2, -3).
    fn round_trip(direction: PageDirection) {
        let axes = direction.axes();
        let on_page = [2.0, -3.0];
        let model = axes.to_model(on_page);
        assert!(close(axes.to_model(axes.to_page(model)), model));
        let back = axes.to_page(model);
        assert!((back[0] - on_page[0]).abs() < 1e-9 && (back[1] - on_page[1]).abs() < 1e-9);
    }

    #[test]
    fn every_direction_maps_a_page_point_to_the_model_and_back() {
        for direction in [
            PageDirection::Top,
            PageDirection::Front,
            PageDirection::Back,
            PageDirection::Left,
            PageDirection::Right,
            PageDirection::Section(PageAxes {
                right: [0.0, 1.0, 0.0],
                up: [0.0, 0.0, 1.0],
            }),
        ] {
            round_trip(direction);
        }
    }

    #[test]
    fn a_page_is_square_on_its_axes_and_a_plan_reads_x_and_y() {
        for direction in [
            PageDirection::Top,
            PageDirection::Front,
            PageDirection::Right,
        ] {
            let axes = direction.axes();
            assert!((dot(axes.right, axes.right) - 1.0).abs() < 1e-9);
            assert!((dot(axes.up, axes.up) - 1.0).abs() < 1e-9);
            assert!(dot(axes.right, axes.up).abs() < 1e-9);
        }
        let plan = PageDirection::Top.axes();
        assert!(close(plan.right, [1.0, 0.0, 0.0]) && close(plan.up, [0.0, 1.0, 0.0]));
    }

    /// Picking goes through the pane's camera and the page is drawn on the same axes, so a point's
    /// screen position and its page position must agree: the same scale on each axis, the page's up
    /// pointing up the screen. Checked for every standard elevation and the plan.
    #[test]
    fn a_pages_axes_agree_with_the_pane_camera_on_screen() {
        let size = [800.0, 600.0];
        let points = [[0.0, 0.0, 0.0], [1000.0, 0.0, 300.0], [200.0, 500.0, 50.0]];
        for direction in [
            PageDirection::Top,
            PageDirection::Front,
            PageDirection::Back,
            PageDirection::Left,
            PageDirection::Right,
        ] {
            let camera = direction.standard_view().unwrap().camera();
            let axes = direction.axes();
            let screen: Vec<[f64; 2]> = points
                .iter()
                .map(|&p| camera.project(p, size).unwrap())
                .collect();
            let page: Vec<[f64; 2]> = points.iter().map(|&p| axes.to_page(p)).collect();
            let sx = (screen[1][0] - screen[0][0]) / (page[1][0] - page[0][0]);
            let sy = (screen[1][1] - screen[0][1]) / (page[1][1] - page[0][1]);
            assert!(
                (sx.abs() - sy.abs()).abs() < 1e-6,
                "{direction:?}: unequal scale"
            );
            assert!(sy < 0.0, "{direction:?}: page up is not screen up");
            let check_x = screen[2][0] - screen[0][0] - sx * (page[2][0] - page[0][0]);
            let check_y = screen[2][1] - screen[0][1] - sy * (page[2][1] - page[0][1]);
            assert!(
                check_x.abs() < 1e-6 && check_y.abs() < 1e-6,
                "{direction:?}: not affine"
            );
        }
    }
}
