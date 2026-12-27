//! A section line's marks: at each end a circle with the reference above a divider, and an arrow to
//! the side the section looks at. The marks are drawn from their line each time and are never
//! objects in the model, so moving, flipping, renaming or deleting a line needs no clean-up. They
//! are sized from the text height of the annotation style, as dimension text is.

use super::arrow::{ArrowMark, arrow_outline};
use crate::annotation::{Annotation, AnnotationStyle, Hatch, Text, TextAlign, standard_styles};
use crate::{Linetype, Object, Shape, State, Unit};
use curva_kernel::{Curve, Point};

/// The circle's diameter, as a multiple of the reference text's height.
const CIRCLE_PER_LABEL: f64 = 10.0 / 3.5;

/// The annotation style the marks take: the current one, else the first, as dimension text does.
fn style_of(state: &State) -> AnnotationStyle {
    let styles = if state.annotation_styles.is_empty() {
        standard_styles(matches!(state.unit, Unit::Feet | Unit::Inches))
    } else {
        state.annotation_styles.clone()
    };
    let id = state.current_annotation_style;
    styles
        .iter()
        .find(|s| s.id == id)
        .or_else(|| styles.first())
        .cloned()
        .unwrap_or_else(|| standard_styles(false).remove(0))
}

/// The shapes of a section line's marks, for a line through `points` that looks to its left (or to
/// its right when `flip`). The ends are the line's first and last points. Empty for a line with no
/// length.
#[must_use]
pub fn mark_shapes(
    points: &[Point],
    flip: bool,
    arrow: ArrowMark,
    reference: &str,
    style: u64,
    height: f64,
) -> Vec<Shape> {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let length = dx.hypot(dy);
    if length <= f64::EPSILON {
        return Vec::new();
    }
    let d = [dx / length, dy / length, 0.0];
    let sign = if flip { -1.0 } else { 1.0 };
    let forward = [sign * -dy / length, sign * dx / length, 0.0];
    let r = height * CIRCLE_PER_LABEL / 2.0;
    let mut shapes = Vec::new();
    for (end, along) in [(first, -1.0), (last, 1.0)] {
        let centre = [end[0] + d[0] * along * r, end[1] + d[1] * along * r, end[2]];
        shapes.extend(end_shapes(
            centre,
            [d, forward],
            r,
            height,
            style,
            reference,
            arrow,
        ));
    }
    shapes
}

/// One end's shapes: its circle, its divider, its arrow filled solid, and its reference above the
/// divider.
fn end_shapes(
    centre: Point,
    axes: [Point; 2],
    r: f64,
    h: f64,
    style: u64,
    reference: &str,
    arrow: ArrowMark,
) -> Vec<Shape> {
    let [d, forward] = axes;
    // A point `u` along the line and `v` towards the side the section looks at, from the centre.
    let at = |u: f64, v: f64| -> Point {
        [
            centre[0] + d[0] * u + forward[0] * v,
            centre[1] + d[1] * u + forward[1] * v,
            centre[2],
        ]
    };
    let mut shapes = Vec::new();
    let circle: Vec<Point> = (0..24)
        .map(|i| {
            let t = std::f64::consts::TAU * f64::from(i) / 24.0;
            at(r * t.cos(), r * t.sin())
        })
        .collect();
    if let Ok(curve) = Curve::polyline(circle, true) {
        shapes.push(Shape::Curve(curve));
    }
    if let Ok(curve) = Curve::polyline(vec![at(-r, 0.0), at(r, 0.0)], false) {
        shapes.push(Shape::Curve(curve));
    }
    let outline: Vec<Point> = arrow_outline(arrow, r)
        .into_iter()
        .map(|(u, v)| at(u, v))
        .collect();
    if let Ok(curve) = Curve::polyline(outline, true) {
        shapes.push(Shape::Annotation(Annotation::Hatch(Hatch {
            loops: vec![curve],
            pattern: "Solid".to_owned(),
            scale: 1.0,
            rotation: 0.0,
            base: centre,
            x: d,
            y: forward,
        })));
    }
    shapes.push(Shape::Annotation(Annotation::Text(Text {
        content: reference.to_owned(),
        origin: at(0.0, r * 0.5 - h / 2.0),
        x: d,
        y: forward,
        height: h,
        font: None,
        align: TextAlign::Centre,
        style,
    })));
    shapes
}

/// The marks of the section lines in `space`, as objects for drawing only. Each takes its line's
/// id, so a click on a mark picks its line, and its line's layer, colour and width. None of them
/// is kept in the model.
#[must_use]
pub fn section_mark_objects(state: &State, space: Option<u64>) -> Vec<Object> {
    let style = style_of(state);
    let (style_id, height) = (style.id, style.height_in(state.unit));
    let mut objects = Vec::new();
    for line in &state.section_lines {
        let Some(object) = state.objects.iter().find(|o| o.id == line.object) else {
            continue;
        };
        if object.space != space {
            continue;
        }
        let Shape::Curve(curve) = &object.shape else {
            continue;
        };
        let Ok(points) = curve.control_points() else {
            continue;
        };
        let arrow = line.arrow.or(state.section_line_arrow).unwrap_or_default();
        for shape in mark_shapes(&points, line.flip, arrow, &line.reference, style_id, height) {
            let mut mark = (**object).clone();
            mark.shape = shape;
            mark.linetype = Linetype::Continuous;
            objects.push(mark);
        }
    }
    objects
}
