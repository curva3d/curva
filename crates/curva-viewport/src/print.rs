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
mod plan;
mod raster;

pub use raster::{page_pixels, page_png};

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
}

/// The shapes an object prints as: an instance's own shapes, or the object's shape itself.
/// A detail's title: its letters' height, and the gap between the frame and the title, in millimetres.
const CAPTION_HEIGHT_MM: f64 = 3.5;
const CAPTION_GAP_MM: f64 = 2.0;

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
            Shape::Annotation(annotation) => annotation_marks(
                state,
                object.space,
                annotation,
                placing,
                fields,
                Style {
                    colour,
                    width,
                    dashes: dashes.clone(),
                },
                Some(object.id),
                marks,
            ),
        }
    }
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
            size: text.height * length * curva_kernel::em_per_capital(text.font.as_deref()),
            source,
        });
    }
}

/// The marks an annotation prints as through `placing`: its lines in the style's colour, width and
/// dashes, and its letters and arrowheads filled. `source` is the object it came from, if any.
fn annotation_marks(
    state: &State,
    space: Option<u64>,
    annotation: &curva_document::annotation::Annotation,
    placing: &Placing<'_>,
    fields: &FieldContext,
    style: Style,
    source: Option<u64>,
    marks: &mut Vec<Mark>,
) {
    let shown = crate::shown_annotation(annotation, state, space, fields);
    let drawing = curva_document::shape::annotation_drawing(&shown, state, space);
    let drawing = crate::page_hatch::with_dots(&shown, state, space, drawing);
    if let curva_document::annotation::Annotation::Text(text) = &shown {
        text_marks(text, placing, source, marks);
    }
    // Letters and arrowheads print filled; their outlines are not drawn again.
    let filled: Vec<&Curve> = drawing.fills.iter().flatten().collect();
    for curve in drawing.lines.iter().filter(|c| !filled.contains(c)) {
        if let Ok(points) = curve.sample() {
            for run in placing.line(&points) {
                marks.push(Mark::Line {
                    points: run,
                    closed: false,
                    colour: style.colour,
                    width: style.width,
                    dashes: style.dashes.clone(),
                    source,
                });
            }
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
                colour: style.colour,
                source,
            });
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
/// The title under each detail of `layout`, in the gap below its frame, read from its view and its
/// sheet as they are now, so it follows them.
fn captions_of_details(
    doc: &Document,
    layout: u64,
    placing: &Placing<'_>,
    fields: &FieldContext,
    marks: &mut Vec<Mark>,
) {
    let Some(sheet) = doc.layout(layout) else {
        return;
    };
    let to_mm = sheet.unit.millimetres();
    for (detail, [low, _high]) in doc.details_on(layout) {
        let title = doc.detail_title(&detail);
        if title.is_empty() {
            continue;
        }
        let caption =
            curva_document::annotation::Annotation::Text(curva_document::annotation::Text {
                content: title,
                origin: [low[0], low[1] - CAPTION_GAP_MM / to_mm, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: CAPTION_HEIGHT_MM / to_mm,
                font: None,
                align: curva_document::annotation::TextAlign::Left,
                style: 0,
            });
        let style = Style {
            colour: [0.0; 3],
            width: 0.0,
            dashes: Vec::new(),
        };
        annotation_marks(
            doc.state(),
            Some(layout),
            &caption,
            placing,
            fields,
            style,
            None,
            marks,
        );
    }
}

/// views of the model, then its own objects over them; `None` when there is no such layout.
#[must_use]
pub fn layout_drawing(
    doc: &Document,
    layout: u64,
    fields: &FieldContext,
    colour_mode: PrintColour,
) -> Option<LayoutDrawing> {
    let sheet = doc.layout(layout)?;
    let state = doc.state();
    let to_mm = sheet.unit.millimetres();
    let model_mm = state.unit.millimetres();
    let mut marks = Vec::new();
    let mut unhatched = Vec::new();
    for (detail, [low, high]) in doc.details_on(layout) {
        // The layers the detail's view hides are hidden here too.
        let detail = doc.detail_with_view_layers(&detail);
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
            &mut marks,
        ));
    }
    let flat = move |p: Point| Some([p[0] * to_mm, p[1] * to_mm]);
    let placing = Placing {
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
    captions_of_details(doc, layout, &placing, fields, &mut marks);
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
    fn a_detail_prints_its_title_under_its_frame() {
        let mut doc = Document::default();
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
        // The title (1:100) is printed in the gap under the frame's bottom edge at 50 mm, and
        // nothing else is printed below it.
        let below = |points: &[[f64; 2]]| !points.is_empty() && points.iter().all(|p| p[1] < 50.0);
        let under = page
            .marks
            .iter()
            .filter(|mark| match mark {
                Mark::Fill { contours, .. } => contours.iter().all(|c| below(c)),
                Mark::Line { points, .. } => below(points),
                _ => false,
            })
            .count();
        assert!(under > 0, "the title is printed under the frame");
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
    fn a_detail_prints_at_its_scale_in_a_metre_and_an_inch_model() {
        for (unit, half) in [
            (curva_document::Unit::Metres, 5.0),
            (curva_document::Unit::Inches, 5000.0 / 25.4),
        ] {
            let mut doc = Document::default();
            doc.set_unit(unit, false);
            // A model line 10 m long, in the model's own unit.
            doc.add(Curve::line([-half, 0.0, 0.0], [half, 0.0, 0.0]).unwrap());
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
            // At 1:100 the 10 m line is 100 mm on paper in any model unit: the frame's width.
            let found = lines(&page);
            let across = found
                .iter()
                .find(|run| run.len() == 2 && (run[0][1] - 100.0).abs() < 1e-6)
                .unwrap_or_else(|| panic!("the model line across the detail in {unit:?}"));
            let xs = [across[0][0], across[1][0]];
            assert!(
                (xs[0].min(xs[1]) - 50.0).abs() < 1e-6 && (xs[0].max(xs[1]) - 150.0).abs() < 1e-6,
                "{unit:?}: {xs:?}"
            );
        }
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
        assert_eq!(
            page.marks
                .iter()
                .filter(|m| matches!(m, Mark::Fill { .. }))
                .count(),
            2
        );
        assert!(
            page.marks
                .iter()
                .any(|m| matches!(m, Mark::Text { content, .. } if content == "AB")),
            "the text is searchable"
        );
    }
}
