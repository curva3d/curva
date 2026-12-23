//! A detail's model on the page (spec `drawing-output.md` §2): what its frame shows, cut by the
//! planes that cut the detail and drawn as the screen draws it. A wireframe detail prints every
//! edge; a shaded one prints the lines in front, from the exact hidden lines Make2D draws, so a
//! solid hides what is behind it. Section fills print in their colours.

use super::{Placing, PrintColour, Style, marks_of, plan, prints, shape_lines, style_of};
use crate::Camera;
use crate::page_hatch::MODEL_VIEW_DENOMINATOR;
use curva_document::annotation::Annotation;
use curva_document::clipping::{ClipView, PlaneCut};
use curva_document::cutting::{clipped_body, clipped_curve, sections};
use curva_document::drawing::Mark;
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_document::{Document, Layer, Object, Shape, State};
use curva_kernel::hidden::{DrawnLine, Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};

/// An object and its layer, which the lines it prints come from.
type Source<'a> = (&'a Object, Option<&'a Layer>);

/// The solids and curves a detail shows, cut by its planes, each with the object it comes from
/// (in the order `hidden_lines` takes its inputs: solids first). A solid that does not print still
/// hides what is behind it.
#[derive(Default)]
struct Cut<'a> {
    bodies: Vec<Body>,
    curves: Vec<Curve>,
    from: Vec<Source<'a>>,
    /// Whether each input's own lines print, parallel to `from`.
    drawn: Vec<bool>,
}

impl Cut<'_> {
    /// Whether the input `source` prints its own lines.
    fn draws(&self, source: usize) -> bool {
        self.drawn.get(source).copied().unwrap_or(false)
    }
}

/// The view plane `hidden_lines` draws on, as the camera sees it: its eye and axes, and the
/// distance at which a perspective view keeps the scene's size.
struct Plane {
    eye: Point,
    forward: Point,
    right: Point,
    up: Point,
    focus: f64,
}

impl Plane {
    /// The model point that a point of the view plane stands for: on the plane `focus` ahead of
    /// the eye, which the camera puts on paper where the view plane point is.
    fn model(&self, p: Point) -> Point {
        std::array::from_fn(|i| {
            self.eye[i] + self.forward[i] * self.focus + self.right[i] * p[0] + self.up[i] * p[1]
        })
    }
}

/// Appends the marks a detail prints: its model seen through `camera` and cut by the planes
/// that cut the detail, drawn as the screen draws it.
pub(super) fn detail_marks(
    doc: &Document,
    detail: &Detail,
    camera: &Camera,
    placing: &Placing<'_>,
    fields: &FieldContext,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let state = doc.state();
    let cuts = doc.planes_cutting(ClipView::Detail(detail.frame));
    let (cut, others) = cut_model(state, detail, &cuts);
    let unhatched = fill_marks(state, detail, &cuts, camera, placing, colour_mode, marks);
    let drawn = (detail.display != "Wireframe")
        .then(|| hidden(camera, &cut))
        .flatten();
    match drawn {
        Some(lines) => hidden_marks(state, camera, &cut, &lines, placing, colour_mode, marks),
        None => edge_marks(state, &cut, placing, colour_mode, marks),
    }
    let placing = Placing {
        project: placing.project,
        frame: placing.frame,
        cuts: &cuts,
    };
    for (object, layer) in others {
        marks_of(state, object, layer, &placing, fields, colour_mode, marks);
    }
    unhatched
}

/// Splits a detail's printed objects into the solids and curves that its planes leave, and the
/// others, which print as they are. On a plan, a copy's solids are cut as its plan says (#987): a
/// part the plan leaves out is not kept, and a solid it does not draw still hides what is behind.
fn cut_model<'a>(
    state: &'a State,
    detail: &Detail,
    cuts: &[PlaneCut],
) -> (Cut<'a>, Vec<Source<'a>>) {
    let on_plan = plan::is_plan(cuts);
    let (mut bodies, mut curves, mut others) = (Vec::new(), Vec::new(), Vec::new());
    // A clipping plane's own rectangle is not printed, as Rhino prints by default.
    let is_plane = |id| state.clipping_planes.iter().any(|plane| plane.frame == id);
    for entry in state
        .objects
        .iter()
        .filter(|o| o.space.is_none() && !is_plane(o.id))
    {
        let object: &Object = entry;
        let Some(layer) = prints(state, object, &detail.hidden_layers) else {
            continue;
        };
        let Some(shapes) = solid_shapes(state, object) else {
            others.push((object, layer));
            continue;
        };
        // On a plan, the copy's curves that its plan also lists print once, from the plan (#987).
        let (lines, solids) = if on_plan {
            let lines = plan::placed(state, object)
                .map(|plan| plan.lines)
                .unwrap_or_default();
            (lines, plan::solid_plan(state, object))
        } else {
            (Vec::new(), None)
        };
        for (index, shape) in shapes.into_iter().enumerate() {
            match shape {
                Shape::Body(body) => {
                    let (left_out, drawn) = match &solids {
                        Some(solids) => (
                            solids.left_out.contains(&index),
                            solids.drawn.contains(&index),
                        ),
                        None => (false, true),
                    };
                    if !left_out {
                        bodies.extend(
                            cut_body(&body, cuts).map(|kept| (kept, (object, layer), drawn)),
                        );
                    }
                }
                Shape::Curve(curve) if lines.contains(&curve) => {}
                Shape::Curve(curve) => curves.extend(
                    clipped_curve(&curve, cuts, None)
                        .into_iter()
                        .map(|piece| (piece, (object, layer))),
                ),
                _ => {}
            }
        }
    }
    let mut cut = Cut::default();
    for (body, source, drawn) in bodies {
        cut.bodies.push(body);
        cut.from.push(source);
        cut.drawn.push(drawn);
    }
    for (curve, source) in curves {
        cut.curves.push(curve);
        cut.from.push(source);
        cut.drawn.push(true);
    }
    (cut, others)
}

/// The shapes an object is made of, when all are solids or curves, which the planes cut; `None`
/// for any other, which prints as it is.
fn solid_shapes(state: &State, object: &Object) -> Option<Vec<Shape>> {
    let shapes: Vec<Shape> = match object.shape.as_instance() {
        Some(instance) => state
            .instance_shapes(&instance)
            .into_iter()
            .map(|(shape, _)| shape)
            .collect(),
        None => vec![object.shape.clone()],
    };
    shapes
        .iter()
        .all(|shape| matches!(shape, Shape::Body(_) | Shape::Curve(_)))
        .then_some(shapes)
}

/// The part of a body the planes leave, or `None` when they cut it away. A body the engine
/// cannot cut prints whole rather than vanishing.
fn cut_body(body: &Body, cuts: &[PlaneCut]) -> Option<Body> {
    let mut kept = body.clone();
    for cut in cuts {
        match clipped_body(&kept, cut) {
            Ok(Some(part)) => kept = part,
            Ok(None) => return None,
            Err(_) => {}
        }
    }
    Some(kept)
}

/// The exact visible and hidden lines of the cut model seen through `camera`, as the engine
/// draws them; `None` where the engine cannot.
fn hidden(camera: &Camera, cut: &Cut) -> Option<Vec<DrawnLine>> {
    let (forward, right, up) = camera.axes();
    let view = View {
        eye: camera.eye(),
        forward,
        right,
        up,
        parallel: camera.is_parallel(),
    };
    hidden_lines(&cut.bodies, &cut.curves, &view, Options::default()).ok()
}

/// The visible lines of a shaded detail, put back into the model so that they print where the
/// camera puts them.
fn hidden_marks(
    state: &State,
    camera: &Camera,
    cut: &Cut,
    drawn: &[DrawnLine],
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) {
    let (forward, right, up) = camera.axes();
    let eye = camera.eye();
    let plane = Plane {
        eye,
        forward,
        right,
        up,
        focus: scene_focus(&cut.bodies, &cut.curves, eye, forward),
    };
    for line in drawn
        .iter()
        .filter(|line| line.visible && cut.draws(line.source))
    {
        let (Ok(samples), Some(&(object, layer))) =
            (line.curve.sample(), cut.from.get(line.source))
        else {
            continue;
        };
        let model: Vec<Point> = samples.into_iter().map(|p| plane.model(p)).collect();
        let style = style_of(state, object, layer, colour_mode);
        push_lines(placing.line(&model), object.id, &style, marks);
    }
}

/// The distance along `forward` to the middle of the scene: the scale `hidden_lines` keeps for a
/// perspective view, taken as its own does.
fn scene_focus(bodies: &[Body], curves: &[Curve], eye: Point, forward: Point) -> f64 {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    let mut grow = |p: Point| {
        for (axis, value) in p.into_iter().enumerate() {
            low[axis] = low[axis].min(value);
            high[axis] = high[axis].max(value);
        }
    };
    for body in bodies {
        if let Ok((lo, hi)) = body.bounds() {
            grow(lo);
            grow(hi);
        }
    }
    for curve in curves {
        if let Ok(points) = curve.sample() {
            points.into_iter().for_each(&mut grow);
        }
    }
    let middle: Point = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
    let along: f64 = (0..3).map(|i| (middle[i] - eye[i]) * forward[i]).sum();
    along.max(1e-9)
}

/// Every edge and curve of the cut model, as a wireframe prints them.
fn edge_marks(
    state: &State,
    cut: &Cut,
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) {
    let shapes = cut
        .bodies
        .iter()
        .map(|body| Shape::Body(body.clone()))
        .chain(cut.curves.iter().map(|curve| Shape::Curve(curve.clone())));
    for ((shape, &(object, layer)), &drawn) in shapes.zip(&cut.from).zip(&cut.drawn) {
        if !drawn {
            continue;
        }
        let style = style_of(state, object, layer, colour_mode);
        for points in shape_lines(&shape) {
            push_lines(placing.line(&points), object.id, &style, marks);
        }
    }
}

/// The section fills and hatch lines of the planes that cut the detail, for the objects it shows,
/// and on a plan the plan's own marks.
fn fill_marks(
    state: &State,
    detail: &Detail,
    cuts: &[PlaneCut],
    camera: &Camera,
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    for section in sections(state, cuts, |object| {
        prints(state, object, &detail.hidden_layers).is_some()
    }) {
        let contours: Vec<Vec<[f64; 2]>> = section
            .loops
            .iter()
            .filter_map(|outline| outline.sample().ok())
            .map(|points| in_front(&points, true, camera))
            .filter_map(|points| placing.outline(&points))
            .collect();
        if !contours.is_empty() {
            for colour in &section.fills {
                marks.push(Mark::Fill {
                    contours: contours.clone(),
                    colour: colour_mode.ink(*colour),
                    source: Some(section.object),
                });
            }
        }
        let hatch = Style {
            colour: colour_mode.ink(section.colour),
            width: 0.0,
            dashes: Vec::new(),
        };
        for &(a, b) in &section.hatch {
            let line = in_front(&[a, b], false, camera);
            push_lines(placing.line(&line), section.object, &hatch, marks);
        }
    }
    if plan::is_plan(cuts) {
        plan_marks(state, detail, cuts, placing, colour_mode, marks)
    } else {
        Vec::new()
    }
}

/// The points of a closed outline (`closed`) or of a line, cut at the near plane of a
/// perspective camera: a point behind the camera has no place on paper, and cutting the outline
/// there keeps the fill of the part in front of it instead of dropping the whole face (#1186).
/// A parallel camera sees every point, so the points are returned as they are.
fn in_front(points: &[Point], closed: bool, camera: &Camera) -> Vec<Point> {
    if camera.is_parallel() || points.len() < 2 {
        return points.to_vec();
    }
    let (eye, forward) = (camera.eye(), camera.forward());
    // Depth as `Projector::project` reads it (camera.rs), kept clear of its 1e-9 behind limit.
    let depth =
        |p: &Point| -> f64 { (0..3).map(|i| (p[i] - eye[i]) * forward[i]).sum::<f64>() - 1e-6 };
    let edges = if closed {
        points.len()
    } else {
        points.len() - 1
    };
    let mut out = Vec::with_capacity(points.len() + 1);
    for i in 0..edges {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let (da, db) = (depth(&a), depth(&b));
        if da > 0.0 {
            out.push(a);
        }
        if (da > 0.0) != (db > 0.0) {
            let t = da / (da - db);
            out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

/// The plan's own marks on a plan detail (#987), for the objects it shows: each region in its
/// material, then the lines the plan adds (a swing, a jamb, the outline of each region), cut by the
/// planes. They print as the plan draws them, so no solid hides them. A detail's scale is paper per
/// model, so the sheet's denominator is its reciprocal.
fn plan_marks(
    state: &State,
    detail: &Detail,
    cuts: &[PlaneCut],
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let mut unhatched = Vec::new();
    let denominator = detail
        .scale
        .map_or(MODEL_VIEW_DENOMINATOR, |scale| 1.0 / scale);
    for entry in state.objects.iter().filter(|o| o.space.is_none()) {
        let object: &Object = entry;
        let Some(layer) = prints(state, object, &detail.hidden_layers) else {
            continue;
        };
        let Some(plan) = plan::placed(state, object) else {
            continue;
        };
        plan::unhatched(&plan.regions, &mut unhatched);
        let style = style_of(state, object, layer, colour_mode);
        plan::region_marks(
            &plan.regions,
            placing,
            denominator,
            colour_mode,
            &style,
            object.id,
            marks,
        );
        for line in &plan.lines {
            for piece in clipped_curve(line, cuts, None) {
                for points in shape_lines(&Shape::Curve(piece)) {
                    push_lines(placing.line(&points), object.id, &style, marks);
                }
            }
        }
        plan_texts(
            &plan.texts,
            denominator,
            state,
            placing,
            object.id,
            &style,
            marks,
        );
    }
    unhatched
}

/// Adds each run of points as a line in the style of its object.
fn push_lines(runs: Vec<Vec<[f64; 2]>>, source: u64, style: &Style, marks: &mut Vec<Mark>) {
    for points in runs {
        marks.push(Mark::Line {
            points,
            closed: false,
            colour: style.colour,
            width: style.width,
            dashes: style.dashes.clone(),
            source: Some(source),
        });
    }
}

/// An object's texts on the plan, at the height they have on paper whatever the plan's scale.
fn plan_texts(
    texts: &[curva_document::annotation::Text],
    denominator: f64,
    state: &State,
    placing: &Placing<'_>,
    object: u64,
    style: &Style,
    marks: &mut Vec<Mark>,
) {
    for text in texts {
        let model = plan::text_at_scale(text, denominator, state.unit.millimetres());
        let drawing =
            curva_document::shape::annotation_drawing(&Annotation::Text(model), state, None);
        for glyph in &drawing.lines {
            if let Ok(points) = glyph.sample() {
                push_lines(placing.line(&points), object, style, marks);
            }
        }
    }
}

#[cfg(test)]
mod tests;
