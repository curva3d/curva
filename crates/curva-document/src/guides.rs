//! The user-text keys a guide keeps, and the choices of its text and label settings. The guide
//! command writes them, and the Properties panel reads and edits the elevations.

/// A guide's label, as typed or counted.
pub const LABEL_KEY: &str = ".curva.va.guide.label";
/// A guide's bottom elevation, in document units, as text.
pub const BOTTOM_KEY: &str = ".curva.va.guide.bottom";
/// A guide's top elevation, in document units, as text.
pub const TOP_KEY: &str = ".curva.va.guide.top";
/// A guide's text direction (one of [`TEXT_DIRECTIONS`]).
pub const TEXT_DIRECTION_KEY: &str = ".curva.va.guide.text_direction";
/// A guide's text place (one of [`TEXT_PLACES`]).
pub const TEXT_PLACE_KEY: &str = ".curva.va.guide.text_place";
/// A guide's label shape (one of [`LABEL_SHAPES`]).
pub const LABEL_SHAPE_KEY: &str = ".curva.va.guide.label_shape";

/// The text directions a guide's label can take, in the order the command cycles them.
pub const TEXT_DIRECTIONS: [&str; 3] = ["Horizontal", "Vertical", "Along"];
/// The places the label can sit on a guide, in the order the command cycles them.
pub const TEXT_PLACES: [&str; 3] = ["Both ends", "Start", "End"];
/// The shapes a guide's label can take, in the order the command cycles them.
pub const LABEL_SHAPES: [&str; 4] = ["None", "Rounded", "Rectangle", "Hexagon"];

#[cfg(test)]
mod tests {
    use crate::{Document, Shape};
    use curva_kernel::Curve;

    #[test]
    fn a_guide_shows_a_grip_at_each_of_its_two_ends() {
        let mut doc = Document::default();
        let guide = Curve::polyline(vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]], false)
            .expect("a guide line");
        let id = doc.add_shape(Shape::Curve(guide));
        assert_eq!(doc.points_on(&[id]), 1);
        let grips = doc.shown_grips();
        assert_eq!(grips.len(), 2, "one grip at each end");
    }
}
