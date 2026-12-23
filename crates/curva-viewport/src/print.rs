//! Layouts made into pages to print or export (spec `drawing-output.md` §2): the sheet's own
//! objects, and each detail's model drawn through its camera, cut by its clipping planes and
//! clipped to its frame, all as vectors in paper millimetres. A shaded detail prints its exact
//! visible lines (`make2d.md`) and section fills; raster details come later.

use curva_document::clipping::PlaneCut;
use curva_document::cutting::ahead;
use curva_document::drawing::{Colour, Mark, Page, clip_polygon, clip_polyline};
use curva_document::{Document, Layer, Object, Shape, State};
use curva_kernel::{Curve, Point};

use crate::Camera;
use curva_document::fields::FieldContext;

mod detail;
pub use detail::{CutStyle, PlanKeeper, plan_keeper, plan_page};
pub mod plan;
mod raster;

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
    let line = |points: &[Point], marks: &mut Vec<Mark>| {
        for run in placing.line(points) {
            marks.push(Mark::Line {
                points: run,
                closed: false,
                colour,
                width,
                dashes: dashes.clone(),
                source: Some(object.id),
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
                    for kept in kept_runs(points, placing.cuts) {
                        line(&kept, marks);
                    }
                }
            }
            // Dots are drawn on the screen and do not print yet.
            Shape::Annotation(curva_document::annotation::Annotation::Dot(_)) => {}
            Shape::Annotation(annotation) => {
                let shown = crate::shown_annotation(annotation, state, object.space, fields);
                // A model annotation on a page at a scale keeps its paper sizes at that scale; a sheet's takes its own.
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
                        line(&points, marks);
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
                        });
                    }
                }
            }
        }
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
}
