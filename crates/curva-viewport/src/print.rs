//! Layouts made into pages to print or export (spec `drawing-output.md` §2): the sheet's own
//! objects, and each detail's model drawn through its camera, cut by its clipping planes and
//! clipped to its frame, all as vectors in paper millimetres. A shaded detail prints its exact
//! visible lines (`make2d.md`) and section fills; raster details come later.

use curva_document::clipping::PlaneCut;
use curva_document::cutting::ahead;
use curva_document::drawing::{Colour, Mark, Page, PageArc, clip_polygon, clip_polyline};
use curva_document::{Document, Layer, Object, Shape, State};
use curva_kernel::{Curve, Point};

use crate::Camera;
use curva_document::ViewCrop;
use curva_document::fields::FieldContext;

/// The width, in millimetres, of a line with no print width of its own (ByLayer with no layer width, or
/// Default): Rhino's thinnest common width, visible on paper. A width set to 0 stays a hairline.
pub const DEFAULT_PRINT_WIDTH: f64 = 0.13;

mod detail;
pub use detail::{CutStyle, PlanKeeper, plan_keeper, plan_page};
pub mod plan;
mod raster;

pub use raster::{page_png, page_rgb};

/// The Paper style's line weights, in paper millimetres (spec `views-and-styles.md`, Paper). They
/// are set here, in one place, so a view can change them later.
pub(crate) mod paper_weights {
    /// A cut outline: the outline of everything the plane cuts, heavier than the rest.
    pub const CUT_OUTLINE_MM: f64 = 0.35;
    /// A line between layers, and an object seen beyond the cut.
    pub const LAYER_MM: f64 = 0.18;
    /// A hatch line.
    pub const HATCH_MM: f64 = 0.13;
}

/// How colours print (spec `drawing-output.md` §1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintColour {
    /// As shown, except that white and near-white, which vanish on paper, print black.
    #[default]
    Display,
    /// Everything black.
    Black,
}

impl PrintColour {
    fn ink(self, colour: Colour) -> Colour {
        let light = 0.299 * colour[0] + 0.587 * colour[1] + 0.114 * colour[2];
        match self {
            Self::Black => [0.0; 3],
            Self::Display if light > 0.85 => [0.0; 3],
            Self::Display => colour,
        }
    }
}

/// Where model points land on paper, and the box marks are clipped to.
struct Placing<'a> {
    project: &'a dyn Fn(Point) -> Option<[f64; 2]>,
    frame: Option<[[f64; 2]; 2]>,
    /// The planes that cut the lines of the objects [`marks_of`] draws: a detail's, for those
    /// that are not solids or curves (a mesh, a SubD).
    cuts: &'a [PlaneCut],
}

impl Placing<'_> {
    fn line(&self, points: &[Point]) -> Vec<Vec<[f64; 2]>> {
        // A point behind a perspective camera breaks the line there.
        let mut runs = vec![Vec::new()];
        for p in points {
            match (self.project)(*p) {
                Some(on) => {
                    if let Some(run) = runs.last_mut() {
                        run.push(on);
                    }
                }
                None => runs.push(Vec::new()),
            }
        }
        runs.retain(|r| !r.is_empty());
        match self.frame {
            Some(frame) => runs.iter().flat_map(|r| clip_polyline(r, frame)).collect(),
            None => runs,
        }
    }

    fn outline(&self, points: &[Point]) -> Option<Vec<[f64; 2]>> {
        let on: Option<Vec<[f64; 2]>> = points.iter().map(|p| (self.project)(*p)).collect();
        let on = on?;
        let on = match self.frame {
            Some(frame) => clip_polygon(&on, frame),
            None => on,
        };
        (on.len() >= 3).then_some(on)
    }

    /// The arc a line of `points` carries on paper: `curve`'s own, when every point lands inside the
    /// frame so nothing is clipped, and the projection keeps it a circle.
    fn arc_of(&self, curve: Option<&Curve>, points: &[Point]) -> Option<PageArc> {
        let on: Vec<[f64; 2]> = points
            .iter()
            .map(|p| (self.project)(*p))
            .collect::<Option<_>>()?;
        if !self.inside(&on) {
            return None;
        }
        self.paper_arc(curve?)
    }

    fn inside(&self, on: &[[f64; 2]]) -> bool {
        match self.frame {
            Some([low, high]) => on
                .iter()
                .all(|p| (0..2).all(|i| p[i] >= low[i] && p[i] <= high[i])),
            None => true,
        }
    }

    /// The arc or circle `curve` makes on paper, when the projection keeps it one: the projections
    /// of its centre, of its start and of a quarter turn from the start give the centre, radius and
    /// start angle, and two more points of the curve must fall on that circle, so an ellipse or a
    /// squashed curve gives `None`.
    fn paper_arc(&self, curve: &Curve) -> Option<PageArc> {
        let turn = std::f64::consts::TAU;
        let (centre, radius, x, y, sweep) = match curve {
            Curve::Circle {
                centre,
                radius,
                x,
                y,
            } => (*centre, *radius, *x, *y, turn),
            Curve::Arc {
                centre,
                radius,
                x,
                y,
                sweep,
            } => (*centre, *radius, *x, *y, *sweep),
            _ => return None,
        };
        let model = |t: f64| -> Point {
            std::array::from_fn(|i| centre[i] + radius * (t.cos() * x[i] + t.sin() * y[i]))
        };
        let on = |t: f64| (self.project)(model(t));
        let c = (self.project)(centre)?;
        let (a, b) = (on(0.0)?, on(std::f64::consts::FRAC_PI_2)?);
        let (u, v) = ([a[0] - c[0], a[1] - c[1]], [b[0] - c[0], b[1] - c[1]]);
        let len = u[0].hypot(u[1]);
        let level = 1e-9 * len.max(1.0);
        let square = u[0] * v[0] + u[1] * v[1];
        if len < 1e-9 || (v[0].hypot(v[1]) - len).abs() > level || square.abs() > level * len {
            return None;
        }
        let sign = if u[0] * v[1] - u[1] * v[0] > 0.0 {
            1.0
        } else {
            -1.0
        };
        let start = u[1].atan2(u[0]);
        for t in [0.7, 2.3] {
            let q = on(t)?;
            let angle = start + sign * t;
            let w = [c[0] + len * angle.cos(), c[1] + len * angle.sin()];
            if (q[0] - w[0]).hypot(q[1] - w[1]) > 1e-6 * len.max(1.0) {
                return None;
            }
        }
        if matches!(curve, Curve::Circle { .. }) {
            return Some(PageArc::Circle {
                centre: c,
                radius: len,
            });
        }
        // Counter-clockwise from the start; a mirrored projection turns the other way.
        let turned = sign * sweep;
        let (start, turned) = if turned < 0.0 {
            (start + turned, -turned)
        } else {
            (start, turned)
        };
        Some(PageArc::Arc {
            centre: c,
            radius: len,
            start_deg: start.to_degrees(),
            sweep_deg: turned.to_degrees(),
        })
    }
}

/// The shapes an object prints as: an instance's own shapes, or the object's shape itself.
fn printed_shapes(state: &State, object: &Object) -> Vec<Shape> {
    match object.shape.as_instance() {
        Some(instance) => state
            .instance_shapes(&instance)
            .into_iter()
            .map(|(shape, _)| shape)
            .collect(),
        None => vec![object.shape.clone()],
    }
}

/// How an object's lines and fills print: its colour, its width (zero for a hairline) and dashes.
struct Style {
    colour: Colour,
    width: f64,
    dashes: Vec<f64>,
}

/// The style an object prints in: its own colour, or its layer's, or else the default curve
/// colour; its width; and its linetype, the document's own included (#170).
fn style_of(
    state: &State,
    object: &Object,
    layer: Option<&Layer>,
    colour_mode: PrintColour,
) -> Style {
    Style {
        colour: colour_mode.ink(if object.colour.is_some() || layer.is_some() {
            state.object_colour(object)
        } else {
            crate::CURVE_COLOUR
        }),
        width: object
            .print_width
            .resolved(layer)
            .unwrap_or(DEFAULT_PRINT_WIDTH),
        dashes: state.object_pattern(object).to_vec(),
    }
}

/// What one object prints as, through `placing`.
/// The filled outlines of an annotation's letters and arrowheads, one fill for each group.
fn fill_marks(
    fills: &[Vec<Curve>],
    placing: &Placing<'_>,
    colour: Colour,
    source: u64,
    marks: &mut Vec<Mark>,
) {
    for group in fills {
        let contours: Vec<Vec<[f64; 2]>> = group
            .iter()
            .filter_map(|c| c.sample().ok())
            .filter_map(|points| placing.outline(&points))
            .collect();
        if !contours.is_empty() {
            marks.push(Mark::Fill {
                contours,
                colour,
                source: Some(source),
            });
        }
    }
}

fn marks_of(
    state: &State,
    object: &Object,
    layer: Option<&Layer>,
    placing: &Placing<'_>,
    fields: &FieldContext,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) {
    let Style {
        colour,
        width,
        dashes,
    } = style_of(state, object, layer, colour_mode);
    let shapes = printed_shapes(state, object);
    let line = |points: &[Point], curve: Option<&Curve>, marks: &mut Vec<Mark>| {
        let arc = placing.arc_of(curve, points);
        for run in placing.line(points) {
            marks.push(Mark::Line {
                points: run,
                closed: false,
                colour,
                width,
                dashes: dashes.clone(),
                source: Some(object.id),
                arc: arc.clone(),
            });
        }
    };
    for shape in shapes {
        // A section line draws its marks from its record: short dashes, and not its whole length.
        if let Shape::Curve(curve) = &shape
            && let Some(settings) = curva_document::section_line::settings_of(state, object.id)
            && let Ok(points) = curve.sample()
        {
            let drawing = curva_document::section_line::section_line_drawing(
                &settings,
                &points,
                state,
                object.space,
            );
            section_marks(&drawing, &line, placing, colour, object.id, marks);
            continue;
        }
        match &shape {
            Shape::Curve(_)
            | Shape::Body(_)
            | Shape::Instance(_)
            | Shape::Opo(_)
            | Shape::Mesh(_)
            | Shape::SubD(_) => {
                for points in shape_lines(&shape) {
                    let count = points.len();
                    let kept = kept_runs(points, placing.cuts);
                    let curve = carried_curve(&shape, &kept, count);
                    for run in kept {
                        line(&run, curve, marks);
                    }
                }
            }
            // Dots are drawn on the screen and do not print yet.
            Shape::Annotation(curva_document::annotation::Annotation::Dot(_)) => {}
            Shape::Annotation(annotation) => {
                let shown = crate::shown_annotation(annotation, state, object.space, fields);
                let drawing =
                    curva_document::shape::annotation_drawing(&shown, state, object.space);
                let drawing = crate::page_hatch::with_dots(&shown, state, object.space, drawing);
                if let curva_document::annotation::Annotation::Text(text) = &shown {
                    text_marks(text, placing, Some(object.id), marks);
                }
                section_marks(&drawing, &line, placing, colour, object.id, marks);
            }
        }
    }
}

/// Adds a run of points as a line mark.
type LineFn<'a> = dyn Fn(&[Point], Option<&Curve>, &mut Vec<Mark>) + 'a;

/// The marks of a drawn annotation or section line: its outlines as lines, and its filled parts
/// as fills. Letters and arrowheads print filled, so their outlines are not drawn again.
fn section_marks(
    drawing: &curva_document::shape::AnnotationDrawing,
    line: &LineFn<'_>,
    placing: &Placing<'_>,
    colour: Colour,
    id: u64,
    marks: &mut Vec<Mark>,
) {
    let filled: Vec<&Curve> = drawing.fills.iter().flatten().collect();
    for curve in drawing.lines.iter().filter(|c| !filled.contains(c)) {
        if let Ok(points) = curve.sample() {
            line(&points, None, marks);
        }
    }
    fill_marks(&drawing.fills, placing, colour, id, marks);
}

/// A text annotation's lines as invisible text where its outlines are, so a reader can search and
/// copy them. Each line starts a line and a half of letters below the one before.
fn text_marks(
    text: &curva_document::annotation::Text,
    placing: &Placing<'_>,
    source: Option<u64>,
    marks: &mut Vec<Mark>,
) {
    for (line, content) in text.content.lines().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let down = 1.5 * text.height * line as f64;
        let origin: Point = std::array::from_fn(|i| text.origin[i] - text.y[i] * down);
        let ahead: Point = std::array::from_fn(|i| origin[i] + text.x[i]);
        let (Some(at), Some(on)) = ((placing.project)(origin), (placing.project)(ahead)) else {
            continue;
        };
        let (dx, dy) = (on[0] - at[0], on[1] - at[1]);
        let length = dx.hypot(dy);
        if length <= 1e-12 || content.trim().is_empty() {
            continue;
        }
        marks.push(Mark::Text {
            content: content.to_owned(),
            origin: at,
            direction: [dx / length, dy / length],
            letters: text.height * length,
            source,
        });
    }
}

/// The curve a shape's line is carried as an arc from: a curve shape whose one run is all of its
/// points, so no cut took any of it.
fn carried_curve<'a>(shape: &'a Shape, kept: &[Vec<Point>], count: usize) -> Option<&'a Curve> {
    match (shape, kept) {
        (Shape::Curve(curve), [run]) if run.len() == count => Some(curve),
        _ => None,
    }
}

/// The lines a shape other than an annotation prints as, in model coordinates.
fn shape_lines(shape: &Shape) -> Vec<Vec<Point>> {
    let sampled = |curves: Vec<Curve>| curves.iter().filter_map(|c| c.sample().ok()).collect();
    match shape {
        Shape::Curve(curve) => curve.sample().into_iter().collect(),
        Shape::Body(body) => sampled(body.edge_curves().unwrap_or_default()),
        // A mesh prints its borders: all its wires would blacken a scan's print (#267).
        Shape::Mesh(mesh) => {
            let at = mesh.vertices();
            mesh.naked_edges()
                .into_iter()
                .filter_map(|[a, b]| Some(vec![*at.get(a as usize)?, *at.get(b as usize)?]))
                .collect()
        }
        // A SubD prints the lines it draws: its creases and borders, or shown flat its cage's
        // edges (#324).
        Shape::SubD(subd) => sampled(crate::subds::drawing(subd, [0.0; 3]).lines),
        Shape::Instance(_) | Shape::Opo(_) | Shape::Annotation(_) => Vec::new(),
    }
}

/// The parts of the run of points that every one of `cuts` keeps.
fn kept_runs(points: Vec<Point>, cuts: &[PlaneCut]) -> Vec<Vec<Point>> {
    let mut runs = vec![points];
    for cut in cuts {
        let mut kept = Vec::new();
        for points in runs {
            let mut run: Vec<Point> = Vec::new();
            let mut last: Option<(Point, f64)> = None;
            for p in points {
                let side = ahead(cut, p);
                if let Some((from, before)) = last
                    && (before < 0.0) != (side < 0.0)
                {
                    let t = before / (before - side);
                    run.push(std::array::from_fn(|i| from[i] + (p[i] - from[i]) * t));
                }
                if side >= 0.0 {
                    run.push(p);
                } else if !run.is_empty() {
                    kept.push(std::mem::take(&mut run));
                }
                last = Some((p, side));
            }
            kept.push(run);
        }
        runs = kept;
    }
    runs.retain(|run| run.len() > 1);
    runs
}

/// Whether an object prints: not hidden, on a shown layer (with its parents on), and not on a
/// layer `hidden` here, or under one.
fn prints<'a>(state: &'a State, object: &Object, hidden: &[u64]) -> Option<Option<&'a Layer>> {
    let layer = state.layers.iter().find(|l| l.id == object.layer);
    let hidden_here = state
        .layer_chain(object.layer)
        .iter()
        .any(|l| hidden.contains(&l.id));
    let shown = !object.hidden && state.layer_shown(object.layer) && !hidden_here;
    shown.then_some(layer)
}

/// A layout's page, and the materials its plans name that have no hatch definition: sorted, each
/// once, empty when there are none. The screen (print preview) and the printer both draw this.
#[derive(Debug)]
pub struct LayoutDrawing {
    /// The page itself.
    pub page: Page,
    /// The materials of the drawing's plans that have no hatch, so their regions have an outline only.
    pub unhatched: Vec<String>,
}

/// The objects a sheet prints as they are: its own, except a clipping plane's frame, which is a
/// tool and never prints, even on a sheet.
fn sheet_objects(state: &State, layout: u64) -> impl Iterator<Item = &Object> {
    state
        .objects
        .iter()
        .map(|object| &**object)
        .filter(move |o| o.space == Some(layout))
        .filter(move |o| {
            !state
                .clipping_planes
                .iter()
                .any(|plane| plane.frame == o.id)
        })
}

/// The page a layout prints as, with the materials its plans name that have no hatch: its details'
/// views of the model, then its own objects over them; `None` when there is no such layout.
#[must_use]
pub fn layout_drawing(
    doc: &Document,
    layout: u64,
    fields: &FieldContext,
    colour_mode: PrintColour,
) -> Option<LayoutDrawing> {
    layout_drawing_styled(doc, layout, fields, colour_mode, None)
}

/// A detail's clip on the sheet, in millimetres: its frame, cut to its crop where it has one. Drawing (the
/// print and the screen) clips with this. `low` and `high` are the frame in sheet units, `to_mm` the sheet's
/// unit and `model_mm` the model's, both in millimetres.
#[must_use]
pub fn detail_clip_mm(
    detail: &curva_document::layouts::Detail,
    [low, high]: [[f64; 2]; 2],
    model_height: f64,
    to_mm: f64,
    model_mm: f64,
) -> [[f64; 2]; 2] {
    let frame = [
        [low[0] * to_mm, low[1] * to_mm],
        [high[0] * to_mm, high[1] * to_mm],
    ];
    let Some(crop) = detail.crop else {
        return frame;
    };
    let camera = Camera::of_detail(detail, model_height);
    let size = [(high[0] - low[0]) * to_mm, (high[1] - low[1]) * to_mm];
    let corner = [low[0] * to_mm, high[1] * to_mm];
    let project = |p: Point| {
        camera
            .project(p, size)
            .map(|[x, y]| [corner[0] + x, corner[1] - y])
    };
    crop_on_sheet(&camera, crop, model_mm, &project).map_or(frame, |cut| intersect(frame, cut))
}

/// The model's origin: the zero of the model's coordinates. Every route (print, screen, picks) puts a crop's
/// zero here, so the crop stays on the same part of the model when the camera's target moves.
pub const MODEL_ORIGIN: Point = [0.0; 3];

/// The model point a crop's place `c` in the view plane stands on. `c` is in millimetres at real size; it is
/// divided by the model's unit to give model units along the camera's right and up. The plane runs through
/// the model's origin at the depth the camera sees it, so the crop does not move when the target does.
fn crop_point(camera: &Camera, c: [f64; 2], model_mm: f64) -> Point {
    let (forward, right, up) = camera.axes();
    let eye = camera.eye();
    let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let rel: Point = std::array::from_fn(|i| MODEL_ORIGIN[i] - eye[i]);
    let depth = dot(rel, forward);
    let x = dot(rel, right) + c[0] / model_mm;
    let y = dot(rel, up) + c[1] / model_mm;
    std::array::from_fn(|i| eye[i] + forward[i] * depth + right[i] * x + up[i] * y)
}

/// The four corners of a crop, as points of the model.
fn crop_corners(camera: &Camera, crop: ViewCrop, model_mm: f64) -> [Point; 4] {
    [
        crop_point(camera, crop.min, model_mm),
        crop_point(camera, [crop.max[0], crop.min[1]], model_mm),
        crop_point(camera, crop.max, model_mm),
        crop_point(camera, [crop.min[0], crop.max[1]], model_mm),
    ]
}

/// A crop's box in the pixels `project` gives its corners, as the smallest box that holds them. `None` when a
/// corner has no place there.
fn crop_on_sheet(
    camera: &Camera,
    crop: ViewCrop,
    model_mm: f64,
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
) -> Option<[[f64; 2]; 2]> {
    let mut low = [f64::MAX; 2];
    let mut high = [f64::MIN; 2];
    for corner in crop_corners(camera, crop, model_mm) {
        let [x, y] = project(corner)?;
        low = [low[0].min(x), low[1].min(y)];
        high = [high[0].max(x), high[1].max(y)];
    }
    Some([low, high])
}

/// A detail's crop as the pointer sees it: a click inside the crop's box on the screen is inside the crop.
#[derive(Clone, Copy, Debug)]
pub struct CropKeep {
    pub crop: ViewCrop,
    pub model_mm: f64,
}

impl CropKeep {
    /// The crop's box in the pane's pixels, as `camera` shows it at `size`.
    #[must_use]
    pub fn screen_box(&self, camera: &Camera, size: [f64; 2]) -> Option<[[f64; 2]; 2]> {
        crop_on_sheet(camera, self.crop, self.model_mm, &|p| {
            camera.project(p, size)
        })
    }

    /// Whether the pointer at `screen`, in the pane's pixels, is inside the crop.
    #[must_use]
    pub fn contains(&self, camera: &Camera, screen: [f64; 2], size: [f64; 2]) -> bool {
        self.screen_box(camera, size).is_some_and(|[low, high]| {
            (low[0]..=high[0]).contains(&screen[0]) && (low[1]..=high[1]).contains(&screen[1])
        })
    }

    /// The window from `a` to `b` in the pane, cut to the crop: `None` when none of it is inside.
    #[must_use]
    pub fn clip_window(
        &self,
        camera: &Camera,
        a: [f64; 2],
        b: [f64; 2],
        size: [f64; 2],
    ) -> Option<([f64; 2], [f64; 2])> {
        let [low, high] = self.screen_box(camera, size)?;
        let lo = [a[0].min(b[0]).max(low[0]), a[1].min(b[1]).max(low[1])];
        let hi = [a[0].max(b[0]).min(high[0]), a[1].max(b[1]).min(high[1])];
        (lo[0] <= hi[0] && lo[1] <= hi[1]).then_some((lo, hi))
    }
}

/// The rectangle both `a` and `b` cover: the crop clipped to the frame it sits in.
fn intersect(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> [[f64; 2]; 2] {
    [
        [a[0][0].max(b[0][0]), a[0][1].max(b[0][1])],
        [a[1][0].min(b[1][0]), a[1][1].min(b[1][1])],
    ]
}

/// A sheet's page, as [`layout_drawing`], with each plan's cut lines drawn in the view's cut style
/// when a view is given. The same view gives the same cut lines on the screen and on paper (live-plans
/// spec §1).
/// A sheet's page, as [`layout_drawing`], with each plan's cut lines drawn in the view's cut style
/// when a view is given. The same view gives the same cut lines on the screen and on paper (live-plans
/// spec §1).
#[must_use]
pub fn layout_drawing_styled(
    doc: &Document,
    layout: u64,
    fields: &FieldContext,
    colour_mode: PrintColour,
    view: Option<&curva_document::style::ViewStyle>,
) -> Option<LayoutDrawing> {
    let sheet = doc.layout(layout)?;
    let to_mm = sheet.unit.millimetres();
    let model_mm = doc.state().unit.millimetres();
    let mut marks = Vec::new();
    let mut unhatched = Vec::new();
    for (detail, [low, high]) in doc.details_on(layout) {
        // The layers the detail's view hides are hidden here too.
        let detail = doc.detail_as_drawn(&detail);
        let model_height = detail.scale.map_or(detail.distance, |scale| {
            (high[1] - low[1]) * to_mm / scale / model_mm
        });
        let camera = Camera::of_detail(&detail, model_height);
        // The frame as a screen of its own size in millimetres, downward Y.
        let size = [(high[0] - low[0]) * to_mm, (high[1] - low[1]) * to_mm];
        if size[0] <= 0.0 || size[1] <= 0.0 {
            continue;
        }
        let corner = [low[0] * to_mm, high[1] * to_mm];
        let project = |p: Point| {
            camera
                .project(p, size)
                .map(|[x, y]| [corner[0] + x, corner[1] - y])
        };
        // A detail clips to its frame, and to its crop inside it: the same clip the screen uses.
        let clip = detail_clip_mm(&detail, [low, high], model_height, to_mm, model_mm);
        let placing = Placing {
            project: &project,
            frame: Some(clip),
            cuts: &[],
        };
        unhatched.extend(detail::detail_marks(
            doc,
            &detail,
            &camera,
            &placing,
            fields,
            colour_mode,
            CutStyle::for_view(view),
            &mut marks,
        ));
        detail_title_marks(
            doc,
            layout,
            detail.frame,
            colour_mode.ink(crate::CURVE_COLOUR),
            &mut marks,
        );
    }
    object_marks(doc, layout, to_mm, fields, colour_mode, &mut marks);
    unhatched.sort();
    unhatched.dedup();
    Some(LayoutDrawing {
        page: Page {
            name: sheet.name.clone(),
            size: [sheet.size[0] * to_mm, sheet.size[1] * to_mm],
            marks,
        },
        unhatched,
    })
}

/// The marks of a sheet's own objects, on paper at sheet size, leaving off a detail's frame when it is switched off.
fn object_marks(
    doc: &Document,
    layout: u64,
    to_mm: f64,
    fields: &FieldContext,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) {
    let state = doc.state();
    let flat = move |p: Point| Some([p[0] * to_mm, p[1] * to_mm]);
    let placing = Placing {
        project: &flat,
        frame: None,
        cuts: &[],
    };
    for object in sheet_objects(state, layout) {
        // A detail's frame rectangle is left off the print when it is switched off.
        if doc.frame_printed_off(object.id) {
            continue;
        }
        if let Some(layer) = prints(state, object, &[]) {
            marks_of(
                state,
                object,
                layer,
                &placing,
                fields,
                colour_mode,
                &mut marks,
            );
        }
    }
}

/// The height of a detail's title letters on paper, in millimetres.
const TITLE_HEIGHT_MM: f64 = 3.5;

/// Where a detail's drawing title sits on its sheet: its words, the baseline's left end and the letters' height, in
/// sheet units. None when the detail has no title shown.
#[derive(Clone, Debug, PartialEq)]
pub struct DetailTitlePlace {
    /// The words, "number  view name  scale".
    pub words: String,
    /// The baseline's left end, under the frame's lower left corner, in sheet units.
    pub origin: [f64; 2],
    /// The letters' height, in sheet units.
    pub height: f64,
}

/// A detail's title place on its sheet, shared by the paper and the screen so they agree.
#[must_use]
pub fn detail_title_place(doc: &Document, layout: u64, frame: u64) -> Option<DetailTitlePlace> {
    let words = doc.detail_title_text(layout, frame)?;
    let sheet = doc.layout(layout)?;
    let (_, [low, _]) = doc
        .details_on(layout)
        .into_iter()
        .find(|(d, _)| d.frame == frame)?;
    let height = TITLE_HEIGHT_MM / sheet.unit.millimetres();
    Some(DetailTitlePlace {
        words,
        origin: [low[0], low[1] - 1.5 * height],
        height,
    })
}

/// A detail's drawing title as paper marks, in millimetres: its words in the sheet's text style, drawn as the
/// sheet's own text is. Nothing when the detail has no title shown.
fn detail_title_marks(
    doc: &Document,
    layout: u64,
    frame: u64,
    colour: Colour,
    marks: &mut Vec<Mark>,
) {
    let Some(place) = detail_title_place(doc, layout, frame) else {
        return;
    };
    let Some(sheet) = doc.layout(layout) else {
        return;
    };
    let to_mm = sheet.unit.millimetres();
    let text = curva_document::annotation::Text {
        content: place.words,
        origin: [place.origin[0], place.origin[1], 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: place.height,
        font: None,
        align: curva_document::annotation::TextAlign::Left,
        style: 0,
    };
    let flat = move |p: Point| Some([p[0] * to_mm, p[1] * to_mm]);
    let placing = Placing {
        project: &flat,
        frame: None,
        cuts: &[],
    };
    text_marks(&text, &placing, None, marks);
    let drawing = curva_document::shape::annotation_drawing(
        &curva_document::annotation::Annotation::Text(text),
        doc.state(),
        Some(layout),
    );
    let filled: Vec<&Curve> = drawing.fills.iter().flatten().collect();
    for curve in drawing.lines.iter().filter(|c| !filled.contains(c)) {
        if let Ok(points) = curve.sample() {
            marks.push(Mark::Line {
                points,
                closed: false,
                colour,
                width: 0.0,
                dashes: Vec::new(),
                source: None,
            });
        }
    }
    for group in &drawing.fills {
        let contours: Vec<Vec<[f64; 2]>> = group
            .iter()
            .filter_map(|c| c.sample().ok())
            .filter_map(|points| placing.outline(&points))
            .collect();
        if !contours.is_empty() {
            marks.push(Mark::Fill {
                contours,
                colour,
                source: None,
            });
        }
    }
}

/// The page a layout prints as; `None` when there is no such layout. See `layout_drawing`.
#[must_use]
pub fn layout_page(
    doc: &Document,
    layout: u64,
    fields: &FieldContext,
    colour_mode: PrintColour,
) -> Option<Page> {
    layout_drawing(doc, layout, fields, colour_mode).map(|drawing| drawing.page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::drawing::Mark;

    fn lines(page: &Page) -> Vec<&Vec<[f64; 2]>> {
        page.marks
            .iter()
            .filter_map(|m| match m {
                Mark::Line { points, .. } => Some(points),
                Mark::Fill { .. } | Mark::Hatch { .. } => None,
                Mark::Text { .. } => None,
            })
            .collect()
    }

    #[test]
    fn a_layout_prints_its_sheet_objects_at_paper_size() {
        let mut doc = Document::default();
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(sheet));
        doc.add(Curve::line([10.0, 10.0, 0.0], [110.0, 10.0, 0.0]).unwrap());
        // A model line does not print where no detail shows it.
        doc.set_space(None);
        doc.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
        let page =
            layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
        assert_eq!(page.name, "Plan");
        assert!((page.size[0] - 297.0).abs() < 1e-9 && (page.size[1] - 210.0).abs() < 1e-9);
        let found = lines(&page);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].first(), Some(&[10.0, 10.0]));
        // White on screen prints black.
        let Mark::Line { colour, .. } = &page.marks[0] else {
            panic!();
        };
        assert_eq!(*colour, [0.0; 3]);
    }

    #[test]
    fn a_detail_prints_the_model_at_its_scale_clipped_to_its_frame() {
        let mut doc = Document::default();
        // A model line 10 m long, in millimetres, through the origin.
        doc.add(Curve::line([-5000.0, 0.0, 0.0], [5000.0, 0.0, 0.0]).unwrap());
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
            curva_document::layouts::Detail {
                crop: None,
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 1.0,
                scale: Some(0.01),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        let page =
            layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
        // At 1:100 the 10 m line is 100 mm on paper, exactly the frame's width: it runs across
        // the frame's middle, from edge to edge.
        let found = lines(&page);
        let across = found
            .iter()
            .find(|run| run.len() == 2 && (run[0][1] - 100.0).abs() < 1e-6)
            .expect("the model line across the detail");
        let xs = [
            across[0][0].min(across[1][0]),
            across[0][0].max(across[1][0]),
        ];
        assert!(
            (xs[0] - 50.0).abs() < 1e-6 && (xs[1] - 150.0).abs() < 1e-6,
            "{xs:?}"
        );
    }

    /// A sheet with one detail framed 50 to 150 mm, its scale 1:100, and the words its page prints.
    fn detail_sheet(shown: bool) -> (Document, u64, Vec<String>) {
        let mut doc = Document::default();
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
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
            curva_document::layouts::Detail {
                crop: None,
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 1.0,
                scale: Some(0.01),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        doc.set_detail_title_shown(frame, shown);
        let page =
            layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
        let words = page
            .marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Text { content, .. } => Some(content.clone()),
                _ => None,
            })
            .collect();
        (doc, sheet, words)
    }

    #[test]
    fn a_detail_title_prints_under_its_frame_and_a_hidden_one_does_not() {
        let (_, _, words) = detail_sheet(true);
        assert!(words.iter().any(|w| w == "1  1:100"), "{words:?}");
        let (_, _, words) = detail_sheet(false);
        assert!(!words.iter().any(|w| w.contains("1:100")), "{words:?}");
    }

    /// A sheet with two model lines, one on each of two layers, and a detail placed from a view
    /// on it. The view hides the second layer when `view_hides`; the detail hides it itself when
    /// `detail_hides`, as a detail from before views kept layers did.
    fn page_with_a_hidden_layer(view_hides: bool, detail_hides: bool) -> Page {
        let mut doc = Document::default();
        let shown = doc.add_layer("Shown".to_owned());
        let hidden = doc.add_layer("Hidden".to_owned());
        let on_shown = doc.add(Curve::line([-5000.0, 0.0, 0.0], [5000.0, 0.0, 0.0]).unwrap());
        let on_hidden = doc.add(Curve::line([0.0, -5000.0, 0.0], [0.0, 5000.0, 0.0]).unwrap());
        doc.move_to_layer(&[on_shown], shown);
        doc.move_to_layer(&[on_hidden], hidden);
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(sheet));
        doc.save_view(curva_document::SavedView {
            id: 0,
            look: None,
            display: None,
            name: "Plan view".to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10000.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: view_hides.then(|| vec![hidden]),
            sun: None,
            locked: false,
            folder: None,
            scale: Some(0.01),
            section_cut: None,
        });
        let view = doc.saved_view("Plan view").unwrap().id;
        doc.place_view_in_free_space(view, sheet, None, None)
            .unwrap();
        let frame = doc.details_on(sheet)[0].0.frame;
        doc.change_detail(frame, |d| {
            if detail_hides {
                d.hidden_layers = vec![hidden];
            }
        });
        layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap()
    }

    #[test]
    fn a_view_hiding_a_layer_prints_the_same_lines_as_a_detail_hiding_it() {
        let by_view = page_with_a_hidden_layer(true, false);
        let by_detail = page_with_a_hidden_layer(false, true);
        let everything = page_with_a_hidden_layer(false, false);
        assert_eq!(lines(&by_view), lines(&by_detail));
        assert_ne!(
            lines(&by_view),
            lines(&everything),
            "the hidden layer draws when nothing hides it"
        );
    }

    #[test]
    fn text_prints_filled() {
        let mut doc = Document::default();
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(sheet));
        doc.add_annotation(curva_document::annotation::Annotation::Text(
            curva_document::annotation::Text {
                content: "AB".to_owned(),
                origin: [20.0, 20.0, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: 5.0,
                font: None,
                align: curva_document::annotation::TextAlign::Left,
                style: 0,
            },
        ));
        let page =
            layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
        // The letters print as filled outlines, and the words also go down once as searchable text
        // over them (the text layer), so a reader can find "AB".
        let fills = page
            .marks
            .iter()
            .filter(|m| matches!(m, Mark::Fill { .. }))
            .count();
        let words: Vec<&str> = page
            .marks
            .iter()
            .filter_map(|m| match m {
                Mark::Text { content, .. } => Some(content.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(fills, 2, "the letters print as filled outlines");
        assert_eq!(words, ["AB"], "and the words are searchable text");
    }

    /// Twice the model and shifted: a projection that keeps circles round.
    fn scaled(p: Point) -> Option<[f64; 2]> {
        Some([2.0 * p[0] + 5.0, 2.0 * p[1] - 3.0])
    }

    /// The same, mirrored in x: the projected arc turns the other way.
    fn mirrored(p: Point) -> Option<[f64; 2]> {
        Some([-2.0 * p[0] + 5.0, 2.0 * p[1] - 3.0])
    }

    /// Every projected point lies on the paper arc `carried` describes, within its sweep.
    fn lies_on(carried: &PageArc, points: &[Point], project: &dyn Fn(Point) -> Option<[f64; 2]>) {
        let PageArc::Arc {
            centre,
            radius,
            start_deg,
            sweep_deg,
        } = carried
        else {
            panic!("an arc, not {carried:?}");
        };
        for p in points {
            let [x, y] = project(*p).unwrap();
            let distance = (x - centre[0]).hypot(y - centre[1]);
            assert!((distance - radius).abs() < 1e-6, "radius {distance}");
            let angle = (y - centre[1]).atan2(x - centre[0]).to_degrees();
            let turned = (angle - start_deg).rem_euclid(360.0);
            assert!(
                turned <= sweep_deg + 1e-6 || turned >= 360.0 - 1e-6,
                "turned {turned} of {sweep_deg}"
            );
        }
    }

    #[test]
    fn an_arc_the_projection_keeps_round_is_carried_as_its_paper_arc() {
        let arc = Curve::Arc {
            centre: [10.0, 0.0, 0.0],
            radius: 3.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            sweep: std::f64::consts::FRAC_PI_2,
        };
        let placing = Placing {
            project: &scaled,
            frame: None,
            cuts: &[],
        };
        let points = arc.sample().unwrap();
        let carried = placing
            .arc_of(Some(&arc), &points)
            .expect("a circle on paper");
        let PageArc::Arc {
            centre,
            radius,
            start_deg,
            sweep_deg,
        } = &carried
        else {
            panic!("an arc, not {carried:?}");
        };
        assert!((centre[0] - 25.0).abs() < 1e-9 && (centre[1] + 3.0).abs() < 1e-9);
        assert!((radius - 6.0).abs() < 1e-9);
        assert!(start_deg.abs() < 1e-6 && (sweep_deg - 90.0).abs() < 1e-6);
        lies_on(&carried, &points, &scaled);
    }

    #[test]
    fn a_mirrored_arc_is_carried_turning_counter_clockwise_from_its_start() {
        let arc = Curve::Arc {
            centre: [10.0, 0.0, 0.0],
            radius: 3.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            sweep: std::f64::consts::FRAC_PI_2,
        };
        let placing = Placing {
            project: &mirrored,
            frame: None,
            cuts: &[],
        };
        let points = arc.sample().unwrap();
        let carried = placing
            .arc_of(Some(&arc), &points)
            .expect("a circle on paper");
        let PageArc::Arc {
            start_deg,
            sweep_deg,
            ..
        } = &carried
        else {
            panic!("an arc, not {carried:?}");
        };
        assert!((start_deg - 90.0).abs() < 1e-6 && (sweep_deg - 90.0).abs() < 1e-6);
        lies_on(&carried, &points, &mirrored);
    }

    #[test]
    fn a_circle_keeps_its_centre_and_radius_and_a_squashed_one_is_not_carried() {
        let circle = Curve::Circle {
            centre: [10.0, 0.0, 0.0],
            radius: 3.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        };
        let placing = Placing {
            project: &scaled,
            frame: None,
            cuts: &[],
        };
        let points = circle.sample().unwrap();
        let Some(PageArc::Circle { centre, radius }) = placing.arc_of(Some(&circle), &points)
        else {
            panic!("a circle on paper");
        };
        assert!((centre[0] - 25.0).abs() < 1e-9 && (centre[1] + 3.0).abs() < 1e-9);
        assert!((radius - 6.0).abs() < 1e-9);
        let skewed = |p: Point| Some([2.0 * p[0] + p[1], 2.0 * p[1]]);
        let skew = Placing {
            project: &skewed,
            frame: None,
            cuts: &[],
        };
        assert!(skew.arc_of(Some(&circle), &points).is_none());
    }

    #[test]
    fn an_arc_cut_by_the_frame_is_not_carried() {
        let arc = Curve::Circle {
            centre: [10.0, 0.0, 0.0],
            radius: 3.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        };
        let points = arc.sample().unwrap();
        let outside = Placing {
            project: &scaled,
            frame: Some([[0.0, 0.0], [100.0, 100.0]]),
            cuts: &[],
        };
        assert!(outside.arc_of(Some(&arc), &points).is_none());
        let inside = Placing {
            project: &scaled,
            frame: Some([[-10.0, -10.0], [100.0, 100.0]]),
            cuts: &[],
        };
        assert!(inside.arc_of(Some(&arc), &points).is_some());
    }
}

#[cfg(test)]
mod width_tests {
    use super::*;
    use curva_document::PrintWidth;

    /// The width a line prints at, with no layer width to follow.
    fn width_of(doc: &Document, id: u64) -> f64 {
        let object = doc.state().object(id).unwrap();
        style_of(doc.state(), object, None, PrintColour::Display).width
    }

    #[test]
    fn a_line_with_no_print_width_prints_at_the_default_and_a_hairline_stays_a_hairline() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap());
        doc.set_print_width(&[id], PrintWidth::Default);
        assert_eq!(width_of(&doc, id), DEFAULT_PRINT_WIDTH);
        doc.set_print_width(&[id], PrintWidth::Millimetres(0.0));
        assert_eq!(width_of(&doc, id), 0.0);
    }
}

#[cfg(test)]
mod crop_tests {
    use super::*;
    use curva_document::layouts::Detail;

    /// A top detail at 1:50 whose crop is 4000 by 2700 mm of model, in a model in millimetres.
    fn cropped() -> Detail {
        Detail {
            frame: 0,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 0.0,
            scale: Some(0.02),
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
            crop: Some(ViewCrop {
                min: [-2000.0, -1350.0],
                max: [2000.0, 1350.0],
            }),
        }
    }

    #[test]
    fn a_crop_of_4000_by_2700_mm_is_80_by_54_mm_on_paper_at_1_to_50() {
        let detail = cropped();
        let size = [200.0, 150.0];
        let camera = Camera::of_detail(&detail, 150.0 / 0.02);
        let project = |p: Point| camera.project(p, size);
        let cut = crop_on_sheet(
            &camera,
            ViewCrop {
                min: [-2000.0, -1350.0],
                max: [2000.0, 1350.0],
            },
            1.0,
            [0.0; 3],
            &project,
        )
        .unwrap();
        assert!((cut[1][0] - cut[0][0] - 80.0).abs() < 1e-6);
        assert!((cut[1][1] - cut[0][1] - 54.0).abs() < 1e-6);
    }

    #[test]
    fn a_click_inside_the_crop_is_kept_and_one_outside_is_not() {
        let detail = cropped();
        let size = [200.0, 150.0];
        let camera = Camera::of_detail(&detail, 7.5);
        let keep = CropKeep {
            crop: detail.crop.unwrap(),
            model_mm: 1.0,
        };
        let [low, high] = keep.screen_box(&camera, size).unwrap();
        let middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
        assert!(keep.contains(&camera, middle, size));
        assert!(!keep.contains(&camera, [low[0] - 5.0, middle[1]], size));
    }

    #[test]
    fn the_crop_stays_on_the_same_part_of_the_model_when_the_target_moves() {
        let detail = cropped();
        let moved = Detail {
            target: [1000.0, 0.0, 0.0],
            ..cropped()
        };
        let crop = detail.crop.unwrap();
        let first = crop_corners(&Camera::of_detail(&detail, 7.5), crop, 1.0);
        let second = crop_corners(&Camera::of_detail(&moved, 7.5), crop, 1.0);
        for (a, b) in first.into_iter().zip(second) {
            assert!(curva_kernel::gap(a, b) < 1e-6, "{a:?} moved to {b:?}");
        }
    }

    #[test]
    fn a_window_is_cut_to_the_crop() {
        let detail = cropped();
        let size = [200.0, 150.0];
        let camera = Camera::of_detail(&detail, 7.5);
        let keep = CropKeep {
            crop: detail.crop.unwrap(),
            model_mm: 1.0,
        };
        let [low, high] = keep.screen_box(&camera, size).unwrap();
        let (a, b) = keep
            .clip_window(
                &camera,
                [low[0] - 50.0, low[1] - 50.0],
                [high[0] + 50.0, high[1] + 50.0],
                size,
            )
            .unwrap();
        assert!((a[0] - low[0]).abs() < 1e-9 && (b[1] - high[1]).abs() < 1e-9);
    }

    #[test]
    fn a_crop_in_metres_gives_the_same_paper_size() {
        let detail = cropped();
        let size = [200.0, 150.0];
        // In a model in metres a unit is 1000 mm, so the same 150 mm sheet is 7.5 model units tall; the crop
        // stays in millimetres whatever the unit is.
        let camera = Camera::of_detail(&detail, 7.5);
        let project = |p: Point| camera.project(p, size);
        let cut = crop_on_sheet(&camera, detail.crop.unwrap(), 1000.0, &project).unwrap();
        assert!((cut[1][0] - cut[0][0] - 80.0).abs() < 1e-6);
        assert!((cut[1][1] - cut[0][1] - 54.0).abs() < 1e-6);
    }

    #[test]
    fn the_clip_is_the_crop_inside_the_frame() {
        let frame = [[0.0, 0.0], [100.0, 100.0]];
        assert_eq!(
            intersect(frame, [[-10.0, 20.0], [50.0, 200.0]]),
            [[0.0, 20.0], [50.0, 100.0]]
        );
    }
}
