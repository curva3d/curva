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

mod detail;
pub use detail::{
    CutStyle, PlanKeeper, ShadowKeeper, ShadowLook, plan_keeper, plan_overhead, plan_page,
    plan_shadows,
};
pub mod plan;
mod raster;

pub use raster::page_png;

/// A pane's section page: the marks of [`detail::pane_section_marks`], on the paper of `paper`
/// millimetres, as a pane with a section view draws them. Public for the app's overlay.
#[must_use]
pub fn pane_section(
    doc: &Document,
    pane: usize,
    camera: &Camera,
    display: &str,
    paper: [f64; 2],
    scale: Option<f64>,
) -> Vec<Mark> {
    detail::pane_section_marks(doc, pane, camera, display, paper, scale)
}

/// The Paper style's line weights, in paper millimetres (spec `views-and-styles.md`, Paper). They
/// are set here, in one place, so a view can change them later.
pub(crate) mod paper_weights {
    use curva_document::plan::PlanRole;

    /// A cut outline: the walls and columns the plane cuts, heavier than the rest.
    pub const CUT_OUTLINE_MM: f64 = 0.50;
    /// A cut leaf, frame or mullion: heavier than a line between layers, lighter than a cut wall.
    pub const FRAME_MM: f64 = 0.25;
    /// A line between layers, and an object seen beyond the cut.
    pub const LAYER_MM: f64 = 0.18;
    /// A door's swing, glass and furniture: the thinnest lines a plan draws.
    pub const SWING_MM: f64 = 0.13;
    /// A hatch line.
    pub const HATCH_MM: f64 = 0.09;

    /// The weight of a plan line by what it is: a swing, glass or furniture at `SWING_MM`; a cut leaf,
    /// frame, sash or mullion at `FRAME_MM`; any other line at `LAYER_MM`.
    #[must_use]
    pub fn line_weight(role: PlanRole, category: &str) -> f64 {
        match (role, category) {
            (PlanRole::Swing, _) | (_, "glass" | "furniture") => SWING_MM,
            (
                PlanRole::Cut | PlanRole::OpenLeaf,
                "leaf" | "sash" | "frame" | "mullion" | "door" | "window",
            ) => FRAME_MM,
            _ => LAYER_MM,
        }
    }

    /// The weight of a cut outline by its category: a leaf, frame, trim, hardware or glass at
    /// `FRAME_MM`; walls, columns and anything without a category at `CUT_OUTLINE_MM`.
    #[must_use]
    pub fn cut_weight(category: &str) -> f64 {
        match category {
            "leaf" | "frame" | "trim" | "hardware" | "glass" | "door" | "window" => FRAME_MM,
            _ => CUT_OUTLINE_MM,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_cut_leaf_frame_trim_hardware_or_glass_outline_is_frame_weight() {
            for category in [
                "leaf", "frame", "trim", "hardware", "glass", "door", "window",
            ] {
                assert_eq!(cut_weight(category), FRAME_MM, "{category}");
            }
            assert_eq!(cut_weight("structure"), CUT_OUTLINE_MM);
            assert_eq!(cut_weight(""), CUT_OUTLINE_MM);
        }

        #[test]
        fn a_cut_leaf_or_frame_is_heavier_than_a_swing_and_a_layer_line_between() {
            assert_eq!(line_weight(PlanRole::Cut, "leaf"), FRAME_MM);
            assert_eq!(line_weight(PlanRole::OpenLeaf, "frame"), FRAME_MM);
            assert_eq!(line_weight(PlanRole::Swing, "leaf"), SWING_MM);
            assert_eq!(line_weight(PlanRole::Cut, "glass"), SWING_MM);
            assert_eq!(line_weight(PlanRole::Cut, "window"), FRAME_MM);
            assert_eq!(line_weight(PlanRole::Projected, "structure"), LAYER_MM);
            assert!(SWING_MM < LAYER_MM && LAYER_MM < FRAME_MM && FRAME_MM < CUT_OUTLINE_MM);
        }
    }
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
    /// The denominator of the page the marks are drawn at (1 to this), when it is drawn at a scale.
    /// A model annotation on such a page takes its paper sizes at this scale.
    denominator: Option<f64>,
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
        width: object.print_width.resolved(layer).unwrap_or(0.0),
        dashes: state.object_pattern(object).to_vec(),
    }
}

/// What one object prints as, through `placing`.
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
                // A model annotation on a page at a scale keeps its paper sizes at that scale; a sheet's
                // annotation takes its own.
                let drawing = match (placing.denominator, object.space) {
                    (Some(denominator), None) => curva_document::shape::annotation_drawing_on_page(
                        &shown,
                        state,
                        denominator,
                    ),
                    _ => curva_document::shape::annotation_drawing(&shown, state, object.space),
                };
                let drawing = crate::page_hatch::with_dots(&shown, state, object.space, drawing);
                // Letters and arrowheads print filled; their outlines are not drawn again.
                let filled: Vec<&Curve> = drawing.fills.iter().flatten().collect();
                for curve in drawing.lines.iter().filter(|c| !filled.contains(c)) {
                    if let Ok(points) = curve.sample() {
                        line(&points, None, marks);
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
                            source: Some(object.id),
                            rule: curva_document::drawing::FillRule::EvenOdd,
                        });
                    }
                }
            }
        }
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
            &detail::Scope::of_detail(doc, &detail),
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
    for object in state.objects.iter().filter(|o| o.space == Some(layout)) {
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
mod tests {
    use super::*;
    use curva_document::drawing::Mark;

    fn lines(page: &Page) -> Vec<&Vec<[f64; 2]>> {
        page.marks
            .iter()
            .filter_map(|m| match m {
                Mark::Line { points, .. } => Some(points),
                Mark::Fill { .. } => None,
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

    /// A dimension in the model, on a detail at 1:50 and at 1:200: its arrowheads have the same size on
    /// paper at both, as the style gives them in paper millimetres.
    #[test]
    fn a_dimension_on_a_detail_keeps_its_paper_size_at_1_50_and_1_200() {
        use curva_document::annotation::{Annotation, Dimension, DimensionKind};
        let arrow_on_paper = |scale: f64| -> f64 {
            let mut doc = Document::default();
            doc.add(Curve::line([-5000.0, 0.0, 0.0], [5000.0, 0.0, 0.0]).unwrap());
            doc.add_annotation(Annotation::Dimension(Dimension {
                kind: DimensionKind::Aligned,
                first: [-5000.0, 0.0, 0.0],
                second: [5000.0, 0.0, 0.0],
                line: [0.0, 1000.0, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                style: doc.current_annotation_style(),
                text: None,
            }));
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
                    frame,
                    projection: "Top".to_owned(),
                    target: [0.0; 3],
                    distance: 1.0,
                    scale: Some(scale),
                    display: "Wireframe".to_owned(),
                    locked: false,
                    hidden_layers: Vec::new(),
                    look: None,
                },
            );
            let page =
                layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
            // The longest span of any arrowhead on the paper, in millimetres.
            page.marks
                .iter()
                .filter_map(|mark| match mark {
                    Mark::Fill { contours, .. } => Some(contours),
                    Mark::Line { .. } => None,
                })
                .flatten()
                .map(|contour| {
                    let mut longest = 0.0_f64;
                    for (i, a) in contour.iter().enumerate() {
                        for b in &contour[i + 1..] {
                            longest = longest.max((a[0] - b[0]).hypot(a[1] - b[1]));
                        }
                    }
                    longest
                })
                .fold(0.0, f64::max)
        };
        let (fifty, two_hundred) = (arrow_on_paper(0.02), arrow_on_paper(0.005));
        assert!(
            fifty > 0.0,
            "the dimension draws an arrowhead on the detail"
        );
        assert!(
            (fifty - two_hundred).abs() < 1e-6,
            "{fifty} mm at 1:50, {two_hundred} mm at 1:200"
        );
    }

    /// A sheet's own text is the same on paper whatever scale a detail on the sheet is drawn at: its size
    /// is its own, not the detail's.
    #[test]
    fn a_sheet_text_keeps_its_size_whatever_scale_a_detail_on_the_sheet_is_drawn_at() {
        use curva_document::annotation::{Annotation, Text, TextAlign};
        let text_at = |scale: f64| -> Vec<Vec<[f64; 2]>> {
            let mut doc = Document::default();
            doc.add(Curve::line([-5000.0, 0.0, 0.0], [5000.0, 0.0, 0.0]).unwrap());
            let paper = curva_document::layouts::paper_size("A4").unwrap();
            let sheet = doc.add_layout("Plan".to_owned(), paper, true);
            doc.set_space(Some(sheet));
            let text = doc.add_annotation(Annotation::Text(Text {
                content: "Sheet".to_owned(),
                origin: [20.0, 20.0, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: 5.0,
                font: None,
                align: TextAlign::Left,
                style: 0,
            }));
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
                    frame,
                    projection: "Top".to_owned(),
                    target: [0.0; 3],
                    distance: 1.0,
                    scale: Some(scale),
                    display: "Wireframe".to_owned(),
                    locked: false,
                    hidden_layers: Vec::new(),
                    look: None,
                },
            );
            let page =
                layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
            // The fills the sheet's text prints: those sourced from the text's own object.
            page.marks
                .iter()
                .filter_map(|mark| match mark {
                    Mark::Fill {
                        source: Some(source),
                        contours,
                        ..
                    } if *source == text => Some(contours.clone()),
                    _ => None,
                })
                .flatten()
                .collect()
        };
        let (fifty, two_hundred) = (text_at(0.02), text_at(0.005));
        assert!(!fifty.is_empty(), "the sheet's text draws its fills");
        assert_eq!(
            fifty, two_hundred,
            "the sheet's text must not follow the detail's scale"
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
        assert!(page.marks.iter().all(|m| matches!(m, Mark::Fill { .. })));
        assert_eq!(page.marks.len(), 2);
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
            denominator: None,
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
            denominator: None,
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
            denominator: None,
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
            denominator: None,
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
            denominator: None,
            project: &scaled,
            frame: Some([[0.0, 0.0], [100.0, 100.0]]),
            cuts: &[],
        };
        assert!(outside.arc_of(Some(&arc), &points).is_none());
        let inside = Placing {
            denominator: None,
            project: &scaled,
            frame: Some([[-10.0, -10.0], [100.0, 100.0]]),
            cuts: &[],
        };
        assert!(inside.arc_of(Some(&arc), &points).is_some());
    }
}
