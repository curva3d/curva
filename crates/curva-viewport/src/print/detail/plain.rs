//! The marks of an object the plan has no plan data for, drawn as the printed plan draws it.

use super::*;

/// Adds the marks of an object the plan has no plan data for (`None` from `placed_plans_kept`), as
/// the printed plan draws it (#1818): a solid's part below the cut and its edges, a curve's part
/// below the cut, each in the object's own print style; and anything else (a mesh, a SubD, an
/// annotation, a block of mixed shapes) as [`marks_of`] draws it through the same cut. `placing`
/// carries the page's cut plane, in the model's units.
pub(super) fn plain_marks(
    state: &State,
    object: &Object,
    layer: Option<&Layer>,
    style: &Style,
    colour_mode: PrintColour,
    placing: &Placing<'_>,
    marks: &mut Vec<Mark>,
) {
    let Some(shapes) = solid_shapes(state, object) else {
        marks_of(
            state,
            object,
            layer,
            placing,
            &FieldContext::default(),
            colour_mode,
            marks,
        );
        return;
    };
    for shape in shapes {
        match shape {
            Shape::Body(body) => {
                let Some(kept) = cut_body(&body, placing.cuts) else {
                    continue;
                };
                for points in shape_lines(&Shape::Body(kept)) {
                    push_lines(placing.line(&points), object.id, style, marks);
                }
            }
            Shape::Curve(curve) => {
                for piece in clipped_curve(&curve, placing.cuts, None) {
                    for points in shape_lines(&Shape::Curve(piece)) {
                        push_lines(placing.line(&points), object.id, style, marks);
                    }
                }
            }
            _ => {}
        }
    }
}
