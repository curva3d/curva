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
use curva_document::fields::FieldContext;

/// The width, in millimetres, of a line with no print width of its own (ByLayer with no layer width, or
/// Default): Rhino's thinnest common width, visible on paper. A width set to 0 stays a hairline.
pub const DEFAULT_PRINT_WIDTH: f64 = 0.13;

#[cfg(test)]
mod colour_tests;
mod detail;
#[cfg(test)]
mod dimension_tests;
pub mod margin;
pub use detail::{CutStyle, PlanKeeper, plan_keeper, plan_page};
mod fit;
pub mod plan;
mod raster;

pub use fit::{Placement, fit_page, fit_scale, fit_within, fits_within, place_at_size, placement};

pub use raster::page_png;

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
    /// Shades of grey: each colour at its brightness, with white and near-white printing black
    /// as they do in `Display`.
    Grey,
}

/// The lightest a colour may be and still count as near-white (its HSV value, the largest of its
/// red, green and blue, from 0 to 1). Pure white and a very pale grey are above it.
pub(crate) const NEAR_WHITE_VALUE: f32 = 0.9;

/// The most colour a near-white colour may keep (its HSV saturation: the spread of red, green and
/// blue over the largest, from 0 to 1). A pale yellow such as RGB 255, 250, 200 has 0.22 and a pale
/// blue such as RGB 200, 220, 255 has 0.22, so both print as they are; a white with a faint tint
/// such as RGB 250, 250, 255 has 0.02 and prints black.
pub(crate) const NEAR_WHITE_SATURATION: f32 = 0.1;

/// Whether `colour` is near-white: light enough and with so little colour that it vanishes on paper.
#[must_use]
pub(crate) fn is_near_white(colour: Colour) -> bool {
    let max = colour.iter().copied().fold(f32::MIN, f32::max);
    let min = colour.iter().copied().fold(f32::MAX, f32::min);
    let saturation = if max <= 0.0 { 0.0 } else { (max - min) / max };
    max >= NEAR_WHITE_VALUE && saturation <= NEAR_WHITE_SATURATION
}

impl PrintColour {
    fn ink(self, colour: Colour) -> Colour {
        let light = 0.299 * colour[0] + 0.587 * colour[1] + 0.114 * colour[2];
        match self {
            Self::Black => [0.0; 3],
            Self::Display if is_near_white(colour) => [0.0; 3],
            Self::Display => colour,
            Self::Grey if is_near_white(colour) => [0.0; 3],
            Self::Grey => [light; 3],
        }
    }
}

/// Where model points land on paper, and the box marks are clipped to.
struct Placing<'a> {
    /// The denominator of the page the marks are drawn at (1 to this), when it is drawn at a scale.
    /// A model annotation on such a page takes its paper sizes at this scale.
    denominator: Option<f64>,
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
            state.object_print_colour(object)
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
/// A model note drawn on a page at a scale takes its paper height at that scale: its height in the
/// model is its paper height at the document's drawing scale, so it is scaled by the page's
/// denominator over that. Other annotation, and a note on a sheet, is unchanged.
fn note_at_page_scale(
    shown: curva_document::annotation::Annotation,
    state: &State,
    denominator: Option<f64>,
    space: Option<u64>,
) -> curva_document::annotation::Annotation {
    match (&shown, denominator, space) {
        (curva_document::annotation::Annotation::Text(text), Some(denominator), None) => {
            let mut text = text.clone();
            text.height = text.height / state.annotation_scale * denominator;
            curva_document::annotation::Annotation::Text(text)
        }
        _ => shown,
    }
}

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
            Shape::Annotation(annotation) => annotation_marks(
                state,
                object,
                annotation,
                placing,
                fields,
                (colour, &line),
                marks,
            ),
        }
    }
}

/// Adds a run of points as a line mark.
type LineFn<'a> = dyn Fn(&[Point], Option<&Curve>, &mut Vec<Mark>) + 'a;

/// A text or dimension annotation's marks on a page: its drawing, sized by the page's scale and the
/// document's drawing scale, its text as invisible text, and its fills.
fn annotation_marks(
    state: &State,
    object: &Object,
    annotation: &curva_document::annotation::Annotation,
    placing: &Placing<'_>,
    fields: &FieldContext,
    (colour, line): (Colour, &LineFn<'_>),
    marks: &mut Vec<Mark>,
) {
    let shown = crate::shown_annotation(annotation, state, object.space, fields);
    // A model note on a page at a scale is drawn at its paper size at that scale, as a
    // model dimension is: its height is its paper height, in model units at the
    // document's drawing scale, times the page's denominator.
    let shown = note_at_page_scale(shown, state, placing.denominator, object.space);
    // A model annotation on a page at a scale keeps its paper sizes at that scale; a
    // sheet's own annotation takes its paper, and other model annotation the document's
    // drawing scale.
    let drawing = match (placing.denominator, object.space) {
        (Some(denominator), None) => {
            curva_document::shape::annotation_drawing_on_page(&shown, state, denominator)
        }
        _ => curva_document::shape::annotation_drawing(&shown, state, object.space),
    };
    let drawing = crate::page_hatch::with_dots(&shown, state, object.space, drawing);
    if let curva_document::annotation::Annotation::Text(text) = &shown {
        text_marks(text, placing, Some(object.id), marks);
    }
    section_marks(&drawing, line, placing, colour, object.id, marks);
}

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
    let state = doc.state();
    let to_mm = sheet.unit.millimetres();
    let model_mm = state.unit.millimetres();
    let mut marks = Vec::new();
    let mut unhatched = Vec::new();
    for (detail, [low, high]) in doc.details_on(layout) {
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
        let project = move |p: Point| {
            camera
                .project(p, size)
                .map(|[x, y]| [corner[0] + x, corner[1] - y])
        };
        let placing = Placing {
            denominator: detail.scale.map(|scale| 1.0 / scale),
            project: &project,
            frame: Some([
                [low[0] * to_mm, low[1] * to_mm],
                [high[0] * to_mm, high[1] * to_mm],
            ]),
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
    }
    let flat = move |p: Point| Some([p[0] * to_mm, p[1] * to_mm]);
    let placing = Placing {
        denominator: None,
        project: &flat,
        frame: None,
        cuts: &[],
    };
    for object in sheet_objects(state, layout) {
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
mod tests;

#[cfg(test)]
mod width_tests;
