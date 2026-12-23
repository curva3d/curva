//! A detail's model on the page (spec `drawing-output.md` §2): what its frame shows, cut by the
//! planes that cut the detail and drawn as the screen draws it. A wireframe detail prints every
//! edge; a shaded one prints the lines in front, from the exact hidden lines Make2D draws, so a
//! solid hides what is behind it. Section fills print in their colours.

use super::{Placing, PrintColour, Style, marks_of, plan, prints, shape_lines, style_of};
use crate::Camera;
use crate::page_hatch::{MODEL_VIEW_DENOMINATOR, OpoHatch, colour_of, pattern_of, sheet_scale};
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::clipping::{ClipView, PlaneCut};
use curva_document::cutting::{clipped_body, clipped_curve, sections};
use curva_document::drawing::{Mark, PageArc};
use curva_document::fields::FieldContext;
use curva_document::hatch::pattern_pieces;
use curva_document::layouts::Detail;
use curva_document::plan::HatchSpec;
use curva_document::shape_store::{ShapeKeeper, Viewpoint};
use curva_document::units::{LengthDisplay, format_length};
use curva_document::{Document, Layer, Object, Shape, State};
use curva_kernel::hidden::{DrawnLine, Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};

/// The share of a cut's width a line below the cut height prints at.
const BELOW_WIDTH: f64 = 0.5;

mod cut_edges;
mod layer_faces;
mod north_arrow;
mod overhead;
mod plans;
mod section_levels;
use cut_edges::{Pending, SectionLook, cut_look, farthest_shown};
pub use overhead::plan_overhead;
use plans::plan_marks;
pub use plans::{
    CutStyle, PlanKeeper, ShadowKeeper, ShadowLook, plan_keeper, plan_page, plan_shadows,
};
use section_levels::{LABEL_MM, level_marks};

/// An object and its layer, which the lines it prints come from.
type Source<'a> = (&'a Object, Option<&'a Layer>);

/// What a printed view shows: the planes that cut it (`owner`), the saved view it shows, how it draws
/// the model, the layers it hides and its scale. A sheet's detail fills it from its `Detail`.
pub(super) struct Scope<'a> {
    owner: ClipView,
    view: Option<u64>,
    display: &'a str,
    hidden_layers: &'a [u64],
    scale: Option<f64>,
}

impl<'a> Scope<'a> {
    /// The scope of a sheet's detail: the planes that cut it, the view it shows, and its own settings.
    pub(super) fn of_detail(doc: &Document, detail: &'a Detail) -> Self {
        Self {
            owner: ClipView::Detail(detail.frame),
            view: doc.state().detail_views.get(&detail.frame).copied(),
            display: &detail.display,
            hidden_layers: &detail.hidden_layers,
            scale: detail.scale,
        }
    }

    /// The scope of a pane's section: the planes that cut the pane, the section view it took the cut
    /// of, and the display and scale it is drawn at. A pane hides no layers.
    pub(super) fn of_pane(
        doc: &Document,
        pane: usize,
        display: &'a str,
        scale: Option<f64>,
    ) -> Self {
        Self {
            owner: ClipView::Viewport(pane),
            view: doc.pane_section_view(pane),
            display,
            hidden_layers: &[],
            scale,
        }
    }
}

/// The marks of a pane's section: the model seen through `camera` and cut by the planes that cut the
/// pane, on a paper `size` in millimetres with downward Y. The same marks a sheet's detail draws for
/// the same camera, display and scale.
#[must_use]
pub(super) fn pane_section_marks(
    doc: &Document,
    pane: usize,
    camera: &Camera,
    display: &str,
    size: [f64; 2],
    scale: Option<f64>,
) -> Vec<Mark> {
    let project = |p: Point| camera.project(p, size).map(|[x, y]| [x, size[1] - y]);
    let placing = Placing {
        project: &project,
        frame: Some([[0.0, 0.0], size]),
        cuts: &[],
    };
    let mut marks = Vec::new();
    let scope = Scope::of_pane(doc, pane, display, scale);
    detail_marks(
        doc,
        &scope,
        camera,
        &placing,
        &FieldContext::default(),
        PrintColour::Display,
        None,
        &mut marks,
    );
    marks
}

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
#[allow(clippy::too_many_arguments)]
pub(super) fn detail_marks(
    doc: &Document,
    scope: &Scope<'_>,
    camera: &Camera,
    placing: &Placing<'_>,
    fields: &FieldContext,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let regions = scope.view.and_then(|view| {
        doc.section_cut_regions(scope.owner, view)
            .map(|r| (view, r))
    });
    let Some((view, regions)) = regions else {
        let cuts = doc.planes_cutting(scope.owner);
        let pass = Pass {
            camera,
            cuts: &cuts,
            joint: None,
        };
        return region_marks(
            doc,
            scope,
            placing,
            fields,
            colour_mode,
            cut_style,
            marks,
            pass,
        );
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
            scope,
            placing,
            fields,
            colour_mode,
            cut_style,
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
#[allow(clippy::too_many_arguments)]
fn region_marks(
    doc: &Document,
    scope: &Scope<'_>,
    placing: &Placing<'_>,
    fields: &FieldContext,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    marks: &mut Vec<Mark>,
    pass: Pass<'_>,
) -> Vec<String> {
    let state = doc.state();
    let cuts = pass.cuts;
    let (cut, others) = cut_model(state, scope, cuts);
    let unhatched = fill_marks(
        state,
        scope,
        cuts,
        pass.camera,
        placing,
        colour_mode,
        cut_style,
        marks,
    );
    level_marks_of(state, scope, cuts, placing, colour_mode, marks);
    let drawn = (scope.display != "Wireframe")
        .then(|| hidden(pass.camera, &cut))
        .flatten()
        .map(|lines| match pass.joint {
            Some(joint) => joint(lines),
            None => lines,
        });
    let look = SectionLook {
        cuts: pass.cuts,
        tolerance: state.unit.tolerance(),
        metre: 1000.0 / state.unit.millimetres(),
        cut_style,
        colour_mode,
    };
    match drawn {
        Some(lines) => hidden_marks(state, pass.camera, &cut, &lines, placing, &look, marks),
        None => edge_marks(state, &cut, placing, &look, marks),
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
    scope: &Scope<'_>,
    cuts: &[PlaneCut],
) -> (Cut<'a>, Vec<Source<'a>>) {
    let on_plan = plan::is_plan(cuts);
    // The view the detail shows: annotation that belongs to another view is not printed (§2.2a).
    let view = scope.view;
    let (mut bodies, mut curves, mut others) = (Vec::new(), Vec::new(), Vec::new());
    // A clipping plane's own rectangle is not printed, as Rhino prints by default.
    let is_plane = |id| state.clipping_planes.iter().any(|plane| plane.frame == id);
    for entry in state
        .objects
        .iter()
        .filter(|o| o.space.is_none() && !is_plane(o.id) && state.annotation_shows(o.id, view))
    {
        let object: &Object = entry;
        let Some(layer) = prints(state, object, scope.hidden_layers) else {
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
    look: &SectionLook<'_>,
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
    let pending: Vec<Pending> = drawn
        .iter()
        .filter(|line| line.visible && cut.draws(line.source))
        .filter_map(|line| {
            let (Ok(samples), Some(&(object, layer))) =
                (line.curve.sample(), cut.from.get(line.source))
            else {
                return None;
            };
            Some(Pending {
                object: object.id,
                style: style_of(state, object, layer, look.colour_mode),
                points: samples.into_iter().map(|p| plane.model(p)).collect(),
            })
        })
        .collect();
    emit_section_lines(placing, &pending, look, marks);
}

/// Draws a section's pending lines: the beyond lines first, then the cut lines on top of them. Each line takes
/// its style from the cut and beyond looks, and a line the look leaves out is not drawn.
fn emit_section_lines(
    placing: &Placing<'_>,
    pending: &[Pending],
    look: &SectionLook<'_>,
    marks: &mut Vec<Mark>,
) {
    let far = farthest_shown(pending, look);
    let (mut beyond_marks, mut cut_marks) = (Vec::new(), Vec::new());
    for line in pending {
        let Some((style, on_cut)) = cut_look(&line.points, &line.style, look, far) else {
            continue;
        };
        let out = if on_cut {
            &mut cut_marks
        } else {
            &mut beyond_marks
        };
        push_lines(placing.line(&line.points), line.object, &style, out);
    }
    marks.extend(beyond_marks);
    marks.extend(cut_marks);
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
    look: &SectionLook<'_>,
    marks: &mut Vec<Mark>,
) {
    let shapes = cut
        .bodies
        .iter()
        .map(|body| Shape::Body(body.clone()))
        .chain(cut.curves.iter().map(|curve| Shape::Curve(curve.clone())));
    let mut pending = Vec::new();
    for ((shape, &(object, layer)), &drawn) in shapes.zip(&cut.from).zip(&cut.drawn) {
        if !drawn {
            continue;
        }
        for points in shape_lines(&shape) {
            pending.push(Pending {
                object: object.id,
                style: style_of(state, object, layer, look.colour_mode),
                points,
            });
        }
    }
    emit_section_lines(placing, &pending, look, marks);
}

/// The points of a closed outline (`closed`) or of a line, cut at the near plane of a perspective
/// camera: a point behind the camera has no place on paper, and cutting the outline there keeps the fill
/// of the part in front of it instead of dropping the whole face (#1186). A parallel camera sees every
/// point, so the points are returned as they are.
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

/// The extent of the printed model along a vertical cut's line and in height, `(s, z)` ranges, from the bounds of
/// each printed object's solids (so an OPO wall counts). `None` when no printed solid has bounds.
fn model_extent(
    state: &State,
    scope: &Scope<'_>,
    origin: [f64; 2],
    dir: [f64; 2],
) -> Option<((f64, f64), (f64, f64))> {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for object in &state.objects {
        if prints(state, object, scope.hidden_layers).is_none() {
            continue;
        }
        for shape in solid_shapes(state, object).unwrap_or_default() {
            let Some((low, high)) = shape.bounds() else {
                continue;
            };
            for corner in 0..8_u8 {
                let pick = |axis: usize| {
                    if corner & (1 << axis) == 0 {
                        low[axis]
                    } else {
                        high[axis]
                    }
                };
                let u = (pick(0) - origin[0]) * dir[0] + (pick(1) - origin[1]) * dir[1];
                let v = pick(2);
                lo = [lo[0].min(u), lo[1].min(v)];
                hi = [hi[0].max(u), hi[1].max(v)];
            }
        }
    }
    lo[0].is_finite().then(|| ((lo[0], hi[0]), (lo[1], hi[1])))
}

/// The level marks of a section or an elevation: a line across the model at each level its height passes, with the
/// level's name and height at the right end. Every level line has the same weight, so a print does not change with
/// the current level. Plans get none, since their cut is horizontal. The labels are as tall as their paper size at
/// the drawing's scale.
fn level_marks_of(
    state: &State,
    scope: &Scope<'_>,
    cuts: &[PlaneCut],
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) {
    let [cut] = cuts else {
        return;
    };
    let Some((origin, dir)) = layer_faces::section_frame(cut) else {
        return;
    };
    let Some((s, z)) = model_extent(state, scope, origin, dir) else {
        return;
    };
    let denominator = scope
        .scale
        .map_or(MODEL_VIEW_DENOMINATOR, |scale| 1.0 / scale);
    let height = plan::text_model_height(LABEL_MM, denominator, state.unit.millimetres());
    let levels: Vec<(String, f64)> = state
        .levels
        .highest_first()
        .into_iter()
        .map(|level| (level.name.clone(), level.elevation))
        .collect();
    let at = |[u, v]: [f64; 2]| [origin[0] + dir[0] * u, origin[1] + dir[1] * u, v];
    let colour = colour_mode.ink([0.0; 3]);
    for mark in level_marks(&levels, s, z, height) {
        let width = super::paper_weights::LAYER_MM;
        let label = Text {
            content: format!(
                "{}  {}",
                mark.name,
                format_length(mark.z, state.unit, LengthDisplay::default())
            ),
            origin: at(mark.label_at),
            x: [dir[0], dir[1], 0.0],
            y: [0.0, 0.0, 1.0],
            height,
            font: None,
            align: TextAlign::Left,
            style: 0,
        };
        let glyphs = curva_document::shape::text_glyphs(&label);
        let line = [at(mark.line[0]), at(mark.line[1])];
        let runs = placing.line(&line).into_iter().chain(
            glyphs
                .iter()
                .flatten()
                .filter_map(|glyph| glyph.sample().ok())
                .flat_map(|points| placing.line(&points)),
        );
        for points in runs {
            marks.push(Mark::Line {
                points,
                closed: false,
                colour,
                width,
                dashes: Vec::new(),
                source: None,
                arc: None,
            });
        }
    }
}

/// The section fills and hatch lines of the planes that cut the detail, for the objects it shows,
/// and on a plan the plan's own marks. Seen through `camera`, cut at its near plane (`in_front`).
#[allow(clippy::too_many_arguments)] // The camera is the one argument over the usual seven.
fn fill_marks(
    state: &State,
    scope: &Scope<'_>,
    cuts: &[PlaneCut],
    camera: &Camera,
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    for section in sections(state, cuts, |object| {
        prints(state, object, scope.hidden_layers).is_some()
    }) {
        let face: Vec<Vec<Point>> = section
            .loops
            .iter()
            .filter_map(|outline| outline.sample().ok())
            .collect();
        // A wall's cut face is split by its layers. The pieces partition the face, so drawing each one
        // keeps the look of the whole face; with no layers found the whole face is drawn.
        let mut layers = layer_faces::wall_section_layers(state, section.object, cuts, &face);
        if layers.is_empty() {
            layers = layer_faces::slab_section_layers(state, section.object, cuts, &face);
        }
        let pieces: Vec<(Option<String>, Vec<Vec<Point>>)> = if layers.is_empty() {
            vec![(section_material(state, section.object), face)]
        } else {
            layers
                .into_iter()
                .map(|(material, loops)| (Some(material), loops))
                .collect()
        };
        // Each piece takes its material's hatch where the table defines one, and the plain fill otherwise.
        let mut covered_by_materials = true;
        for (material, piece) in pieces {
            let contours: Vec<Vec<[f64; 2]>> = piece
                .iter()
                .map(|points| in_front(points, true, camera))
                .filter_map(|points| placing.outline(&points))
                .collect();
            if contours.is_empty() {
                continue;
            }
            let hatched = match material {
                Some(key) => material_hatch(
                    &key,
                    scope,
                    placing,
                    &contours,
                    colour_mode,
                    &section,
                    marks,
                ),
                None => Hatched::Nothing,
            };
            covered_by_materials &= hatched != Hatched::Nothing;
            if hatched == Hatched::Solid {
                continue;
            }
            for colour in &section.fills {
                marks.push(Mark::Fill {
                    contours: contours.clone(),
                    colour: colour_mode.ink(*colour),
                    source: Some(section.object),
                    rule: curva_document::drawing::FillRule::EvenOdd,
                });
            }
        }
        let hatch = Style {
            colour: colour_mode.ink(section.colour),
            width: super::paper_weights::HATCH_MM,
            dashes: Vec::new(),
        };
        // The section's own hatch lines give way where every piece has its material's hatch.
        if !covered_by_materials {
            for &(a, b) in &section.hatch {
                let line = in_front(&[a, b], false, camera);
                push_lines(placing.line(&line), section.object, &hatch, marks);
            }
        }
    }
    if plan::is_plan(cuts) {
        plan_marks(state, scope, cuts, placing, colour_mode, cut_style, marks)
    } else {
        Vec::new()
    }
}

/// What a material's hatch drew over a piece of the cut face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hatched {
    /// A solid fill, which replaces the piece's plain fill.
    Solid,
    /// Line families, drawn over the piece's plain fill.
    Lines,
    /// Nothing: the table has no hatch for the material, or it cannot be drawn here.
    Nothing,
}

/// The hatch a material gives a piece of a section's cut face, as a plan draws it: a solid fill replaces the
/// plain fill, and line families are drawn at the sheet's scale. A key the table does not define draws nothing.
fn material_hatch(
    key: &str,
    scope: &Scope<'_>,
    placing: &Placing<'_>,
    contours: &[Vec<[f64; 2]>],
    colour_mode: PrintColour,
    section: &curva_document::cutting::Section,
    marks: &mut Vec<Mark>,
) -> Hatched {
    let Some(hatch) = curva_architecture::hatch_of(key) else {
        return Hatched::Nothing;
    };
    match hatch.spec {
        Some(HatchSpec::Solid { colour }) => {
            let Some(fill) = colour_of(&colour) else {
                return Hatched::Nothing;
            };
            marks.push(Mark::Fill {
                contours: contours.to_vec(),
                colour: colour_mode.ink(fill),
                source: Some(section.object),
                rule: curva_document::drawing::FillRule::EvenOdd,
            });
            Hatched::Solid
        }
        Some(HatchSpec::Lines { scale, families }) => {
            let Some(denominator) = scope.scale.map(|s| 1.0 / s) else {
                return Hatched::Nothing;
            };
            let scale = plan::opo_scale(scale);
            let (Some(factor), Some(start)) =
                (sheet_scale(scale, denominator), (placing.project)([0.0; 3]))
            else {
                return Hatched::Nothing;
            };
            let pattern = pattern_of(
                &hatch.material,
                &OpoHatch::Lines {
                    scale,
                    lines: families.iter().map(plan::opo_line).collect(),
                },
            );
            let colour = colour_mode.ink(section.colour);
            for (from, to) in pattern_pieces(&pattern, contours, factor, 0.0, start) {
                marks.push(Mark::Line {
                    points: vec![from, to],
                    closed: false,
                    colour,
                    width: super::paper_weights::HATCH_MM,
                    dashes: Vec::new(),
                    source: Some(section.object),
                    arc: None,
                });
            }
            Hatched::Lines
        }
        None => Hatched::Nothing,
    }
}

/// The material an object's section takes when it has no layers: its own `material` value, from its OPO values.
fn section_material(state: &State, object: u64) -> Option<String> {
    let found = state.objects.iter().find(|o| o.id == object)?;
    match &found.shape {
        Shape::Opo(opo) => opo.values.get("material")?.as_str().map(str::to_owned),
        _ => None,
    }
}

/// Whether an object's outline, projected onto the sheet, overlaps the detail's frame. With no frame
/// everything is shown, and an outline that projects to nothing is not.
fn inside_frame(points: &[Point], placing: &Placing<'_>) -> bool {
    let Some([lo, hi]) = placing.frame else {
        return true;
    };
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut any = false;
    for p in points {
        if let Some(q) = (placing.project)(*p) {
            any = true;
            for i in 0..2 {
                min[i] = min[i].min(q[i]);
                max[i] = max[i].max(q[i]);
            }
        }
    }
    any && min[0] <= hi[0] && max[0] >= lo[0] && min[1] <= hi[1] && max[1] >= lo[1]
}

/// Adds each run of points as a line in the style of its object.
fn push_lines(runs: Vec<Vec<[f64; 2]>>, source: u64, style: &Style, marks: &mut Vec<Mark>) {
    push_lines_arc(runs, source, style, None, marks);
}

/// Adds each run of points as a line in the style of its object, carrying `arc` on each.
fn push_lines_arc(
    runs: Vec<Vec<[f64; 2]>>,
    source: u64,
    style: &Style,
    arc: Option<PageArc>,
    marks: &mut Vec<Mark>,
) {
    for points in runs {
        marks.push(Mark::Line {
            points,
            closed: false,
            colour: style.colour,
            width: style.width,
            dashes: style.dashes.clone(),
            source: Some(source),
            arc: arc.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::{PrintColour, layout_page};
    use super::*;
    use curva_document::clipping::{ClippingPlane, SectionFill};

    /// A box 3 m tall with a level at its foot and one at its top, cut by a vertical plane: each level gets a
    /// line across the model, 5% of its width past each end, and every line and label is the same weight.
    #[test]
    fn a_section_marks_each_level_with_a_line_of_one_weight() {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 3000.0]).expect("box"));
        doc.add_level("Ground", 0.0).expect("ground");
        doc.add_level("First", 3000.0).expect("first");
        let scope = Scope {
            owner: ClipView::Viewport(0),
            view: None,
            display: "Shaded",
            hidden_layers: &[],
            scale: Some(1.0 / 50.0),
        };
        let cut = PlaneCut {
            frame: 0,
            origin: [500.0, 0.0, 0.0],
            keep: [1.0, 0.0, 0.0],
            section: SectionFill::None,
        };
        let project = |p: Point| Some([p[0], p[1]]);
        let placing = Placing {
            project: &project,
            frame: None,
            cuts: &[],
        };
        let mut marks = Vec::new();
        level_marks_of(
            doc.state(),
            &scope,
            &[cut],
            &placing,
            PrintColour::Display,
            &mut marks,
        );
        let lines: Vec<&Vec<[f64; 2]>> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line { points, .. } if points.len() == 2 => Some(points),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 2, "one line across the model at each level");
        for line in &lines {
            assert!((line[0][0] - line[1][0]).abs() < 1e-9, "across the section");
            assert!(
                ((line[1][1] - line[0][1]) - 1100.0).abs() < 1e-6,
                "model width plus 5% each end"
            );
        }
        let weight = crate::print::paper_weights::LAYER_MM;
        assert!(marks.iter().all(|mark| match mark {
            Mark::Line { width, .. } => (*width - weight).abs() < 1e-12,
            _ => true,
        }));
        assert!(marks.len() > lines.len(), "the labels are drawn too");
    }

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

    /// A pane with no section view draws the same marks as a sheet's detail for the same camera:
    /// the pane's scope is the sheet's, with no planes and no section, so the two lists are equal.
    #[test]
    fn a_pane_draws_what_a_sheet_detail_draws_for_the_same_camera() {
        let mut doc = Document::default();
        let (sheet, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let (detail, _) = doc.details_on(sheet).remove(0);
        let camera = Camera::of_detail(&detail, detail.distance);
        // The page as paper: a 100-pixel pane at the detail's own scale, in millimetres.
        let denominator = 1.0 / detail.scale.unwrap_or(0.02);
        let size = crate::page_view::paper_size(&camera, [100.0, 100.0], 1.0, denominator);
        let project = |p: Point| camera.project(p, size).map(|[x, y]| [x, size[1] - y]);
        let placing = Placing {
            project: &project,
            frame: Some([[0.0, 0.0], size]),
            cuts: &[],
        };
        let mut sheet_marks = Vec::new();
        detail_marks(
            &doc,
            &Scope::of_detail(&doc, &detail),
            &camera,
            &placing,
            &FieldContext::default(),
            PrintColour::Display,
            None,
            &mut sheet_marks,
        );
        let pane_marks = pane_section_marks(&doc, 0, &camera, &detail.display, size, detail.scale);
        assert!(
            !sheet_marks.is_empty(),
            "the sheet's detail draws something"
        );
        assert_eq!(pane_marks, sheet_marks);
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

    /// A perspective cut fill keeps the part in front of the camera: a block reaching behind the camera
    /// still fills its cut face, and its contours stay inside the detail's frame (#1186).
    #[test]
    fn a_perspective_cut_fill_keeps_the_part_in_front_of_the_camera() {
        let mut doc = Document::default();
        let block =
            doc.add_body(Body::cuboid([0.0, -16000.0, 0.0], [6000.0, 17000.0, 8000.0]).unwrap());
        let (sheet, frame) = sheet_with_detail(&mut doc, "Perspective", None, "Shaded");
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
        if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
            doc.change_clipping_plane(plane, |clip| clip.flipped = true);
        }
        let marks = printed(&doc, sheet);
        let contours: Vec<&Vec<Vec<[f64; 2]>>> = marks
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
        assert!(!contours.is_empty(), "the cut fill was dropped");
        assert!(
            contours[0].iter().any(|points| points.len() >= 3),
            "no filled contour: {:?}",
            contours[0]
        );
        for point in contours[0].iter().flatten() {
            assert!(
                (50.0..=150.0).contains(&point[0]) && (50.0..=150.0).contains(&point[1]),
                "{point:?} is outside the detail's frame"
            );
        }
    }
}
