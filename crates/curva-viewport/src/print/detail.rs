//! A detail's model on the page (spec `drawing-output.md` §2): what its frame shows, cut by the
//! planes that cut the detail and drawn as the screen draws it. A wireframe detail prints every
//! edge; a shaded one prints the lines in front, from the exact hidden lines Make2D draws, so a
//! solid hides what is behind it. Section fills print in their colours.

use super::{Placing, PrintColour, Style, marks_of, plan, prints, shape_lines, style_of};
use crate::Camera;
use crate::page_hatch::MODEL_VIEW_DENOMINATOR;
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
/// that cut the detail, drawn as the screen draws it. A section with several pieces is drawn once
/// per region, each with its own cut, and the lines that lie in a joint between two regions are
/// left out (for a parallel camera). A section with one piece is drawn as it always was.
pub(super) fn detail_marks(
    doc: &Document,
    detail: &Detail,
    camera: &Camera,
    placing: &Placing<'_>,
    fields: &FieldContext,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let Some((view, regions)) = doc.detail_section_regions(detail.frame) else {
        let cuts = doc.planes_cutting(ClipView::Detail(detail.frame));
        let pass = Pass {
            camera,
            cuts: &cuts,
            joint: None,
        };
        return region_marks(doc, detail, placing, fields, colour_mode, marks, pass);
    };
    let look = view_of(camera);
    let joint: &dyn Fn(Vec<DrawnLine>) -> Vec<DrawnLine> =
        &|lines| doc.section_joint_lines(view, &look, lines);
    let joint = camera.is_parallel().then_some(joint);
    let mut unhatched = Vec::new();
    for cuts in &regions {
        let pass = Pass {
            camera,
            cuts,
            joint,
        };
        unhatched.extend(region_marks(
            doc,
            detail,
            placing,
            fields,
            colour_mode,
            marks,
            pass,
        ));
    }
    unhatched
}

/// What one region of a detail is drawn with: the camera it is seen through, its cuts, and the
/// filter that leaves out the lines in a joint between regions, if it applies.
struct Pass<'a> {
    camera: &'a Camera,
    cuts: &'a [PlaneCut],
    joint: Option<&'a dyn Fn(Vec<DrawnLine>) -> Vec<DrawnLine>>,
}

/// The marks of one region of a detail: its model cut by `pass.cuts`, seen through `pass.camera`.
fn region_marks(
    doc: &Document,
    detail: &Detail,
    placing: &Placing<'_>,
    fields: &FieldContext,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
    pass: Pass<'_>,
) -> Vec<String> {
    let state = doc.state();
    let cuts = pass.cuts;
    let (cut, others) = cut_model(state, detail, cuts);
    let unhatched = fill_marks(
        state,
        detail,
        cuts,
        pass.camera,
        placing,
        colour_mode,
        marks,
    );
    let drawn = (detail.display != "Wireframe")
        .then(|| hidden(pass.camera, &cut))
        .flatten()
        .map(|lines| match pass.joint {
            Some(joint) => joint(lines),
            None => lines,
        });
    match drawn {
        Some(lines) => hidden_marks(
            state,
            pass.camera,
            &cut,
            &lines,
            placing,
            colour_mode,
            marks,
        ),
        None => edge_marks(state, &cut, placing, colour_mode, marks),
    }
    let placing = Placing {
        project: placing.project,
        frame: placing.frame,
        cuts,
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
    // The view the detail shows: annotation that belongs to another view is not printed (§2.2a).
    let view = state.detail_views.get(&detail.frame).copied();
    let (mut bodies, mut curves, mut others) = (Vec::new(), Vec::new(), Vec::new());
    // A clipping plane's own rectangle is not printed, as Rhino prints by default.
    let is_plane = |id| state.clipping_planes.iter().any(|plane| plane.frame == id);
    for entry in state.objects.iter().filter(|o| {
        o.space.is_none() && !is_plane(o.id) && state.annotation_shows_in(o.id, view, on_plan)
    }) {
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
    hidden_lines(
        &cut.bodies,
        &cut.curves,
        &view_of(camera),
        Options::default(),
    )
    .ok()
}

/// The view the camera sees the model from, as `hidden_lines` takes it.
fn view_of(camera: &Camera) -> View {
    let (forward, right, up) = camera.axes();
    View {
        eye: camera.eye(),
        forward,
        right,
        up,
        parallel: camera.is_parallel(),
    }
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
    let view = state.detail_views.get(&detail.frame).copied();
    for entry in state
        .objects
        .iter()
        .filter(|o| o.space.is_none() && state.annotation_shows_in(o.id, view, true))
    {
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

#[cfg(test)]
mod tests {
    use super::super::{PrintColour, layout_page};
    use super::*;
    use curva_document::clipping::{ClippingPlane, SectionFill};

    /// A sheet with one detail framed at 50–150 mm, showing `projection` of the model drawn as
    /// `display`; returns the sheet and the detail's frame.
    fn sheet_with_detail(
        doc: &mut Document,
        projection: &str,
        scale: Option<f64>,
        display: &str,
    ) -> (u64, u64) {
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(sheet));
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [50.0, 50.0, 0.0],
                    [150.0, 50.0, 0.0],
                    [150.0, 150.0, 0.0],
                    [50.0, 150.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: projection.to_owned(),
                target: [0.0; 3],
                distance: 4000.0,
                scale,
                display: display.to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        doc.set_space(None);
        (sheet, frame)
    }

    fn printed(doc: &Document, sheet: u64) -> Vec<Mark> {
        layout_page(doc, sheet, &FieldContext::default(), PrintColour::Display)
            .unwrap()
            .marks
    }

    /// The objects the printed lines come from.
    fn line_sources(marks: &[Mark]) -> Vec<u64> {
        marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line { source, .. } => *source,
                Mark::Fill { .. } => None,
                Mark::Text { .. } => None,
            })
            .collect()
    }

    #[test]
    fn a_shaded_detail_leaves_out_the_lines_a_solid_hides() {
        let mut doc = Document::default();
        let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 10.0]).unwrap());
        // A line under the block, wholly hidden from above.
        let under = doc.add(Curve::line([100.0, 500.0, -500.0], [900.0, 500.0, -500.0]).unwrap());
        let (shaded, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Shaded");
        let (wireframe, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let shown = line_sources(&printed(&doc, shaded));
        assert!(shown.contains(&block), "{shown:?}");
        assert!(!shown.contains(&under), "{shown:?}");
        // A wireframe shows every edge, hidden or not.
        assert!(line_sources(&printed(&doc, wireframe)).contains(&under));
    }

    #[test]
    fn a_clipped_detail_prints_the_part_it_keeps_and_fills_its_cut() {
        for display in ["Wireframe", "Shaded"] {
            let mut doc = Document::default();
            let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
            // Curves above the block, on the side the plane cuts away and on the side it keeps.
            let cut_away =
                doc.add(Curve::line([200.0, 500.0, 1200.0], [200.0, 600.0, 1200.0]).unwrap());
            let kept =
                doc.add(Curve::line([800.0, 500.0, 1200.0], [800.0, 600.0, 1200.0]).unwrap());
            let (sheet, frame) = sheet_with_detail(&mut doc, "Top", Some(0.01), display);
            // A plane across the block at x = 500, cutting this detail.
            let plane = doc.add(
                Curve::polyline(
                    vec![
                        [500.0, -100.0, -100.0],
                        [500.0, 1100.0, -100.0],
                        [500.0, 1100.0, 1100.0],
                        [500.0, -100.0, 1100.0],
                    ],
                    true,
                )
                .unwrap(),
            );
            doc.add_clipping_plane(ClippingPlane {
                frame: plane,
                flipped: false,
                views: vec![ClipView::Detail(frame)],
                section: SectionFill::Solid([1.0, 0.0, 0.0]),
                hatch: None,
            });
            // Keep the side towards +X.
            if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
                doc.change_clipping_plane(plane, |clip| clip.flipped = true);
            }
            let marks = printed(&doc, sheet);
            let shown = line_sources(&marks);
            assert!(shown.contains(&block), "{display}: {shown:?}");
            assert!(shown.contains(&kept), "{display}: {shown:?}");
            assert!(!shown.contains(&cut_away), "{display}: {shown:?}");
            assert!(
                marks
                    .iter()
                    .any(|mark| matches!(mark, Mark::Fill { source: Some(s), .. } if *s == block)),
                "{display}: no section fill"
            );
        }
    }

    #[test]
    fn a_clipped_detail_cuts_a_meshs_lines() {
        let mut doc = Document::default();
        let frame = curva_mesh::Frame {
            origin: [0.0; 3],
            ..curva_mesh::Frame::world()
        };
        let mesh = curva_mesh::Mesh::mesh_plane(&frame, [1000.0, 1000.0], [2, 2]);
        let mesh = doc.add_shape(Shape::Mesh(mesh));
        let (sheet, detail) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let whole: Vec<f64> = xs_of(&printed(&doc, sheet), mesh);
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [250.0, -2000.0, -100.0],
                    [250.0, 2000.0, -100.0],
                    [250.0, 2000.0, 100.0],
                    [250.0, -2000.0, 100.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(detail)],
            section: SectionFill::Solid([0.0; 3]),
            hatch: None,
        });
        if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
            doc.change_clipping_plane(plane, |clip| clip.flipped = true);
        }
        let cut = xs_of(&printed(&doc, sheet), mesh);
        let least = |xs: &[f64]| xs.iter().copied().fold(f64::INFINITY, f64::min);
        let most = |xs: &[f64]| xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        // At 1:100 with the model's origin at 100 mm, x = 250 is at 102.5 mm.
        assert!(least(&whole) < 102.0, "{whole:?}");
        assert!((least(&cut) - 102.5).abs() < 1e-6, "{cut:?}");
        assert!((most(&cut) - most(&whole)).abs() < 1e-6, "{cut:?}");
    }

    #[test]
    fn a_clipped_detail_cuts_a_block_copys_lines() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0, 500.0, 0.0], [1000.0, 500.0, 0.0]).unwrap());
        let (_, copy) = doc.define_block("Rail".to_owned(), [0.0; 3], &[line]);
        let (sheet, detail) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let whole = xs_of(&printed(&doc, sheet), copy);
        assert!(!whole.is_empty(), "the copy prints nothing");
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [250.0, -2000.0, -100.0],
                    [250.0, 2000.0, -100.0],
                    [250.0, 2000.0, 100.0],
                    [250.0, -2000.0, 100.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(detail)],
            section: SectionFill::Solid([0.0; 3]),
            hatch: None,
        });
        if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
            doc.change_clipping_plane(plane, |clip| clip.flipped = true);
        }
        let cut = xs_of(&printed(&doc, sheet), copy);
        let least = |xs: &[f64]| xs.iter().copied().fold(f64::INFINITY, f64::min);
        // At 1:100 with the model's origin at 100 mm, x = 250 is at 102.5 mm.
        assert!(least(&whole) < 102.0, "{whole:?}");
        assert!((least(&cut) - 102.5).abs() < 1e-6, "{cut:?}");
    }

    /// The x of every point of the lines `object` prints.
    fn xs_of(marks: &[Mark], object: u64) -> Vec<f64> {
        marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line {
                    points,
                    source: Some(s),
                    ..
                } if *s == object => Some(points.iter().map(|p| p[0])),
                _ => None,
            })
            .flatten()
            .collect()
    }

    #[test]
    fn a_clipping_planes_own_rectangle_is_not_printed() {
        let mut doc = Document::default();
        let (sheet, frame) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let (other, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [-500.0, -500.0, 100.0],
                    [500.0, -500.0, 100.0],
                    [500.0, 500.0, 100.0],
                    [-500.0, 500.0, 100.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(frame)],
            section: SectionFill::Solid([0.0; 3]),
            hatch: None,
        });
        // Neither in the detail it cuts nor in one it does not.
        for sheet in [sheet, other] {
            let shown = line_sources(&printed(&doc, sheet));
            assert!(!shown.contains(&plane), "{shown:?}");
        }
    }

    #[test]
    fn a_perspective_shaded_detail_puts_its_edges_where_the_camera_sees_them() {
        let mut doc = Document::default();
        let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
        let (sheet, _) = sheet_with_detail(&mut doc, "Perspective", None, "Shaded");
        let marks = printed(&doc, sheet);
        // Where the camera puts each corner on the 100 mm frame, which starts at 50 mm, Y downward.
        let (detail, _) = doc.details_on(sheet).remove(0);
        let camera = Camera::of_detail(&detail, detail.distance);
        let corners: Vec<[f64; 2]> = (0..8)
            .map(|bits| {
                let p: Point =
                    std::array::from_fn(|axis| if (bits >> axis) & 1 == 1 { 1000.0 } else { 0.0 });
                let [x, y] = camera.project(p, [100.0, 100.0]).unwrap();
                [50.0 + x, 150.0 - y]
            })
            .collect();
        let edges: Vec<&Vec<[f64; 2]>> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line {
                    points,
                    source: Some(s),
                    ..
                } if *s == block => Some(points),
                _ => None,
            })
            .collect();
        assert!(edges.len() >= 3, "{}", edges.len());
        for points in edges {
            for end in [points.first(), points.last()].into_iter().flatten() {
                assert!(
                    corners
                        .iter()
                        .any(|c| (c[0] - end[0]).abs() < 1e-6 && (c[1] - end[1]).abs() < 1e-6),
                    "{end:?} is no corner"
                );
            }
        }
    }

    #[test]
    fn a_perspective_cut_fill_keeps_the_part_in_front_of_the_camera() {
        let mut doc = Document::default();
        // A block reaching far behind the perspective camera, which stands about 8 m out.
        let block =
            doc.add_body(Body::cuboid([0.0, -16000.0, 0.0], [6000.0, 17000.0, 8000.0]).unwrap());
        let (sheet, frame) = sheet_with_detail(&mut doc, "Perspective", None, "Shaded");
        // A plane across the block at x = 500, cutting this detail: two corners of its cut loop
        // lie behind the camera and two in front.
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [500.0, -20000.0, -100.0],
                    [500.0, 5000.0, -100.0],
                    [500.0, 5000.0, 9000.0],
                    [500.0, -20000.0, 9000.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(frame)],
            section: SectionFill::Solid([1.0, 0.0, 0.0]),
            hatch: None,
        });
        // Keep the side towards +X.
        if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
            doc.change_clipping_plane(plane, |clip| clip.flipped = true);
        }
        let marks = printed(&doc, sheet);
        let fills: Vec<&Vec<Vec<[f64; 2]>>> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Fill {
                    contours,
                    source: Some(s),
                    ..
                } if *s == block => Some(contours),
                _ => None,
            })
            .collect();
        assert!(!fills.is_empty(), "the cut fill was dropped");
        let contour = fills[0];
        assert!(
            contour.iter().any(|points| points.len() >= 3),
            "no filled contour: {contour:?}"
        );
        for point in contour.iter().flatten() {
            assert!(
                (50.0..=150.0).contains(&point[0]) && (50.0..=150.0).contains(&point[1]),
                "{point:?} is outside the detail's frame"
            );
        }
    }
}
