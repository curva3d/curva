//! The interior elevations of a mark: one flat saved view per chosen side of a room, each looking at its
//! wall from inside and cropped to the wall's length across and its height up. The views are not an undo
//! step (as a callout's view is not): one undo takes the mark and leaves them, and redo brings the mark back
//! linked to the same view by id.

use crate::Document;
use crate::interior::InteriorSide;
use crate::views::{SavedView, ViewCrop};
use curva_kernel::Point;

/// The height the elevations show, in millimetres, when the model gives none.
pub const DEFAULT_WALL_HEIGHT_MM: f64 = 2700.0;

/// The kind the elevations are saved with: their camera is set by their axes, not by a standard view.
pub const ELEVATION_KIND: &str = "Interior";

/// One side's elevation, named `name`. It looks along the side's inward direction reversed, flat, with the
/// model's Z up, so its right runs along the wall. The crop is the wall's length across and `wall_height_mm`
/// up, in millimetres at real size, measured from the model's origin in the view plane (its zero), so the
/// crop stays on the same part of the model when the camera's target moves.
#[must_use]
pub fn elevation(
    name: String,
    side: &InteriorSide,
    wall_height_mm: f64,
    model_mm: f64,
) -> SavedView {
    let forward = [-side.inward[0], -side.inward[1], 0.0];
    let up = [0.0, 0.0, 1.0];
    let right = [
        forward[1] * up[2] - forward[2] * up[1],
        forward[2] * up[0] - forward[0] * up[2],
        forward[0] * up[1] - forward[1] * up[0],
    ];
    let wall_height = wall_height_mm / model_mm;
    let middle = side.middle();
    let across = |p: Point| (p[0] * right[0] + p[1] * right[1] + p[2] * right[2]) * model_mm;
    let (a, b) = (across(side.start), across(side.end));
    SavedView {
        id: 0,
        name,
        kind: ELEVATION_KIND.to_owned(),
        target: [middle[0], middle[1], wall_height / 2.0],
        yaw: 0.0,
        pitch: 0.0,
        distance: wall_height,
        axes: Some([forward, right, up]),
        parallel: true,
        lens: None,
        style: None,
        hidden_layers: None,
        sun: None,
        locked: false,
        folder: None,
        scale: None,
        look: None,
        display: None,
        section_cut: None,
        crop: Some(ViewCrop {
            min: [a.min(b), 0.0],
            max: [a.max(b), wall_height_mm],
        }),
    }
}

/// The elevations of the chosen sides, each named by its letter (a name already taken gets the next free one),
/// in the sides' order. Not saved here: the mark's command saves them with the mark.
#[must_use]
pub fn elevations(doc: &Document, sides: &[InteriorSide]) -> Vec<SavedView> {
    let model_mm = doc.state().unit.millimetres();
    sides
        .iter()
        .map(|side| {
            let name = doc.free_view_name(&side.reference);
            elevation(name, side, DEFAULT_WALL_HEIGHT_MM, model_mm)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interior::{crop, sides_clockwise};

    /// A `width` by `depth` room turned by `turn` radians, as an outline in plan.
    fn room(width: f64, depth: f64, turn: f64) -> Vec<Point> {
        let (s, c) = turn.sin_cos();
        [[0.0, 0.0], [width, 0.0], [width, depth], [0.0, depth]]
            .map(|[x, y]| [x * c - y * s, x * s + y * c, 0.0])
            .to_vec()
    }

    fn widths(views: &[SavedView]) -> Vec<f64> {
        let mut widths: Vec<f64> = views
            .iter()
            .filter_map(|v| v.crop.map(|c| ((c.max[0] - c.min[0]) * 1e6).round() / 1e6))
            .collect();
        widths.sort_by(f64::total_cmp);
        widths
    }

    #[test]
    fn a_7700_by_5700_room_gives_views_a_to_d_of_the_right_width_and_height() {
        let doc = Document::default();
        let mm = doc.state().unit.millimetres();
        let sides = sides_clockwise(&room(7700.0, 5700.0, 0.0));
        let views = elevations(&doc, &sides);
        let names: Vec<&str> = views.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["A", "B", "C", "D"]);
        for (view, side) in views.iter().zip(&sides) {
            let crop_of = view.crop.expect("a crop");
            let [length, height] = crop(side, DEFAULT_WALL_HEIGHT_MM / mm);
            assert!((crop_of.max[0] - crop_of.min[0] - length * mm).abs() < 1e-6);
            assert!((crop_of.max[1] - crop_of.min[1] - height * mm).abs() < 1e-6);
            assert!((crop_of.max[1] - crop_of.min[1] - DEFAULT_WALL_HEIGHT_MM).abs() < 1e-6);
        }
        let expected: Vec<f64> = [5700.0, 5700.0, 7700.0, 7700.0]
            .iter()
            .map(|w| w * mm)
            .collect();
        assert_eq!(widths(&views), expected);
    }

    #[test]
    fn a_turned_room_gives_each_view_its_own_wall_by_its_direction() {
        let doc = Document::default();
        let mm = doc.state().unit.millimetres();
        let sides = sides_clockwise(&room(7700.0, 5700.0, 0.5));
        let views = elevations(&doc, &sides);
        assert_eq!(views.len(), 4);
        for (view, side) in views.iter().zip(&sides) {
            let crop_of = view.crop.expect("a crop");
            assert!((crop_of.max[0] - crop_of.min[0] - side.length() * mm).abs() < 1e-6);
        }
        let expected: Vec<f64> = [5700.0, 5700.0, 7700.0, 7700.0]
            .iter()
            .map(|w| w * mm)
            .collect();
        assert_eq!(widths(&views), expected);
    }

    #[test]
    fn each_elevation_looks_at_its_wall_from_inside_flat() {
        let doc = Document::default();
        let sides = sides_clockwise(&room(7700.0, 5700.0, 0.0));
        for (view, side) in elevations(&doc, &sides).iter().zip(&sides) {
            let [forward, _, up] = view.axes.expect("axes");
            let looking_at_wall = -(forward[0] * side.inward[0] + forward[1] * side.inward[1]);
            assert!((looking_at_wall - 1.0).abs() < 1e-9, "{}", view.name);
            assert_eq!(forward[2], 0.0);
            assert_eq!(up, [0.0, 0.0, 1.0]);
            assert!(view.parallel);
        }
    }

    #[test]
    fn a_mark_group_keeps_the_id_of_its_view_and_a_view_is_kept_by_its_id() {
        let mut doc = Document::default();
        let sides = sides_clockwise(&room(7700.0, 5700.0, 0.0));
        let view = elevations(&doc, &sides).remove(0);
        doc.save_view(view);
        let id = doc.saved_view("A").expect("view A").id;
        let first = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).expect("a line"));
        let second = doc.add(curva_kernel::Curve::line([0.0; 3], [0.0, 1.0, 0.0]).expect("a line"));
        let group = doc.group(&[first, second]);
        doc.set_group_view(group, id);
        assert_eq!(doc.view_of_group(group), Some(id));
        assert!(doc.view_by_id(id).is_some());
    }
}
