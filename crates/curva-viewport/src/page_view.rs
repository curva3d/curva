//! Where a section's page sits in the view it shows. The page lies in the plane through the camera's
//! target, square to the view direction, with its centre at the target, as `Camera::of_detail` places a
//! detail. One paper millimetre is `denominator / unit` model units along the camera's right and up axes,
//! where `unit` is the model's millimetres per unit and `denominator` the paper scale's paper per model.

use crate::Camera;
use curva_kernel::Point;

/// The paper position, in millimetres from the page's centre, of a model point: `x` along the camera's
/// right and `y` along its up. The point's depth along the view is left out, since the page lies on the
/// target's plane.
#[must_use]
pub fn page_of(point: Point, camera: &Camera, denominator: f64, unit: f64) -> [f64; 2] {
    let (_, right, up) = camera.axes();
    let rel: Point = std::array::from_fn(|i| point[i] - camera.target[i]);
    let along = |axis: Point| (0..3).map(|i| rel[i] * axis[i]).sum::<f64>();
    let paper_per_unit = unit / denominator;
    [along(right) * paper_per_unit, along(up) * paper_per_unit]
}

/// The model point on the page's plane that a paper position stands for: the inverse of [`page_of`].
#[must_use]
pub fn view_of_page(page: [f64; 2], camera: &Camera, denominator: f64, unit: f64) -> Point {
    let (_, right, up) = camera.axes();
    let units_per_paper_mm = denominator / unit;
    std::array::from_fn(|i| {
        camera.target[i]
            + right[i] * page[0] * units_per_paper_mm
            + up[i] * page[1] * units_per_paper_mm
    })
}

/// The paper scale a section's page uses when neither the saved view nor the pane's style gives one:
/// 1:50, the scale live plans use (`page_hatch::MODEL_VIEW_DENOMINATOR`, on check/live-plans-main).
pub const DEFAULT_DENOMINATOR: f64 = 50.0;

/// The size of a parallel view's page on paper, in millimetres, for a pane of `size` pixels. The view's
/// height is `2 × distance / focal` model units over `size[1]` pixels; each model unit is
/// `unit` millimetres and paper takes `denominator` of its model millimetres per paper millimetre.
#[must_use]
pub fn paper_size(camera: &Camera, size: [f64; 2], unit: f64, denominator: f64) -> [f64; 2] {
    let per_pixel = 2.0 * camera.distance / (camera.focal() * size[1]) * unit / denominator;
    [size[0] * per_pixel, size[1] * per_pixel]
}

/// The paper scale's denominator for a section: the saved view's scale when it has one, else the
/// pane's style scale, else [`DEFAULT_DENOMINATOR`]. A scale is paper per model length, so the
/// denominator is its reciprocal.
#[must_use]
pub fn section_denominator(saved: Option<f64>, style: Option<f64>) -> f64 {
    saved
        .or(style)
        .filter(|scale| *scale > 0.0)
        .map_or(DEFAULT_DENOMINATOR, |scale| 1.0 / scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StandardView;

    /// The saved view wins, then the style, then 1:50; a non-positive scale is not used.
    #[test]
    fn the_saved_scale_then_the_style_then_one_to_fifty() {
        assert_eq!(section_denominator(Some(0.02), Some(0.1)), 50.0);
        assert_eq!(section_denominator(None, Some(0.01)), 100.0);
        assert_eq!(section_denominator(None, None), DEFAULT_DENOMINATOR);
        assert_eq!(section_denominator(Some(0.0), None), DEFAULT_DENOMINATOR);
    }

    /// A 10 m view is 200 mm of paper at 1:50, in a millimetre model (10 000 units) and in a metre
    /// model (10 units). The view's height is `2 × distance / focal` model units.
    #[test]
    fn a_ten_metre_view_is_two_hundred_millimetres_of_paper_at_one_to_fifty() {
        let mut camera = StandardView::Front.camera();
        camera.parallel = true;
        let focal = camera.focal();
        for (unit, height_units) in [(1.0, 10_000.0), (1000.0, 10.0)] {
            camera.distance = height_units / 2.0 * focal;
            let [w, h] = paper_size(&camera, [800.0, 400.0], unit, 50.0);
            assert!((h - 200.0).abs() < 1e-6, "unit {unit}: height {h}");
            assert!((w - 400.0).abs() < 1e-6, "unit {unit}: width {w}");
        }
    }

    /// A parallel section at `view`, centred on a point off the origin.
    fn section(view: StandardView) -> Camera {
        let mut camera = view.camera();
        camera.parallel = true;
        camera.show_exactly([120.0, -40.0, 0.0], 500.0);
        camera
    }

    fn screen(camera: &Camera, point: Point) -> [f64; 2] {
        camera
            .project(point, [800.0, 600.0])
            .expect("the point is in view")
    }

    /// A model point 300 units right, 200 down and 400 deep from the target, seen at paper scale 1:50,
    /// comes back from its page to the same screen place, in a millimetre model and in a metre model,
    /// looking north (the front) and east (the left).
    #[test]
    fn a_point_comes_back_from_its_page_to_the_same_place_in_both_units_and_directions() {
        for view in [StandardView::Front, StandardView::Left] {
            for unit in [1.0, 1000.0] {
                let camera = section(view);
                let (forward, right, up) = camera.axes();
                let target = camera.target;
                let point: Point = std::array::from_fn(|i| {
                    target[i] + right[i] * 300.0 - up[i] * 200.0 + forward[i] * 400.0
                });
                let page = page_of(point, &camera, 50.0, unit);
                let back = view_of_page(page, &camera, 50.0, unit);
                let (a, b) = (screen(&camera, point), screen(&camera, back));
                assert!(
                    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6,
                    "{view:?} in a model of {unit} mm: {a:?} is not {b:?}"
                );
            }
        }
    }

    /// The page holds a paper millimetre at `denominator / unit` model units: 300 model units at 1:50 is
    /// `300 * unit / 50` paper millimetres from the centre.
    #[test]
    fn a_paper_millimetre_is_the_scale_in_model_units() {
        let camera = section(StandardView::Front);
        let (_, right, up) = camera.axes();
        let target = camera.target;
        for unit in [1.0, 1000.0] {
            let point: Point =
                std::array::from_fn(|i| target[i] + right[i] * 300.0 - up[i] * 200.0);
            let page = page_of(point, &camera, 50.0, unit);
            assert!((page[0] - 300.0 * unit / 50.0).abs() < 1e-9, "{page:?}");
            assert!((page[1] + 200.0 * unit / 50.0).abs() < 1e-9, "{page:?}");
        }
    }
}
