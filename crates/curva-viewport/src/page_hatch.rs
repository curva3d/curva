//! Page hatches (issue curva3d/curva#987): OPO hatch definitions drawn as Curva hatches, on the
//! screen and on the sheet alike. An OPO definition (`opo::hatches` in an object's file, in
//! metres, from the library's `styles/hatches.yaml`, CC0) becomes a Curva pattern in millimetres.
//! Its size on a drawing follows its `scale_mode`: a paper hatch keeps its size on the sheet at
//! any plan scale, a model hatch keeps its real size and so shrinks as the plan's scale grows.
//! A dot, a zero-length dash as in `.pat` files, is drawn as a small disc: a line of no length
//! cannot be made, so `annotation_drawing` would drop it.
//!
//! Scale. A paper hatch is drawn at its own size on a sheet ([`sheet_scale`] 1) and a model hatch
//! at 1 to the plan's denominator N ([`sheet_scale`] 1 / N). A plan that is not on a sheet, a live
//! plan in a model view, has no sheet to read N from: its paper hatches are read at
//! [`MODEL_VIEW_DENOMINATOR`] and its model hatches at real size ([`model_view_scale`]).
//!
//! Start. Every plan hatch starts its pattern at the model origin, on the plan's X and Y. OPO's
//! origins are measured from there too, so two walls of one material draw their lines through
//! their joint without a jump (see `two_walls_of_one_material_meet_their_lines_at_their_joint`).

use curva_document::State;
use curva_document::annotation::{Annotation, Hatch};
use curva_document::hatch::{Pattern, PatternLine};
use curva_document::shape::AnnotationDrawing;
use curva_kernel::Curve;

/// Millimetres in a metre: OPO's files are in metres, Curva's patterns in millimetres.
const MM_PER_M: f64 = 1000.0;

/// The radius of a dot on the sheet, in millimetres (so a dot is 0.2 mm across). A dot is a
/// zero-length dash and has no width of its own, so its size is set here, by display.
pub const DOT_RADIUS_MM: f64 = 0.1;

/// The denominator a live plan in a model view reads its paper hatches at. A model view has no
/// sheet to take a scale from, so the plan is drawn as if on a sheet at 1 to this, and a paper
/// hatch comes out this many times its sheet size in the model. A plan on a sheet uses that
/// sheet's scale instead.
pub const MODEL_VIEW_DENOMINATOR: f64 = 50.0;

/// How an OPO hatch's sizes are read on a drawing (the `scale_mode` of `opo::hatches`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpoScale {
    /// Sizes are on the paper: the hatch keeps its size on the sheet, at any plan scale.
    Paper,
    /// Sizes are real, in the model: the hatch shrinks on the sheet as the plan's scale grows.
    Model,
}

/// One line family of an OPO hatch, in metres as the file has it.
#[derive(Clone, Debug, PartialEq)]
pub struct OpoLine {
    /// Its direction, in degrees from the drawing's X.
    pub angle: f64,
    /// A point the first line passes through.
    pub origin: [f64; 2],
    /// `[along, across]`: how far each next line's dashes move along, and how far apart the
    /// lines are.
    pub offset: [f64; 2],
    /// Signed dash lengths: pen down when positive, a gap when negative, a dot when zero.
    pub dashes: Vec<f64>,
}

/// An OPO hatch definition: line families read at a scale, or a solid colour.
#[derive(Clone, Debug, PartialEq)]
pub enum OpoHatch {
    /// Line families, read at `scale`.
    Lines {
        /// How the sizes are read on a drawing.
        scale: OpoScale,
        /// The families, each a set of parallel lines.
        lines: Vec<OpoLine>,
    },
    /// A solid fill.
    Solid {
        /// The colour, as `#rrggbb`.
        colour: String,
    },
}

/// A colour from `#rrggbb`, each channel from 0 to 1; `None` for any other text.
#[must_use]
pub fn colour_of(hex: &str) -> Option<[f32; 3]> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?].map(|v| f32::from(v) / 255.0))
}

/// The Curva pattern of an OPO hatch, in millimetres, under `name`. A solid hatch makes a solid
/// pattern, which has no lines.
#[must_use]
pub fn pattern_of(name: &str, hatch: &OpoHatch) -> Pattern {
    let lines = match hatch {
        OpoHatch::Lines { lines, .. } => lines
            .iter()
            .map(|line| PatternLine {
                angle: line.angle,
                origin: line.origin.map(|v| v * MM_PER_M),
                shift: line.offset[0] * MM_PER_M,
                spacing: line.offset[1] * MM_PER_M,
                dashes: line.dashes.iter().map(|d| d * MM_PER_M).collect(),
            })
            .collect(),
        OpoHatch::Solid { .. } => Vec::new(),
    };
    Pattern {
        name: name.to_owned(),
        description: String::new(),
        lines,
    }
}

/// The scale a hatch takes on a sheet (its `scale`) for an OPO hatch read at `scale` on a plan
/// at 1 to `denominator`. A paper hatch is at its own size; a model hatch is real size, so its
/// millimetres on the sheet are divided by the denominator. `None` when the denominator is not
/// a positive number.
#[must_use]
pub fn sheet_scale(scale: OpoScale, denominator: f64) -> Option<f64> {
    match scale {
        OpoScale::Paper => Some(1.0),
        OpoScale::Model if denominator.is_finite() && denominator > 0.0 => Some(1.0 / denominator),
        OpoScale::Model => None,
    }
}

/// The scale a hatch takes in a model view, where there is no sheet for [`sheet_scale`] to read.
/// A paper hatch is drawn as on a sheet at [`MODEL_VIEW_DENOMINATOR`], so its lines are that many
/// times their sheet size in the model: 2.8 mm on paper is 140 mm in the model at 1:50. A model
/// hatch is real size, so its scale is 1.
#[must_use]
pub fn model_view_scale(scale: OpoScale) -> f64 {
    match scale {
        OpoScale::Paper => MODEL_VIEW_DENOMINATOR,
        OpoScale::Model => 1.0,
    }
}

/// Where a plan page's lengths are measured, which decides how its hatches are scaled: on paper (a
/// sheet page, in paper millimetres) or in the model (a live plan in a model view, in model units).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageSpace {
    /// Page coordinates are paper millimetres; hatches follow [`sheet_scale`].
    Sheet,
    /// Page coordinates are the model's own; hatches follow [`model_view_scale`]: a paper hatch at
    /// [`MODEL_VIEW_DENOMINATOR`] times its sheet size, a model hatch at real size.
    Model,
}

/// The scale a hatch takes on a plan page in `space` for an OPO hatch read at `scale` on a plan at
/// 1 to `denominator`: [`sheet_scale`] on a sheet, [`model_view_scale`] in the model. `None` when a
/// sheet scale is asked for at a denominator that is not a positive number.
#[must_use]
pub fn page_scale(space: PageSpace, scale: OpoScale, denominator: f64) -> Option<f64> {
    match space {
        PageSpace::Sheet => sheet_scale(scale, denominator),
        PageSpace::Model => Some(model_view_scale(scale)),
    }
}

/// How a plan page scales its hatches: where its lengths are measured (`space`) and the plan's
/// scale, as 1 to `denominator`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HatchScale {
    /// Where the page's lengths are measured.
    pub space: PageSpace,
    /// The plan's scale, as 1 to this.
    pub denominator: f64,
}

impl HatchScale {
    /// The scale for an OPO hatch read at `scale`: [`page_scale`] with this page's space and
    /// denominator.
    #[must_use]
    pub fn factor(self, scale: OpoScale) -> Option<f64> {
        page_scale(self.space, scale, self.denominator)
    }
}

/// The annotation's drawing with the dots of its hatch added as small filled discs.
/// `annotation_drawing` leaves dots out, so this adds them: the screen and the sheet both draw
/// the drawing this returns, and so the same dots.
#[must_use]
pub fn with_dots(
    annotation: &Annotation,
    state: &State,
    space: Option<u64>,
    mut drawing: AnnotationDrawing,
) -> AnnotationDrawing {
    let Annotation::Hatch(hatch) = annotation else {
        return drawing;
    };
    let pattern = state
        .patterns()
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(&hatch.pattern));
    let Some(pattern) = pattern.filter(has_dots) else {
        return drawing;
    };
    let millimetres = millimetres_in(state, space);
    drawing
        .fills
        .extend(dot_discs(hatch, &pattern, millimetres));
    drawing
}

/// Whether a pattern has dots: a zero-length dash in one of its families.
fn has_dots(pattern: &Pattern) -> bool {
    pattern.lines.iter().any(|line| line.dashes.contains(&0.0))
}

/// Millimetres in the unit of the drawing `space` is in: its sheet's unit on a layout, the
/// model's otherwise.
fn millimetres_in(state: &State, space: Option<u64>) -> f64 {
    space
        .and_then(|id| state.layouts.iter().find(|l| l.id == id))
        .map_or_else(|| state.unit.millimetres(), |l| l.unit.millimetres())
}

/// The dots of a hatch's pattern on its loops, each a disc of `DOT_RADIUS_MM` at the hatch's
/// scale, in the hatch's plane.
fn dot_discs(hatch: &Hatch, pattern: &Pattern, millimetres: f64) -> Vec<Vec<Curve>> {
    let radius = DOT_RADIUS_MM * hatch.scale / millimetres;
    hatch
        .pieces(pattern, 1.0 / millimetres)
        .into_iter()
        .filter(|(a, b)| a == b)
        .filter_map(|(centre, _)| Curve::circle_on(centre, radius, hatch.x, hatch.y).ok())
        .map(|disc| vec![disc])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::{PrintColour, layout_page};
    use curva_document::Document;
    use curva_document::drawing::Mark;
    use curva_document::fields::FieldContext;

    /// The OPO definitions of the library's `styles/hatches.yaml`, in metres as the file has them.
    fn block() -> OpoHatch {
        OpoHatch::Lines {
            scale: OpoScale::Paper,
            lines: vec![
                OpoLine {
                    angle: 45.0,
                    origin: [0.0, 0.0],
                    offset: [0.0, 0.0028],
                    dashes: vec![],
                },
                OpoLine {
                    angle: 135.0,
                    origin: [0.0, 0.0],
                    offset: [0.0, 0.0028],
                    dashes: vec![],
                },
            ],
        }
    }

    fn plaster() -> OpoHatch {
        OpoHatch::Lines {
            scale: OpoScale::Paper,
            lines: vec![OpoLine {
                angle: 0.0,
                origin: [0.0, 0.0],
                offset: [0.0006, 0.0009],
                dashes: vec![0.0, -0.0013],
            }],
        }
    }

    fn insulation_soft() -> OpoHatch {
        OpoHatch::Lines {
            scale: OpoScale::Paper,
            lines: vec![
                OpoLine {
                    angle: 51.34019174590991,
                    origin: [0.0, 0.0],
                    offset: [0.001952172, 0.001561738],
                    dashes: vec![0.003201562, -0.003201562],
                },
                OpoLine {
                    angle: -51.34019174590991,
                    origin: [0.002, 0.0025],
                    offset: [-0.001952172, 0.001561738],
                    dashes: vec![0.003201562, -0.003201562],
                },
            ],
        }
    }

    fn solid_light() -> OpoHatch {
        OpoHatch::Solid {
            colour: "#d4d4d4".to_owned(),
        }
    }

    /// A real-size model hatch: courses 75 mm high, a 225 mm module (`brick_stretcher_elevation`).
    fn brick_elevation() -> OpoHatch {
        OpoHatch::Lines {
            scale: OpoScale::Model,
            lines: vec![
                OpoLine {
                    angle: 0.0,
                    origin: [0.0, 0.0],
                    offset: [0.0, 0.075],
                    dashes: vec![],
                },
                OpoLine {
                    angle: 90.0,
                    origin: [0.0, 0.0],
                    offset: [0.075, -0.1125],
                    dashes: vec![0.075, -0.075],
                },
            ],
        }
    }

    /// Whether two numbers agree to a millionth: enough for metres turned into millimetres.
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    /// A sheet with one hatch of `pattern` over a rectangle 40 by 30 mm, at `scale`: the
    /// document, the sheet, the hatch's id and the hatch as added.
    fn sheet_with_hatch(pattern: &OpoHatch, name: &str, scale: f64) -> (Document, u64, u64, Hatch) {
        let mut doc = Document::default();
        let paper = curva_document::layouts::paper_size("A4").expect("A4 is a paper size");
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.add_hatch_pattern(pattern_of(name, pattern));
        doc.set_space(Some(sheet));
        let corners = vec![
            [10.0, 10.0, 0.0],
            [50.0, 10.0, 0.0],
            [50.0, 40.0, 0.0],
            [10.0, 40.0, 0.0],
        ];
        let hatch = Hatch {
            loops: vec![Curve::polyline(corners, true).expect("a rectangle")],
            pattern: name.to_owned(),
            scale,
            rotation: 0.0,
            base: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        };
        let id = doc.add_annotation(Annotation::Hatch(hatch.clone()));
        (doc, sheet, id, hatch)
    }

    /// The marks of the sheet's page, as the print and the PDF writers get them.
    fn page_marks(doc: &Document, sheet: u64) -> Vec<Mark> {
        layout_page(doc, sheet, &FieldContext::default(), PrintColour::Display)
            .expect("the sheet exists")
            .marks
    }

    /// The length of a line mark, from its first point to its last.
    fn length_of(points: &[[f64; 2]]) -> Option<f64> {
        let (a, b) = (points.first()?, points.last()?);
        Some((b[0] - a[0]).hypot(b[1] - a[1]))
    }

    /// A closed rectangle in the plane, from the corner `(x0, y0)` to the corner `(x1, y1)`.
    fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Curve {
        let corners = vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]];
        Curve::polyline(corners, true).expect("a rectangle")
    }

    /// The points of each line mark on a page, in order.
    fn line_points(marks: &[Mark]) -> Vec<Vec<[f64; 2]>> {
        curva_document::drawing::with_strokes(marks)
            .into_iter()
            .filter_map(|mark| match mark {
                Mark::Line { points, .. } => Some(points),
                Mark::Fill { .. } | Mark::Hatch { .. } => None,
                Mark::Text { .. } => None,
            })
            .collect()
    }

    /// The smallest gap between neighbouring lines of the family at `degrees`, measured across
    /// them: each line's offset is its distance from the origin along the family's normal. Lines
    /// of other directions are left out.
    fn spacing_across(lines: &[Vec<[f64; 2]>], degrees: f64) -> f64 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut offsets: Vec<f64> = lines
            .iter()
            .filter_map(|points| {
                let (a, b) = (points.first()?, points.last()?);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let length = dx.hypot(dy);
                // In the family when its direction is the family's: a zero cross product.
                if length < 1e-9 || (dx * sin - dy * cos).abs() > 1e-6 * length {
                    return None;
                }
                Some(-a[0] * sin + a[1] * cos)
            })
            .collect();
        offsets.sort_by(f64::total_cmp);
        offsets.dedup_by(|a, b| near(*a, *b));
        offsets
            .windows(2)
            .map(|w| w[1] - w[0])
            .fold(f64::MAX, f64::min)
    }

    /// A plan hatch of one wall, from `x0` to `x1` between y 10 and 40 in model millimetres, with
    /// its pattern from the model origin, as every plan hatch starts.
    fn wall_hatch(x0: f64, x1: f64) -> Hatch {
        Hatch {
            loops: vec![rectangle(x0, 10.0, x1, 40.0)],
            pattern: "OPO block".to_owned(),
            scale: 1.0,
            rotation: 0.0,
            base: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        }
    }

    #[test]
    fn the_block_hatch_is_two_crossed_families_2_8_millimetres_apart() {
        let pattern = pattern_of("OPO block", &block());
        let angles: Vec<f64> = pattern.lines.iter().map(|l| l.angle).collect();
        assert_eq!(angles, [45.0, 135.0]);
        for line in &pattern.lines {
            assert!(near(line.spacing, 2.8), "{} against 2.8", line.spacing);
            assert!(near(line.shift, 0.0), "{} against 0", line.shift);
            assert!(line.dashes.is_empty());
        }
    }

    #[test]
    fn the_plaster_hatch_is_a_row_of_dots_0_9_millimetres_apart() {
        let pattern = pattern_of("OPO plaster", &plaster());
        let line = &pattern.lines[0];
        assert!(near(line.spacing, 0.9) && near(line.shift, 0.6));
        // A dot (a dash of zero), then a gap of 1.3 mm.
        assert_eq!(line.dashes.len(), 2);
        assert!(near(line.dashes[0], 0.0) && near(line.dashes[1], -1.3));
        assert!(has_dots(&pattern));
    }

    #[test]
    fn the_insulation_hatch_is_dashes_on_two_families_at_plus_and_minus_51_degrees() {
        let pattern = pattern_of("OPO insulation_soft", &insulation_soft());
        assert_eq!(pattern.lines.len(), 2);
        assert!(near(pattern.lines[0].dashes[0], 3.201562));
        assert!(near(pattern.lines[0].dashes[1], -3.201562));
        assert!(near(pattern.lines[1].origin[0], 2.0) && near(pattern.lines[1].origin[1], 2.5));
        assert!(!has_dots(&pattern));
    }

    #[test]
    fn the_solid_light_hatch_is_a_solid_pattern_and_its_colour_is_read_as_hex() {
        assert!(pattern_of("OPO solid_light", &solid_light()).is_solid());
        let [r, g, b] = colour_of("#d4d4d4").expect("a colour");
        for channel in [r, g, b] {
            assert!(near(f64::from(channel), 212.0 / 255.0), "{channel}");
        }
        assert_eq!(colour_of("d4d4d4"), None);
        assert_eq!(colour_of("#d4d4"), None);
        assert_eq!(colour_of("#zzzzzz"), None);
    }

    #[test]
    fn a_paper_hatch_keeps_its_size_on_the_sheet_at_any_plan_scale() {
        assert_eq!(sheet_scale(OpoScale::Paper, 50.0), Some(1.0));
        assert_eq!(sheet_scale(OpoScale::Paper, 100.0), Some(1.0));
    }

    #[test]
    fn a_model_hatch_keeps_its_real_size_so_it_shrinks_as_the_plan_scale_grows() {
        assert_eq!(sheet_scale(OpoScale::Model, 50.0), Some(0.02));
        assert_eq!(sheet_scale(OpoScale::Model, 100.0), Some(0.01));
        assert_eq!(sheet_scale(OpoScale::Model, 0.0), None);
    }

    #[test]
    fn a_model_page_scales_paper_hatches_at_1_to_50_and_keeps_model_hatches_at_real_size() {
        let model = HatchScale {
            space: PageSpace::Model,
            denominator: MODEL_VIEW_DENOMINATOR,
        };
        assert_eq!(model.factor(OpoScale::Paper), Some(50.0));
        assert_eq!(model.factor(OpoScale::Model), Some(1.0));
        let sheet = HatchScale {
            space: PageSpace::Sheet,
            denominator: 100.0,
        };
        assert_eq!(sheet.factor(OpoScale::Paper), Some(1.0));
        assert_eq!(sheet.factor(OpoScale::Model), Some(0.01));
        let bad = HatchScale {
            space: PageSpace::Sheet,
            denominator: 0.0,
        };
        assert_eq!(bad.factor(OpoScale::Model), None);
    }

    #[test]
    fn a_block_hatch_on_a_sheet_prints_its_crossed_lines_inside_its_outline() {
        let (doc, sheet, _, _) = sheet_with_hatch(&block(), "OPO block", 1.0);
        let lines: Vec<Vec<[f64; 2]>> =
            curva_document::drawing::with_strokes(&page_marks(&doc, sheet))
                .into_iter()
                .filter_map(|m| match m {
                    Mark::Line { points, .. } => Some(points),
                    Mark::Fill { .. } | Mark::Hatch { .. } => None,
                    Mark::Text { .. } => None,
                })
                .collect();
        // Two families of about 17 lines each across a 40 by 30 mm outline.
        assert!((30..=40).contains(&lines.len()), "{} lines", lines.len());
        for point in lines.iter().flatten() {
            assert!((10.0 - 1e-6..=50.0 + 1e-6).contains(&point[0]));
            assert!((10.0 - 1e-6..=40.0 + 1e-6).contains(&point[1]));
        }
    }

    #[test]
    fn an_insulation_hatch_on_a_sheet_prints_dashes_of_3_2_millimetres() {
        let (doc, sheet, _, _) = sheet_with_hatch(&insulation_soft(), "OPO insulation_soft", 1.0);
        let lengths: Vec<f64> = curva_document::drawing::with_strokes(&page_marks(&doc, sheet))
            .into_iter()
            .filter_map(|m| match m {
                Mark::Line { points, .. } => length_of(&points),
                Mark::Fill { .. } | Mark::Hatch { .. } => None,
                Mark::Text { .. } => None,
            })
            .collect();
        assert!(!lengths.is_empty());
        assert!(lengths.iter().all(|l| *l <= 3.201562 + 1e-6), "{lengths:?}");
        assert!(lengths.iter().any(|l| near(*l, 3.201562)), "no full dash");
    }

    #[test]
    fn a_plaster_hatch_on_a_sheet_prints_one_small_fill_per_dot_and_no_pattern_lines() {
        let (doc, sheet, _, hatch) = sheet_with_hatch(&plaster(), "OPO plaster", 1.0);
        let dots = hatch
            .pieces(&pattern_of("OPO plaster", &plaster()), 1.0)
            .iter()
            .filter(|(a, b)| a == b)
            .count();
        assert!(dots > 900, "{dots} dots on a 40 by 30 mm outline");
        let marks = page_marks(&doc, sheet);
        let fills = marks
            .iter()
            .filter(|m| matches!(m, Mark::Fill { .. }))
            .count();
        let lines = marks
            .iter()
            .filter(|m| matches!(m, Mark::Line { .. }))
            .count();
        assert_eq!(fills, dots);
        // The hatch's outline is a line of its own, as every hatch's is: no dot adds one.
        assert_eq!(lines, 1);
    }

    #[test]
    fn a_solid_light_hatch_on_a_sheet_prints_one_fill_in_its_colour() {
        let (mut doc, sheet, id, _) = sheet_with_hatch(&solid_light(), "OPO solid_light", 1.0);
        doc.set_colour(&[id], colour_of("#d4d4d4"));
        let colours: Vec<[f32; 3]> = page_marks(&doc, sheet)
            .into_iter()
            .filter_map(|m| match m {
                Mark::Fill { colour, .. } => Some(colour),
                Mark::Line { .. } | Mark::Hatch { .. } => None,
                Mark::Text { .. } => None,
            })
            .collect();
        assert_eq!(colours.len(), 1);
        assert!(near(f64::from(colours[0][0]), 212.0 / 255.0));
    }

    #[test]
    fn a_paper_hatch_prints_the_same_marks_at_every_plan_scale() {
        let at = |denominator: f64| {
            let scale = sheet_scale(OpoScale::Paper, denominator).expect("a scale");
            let (doc, sheet, _, _) = sheet_with_hatch(&block(), "OPO block", scale);
            page_marks(&doc, sheet)
        };
        assert_eq!(at(50.0), at(100.0));
    }

    #[test]
    fn a_model_hatch_prints_its_courses_at_real_size_on_the_sheet() {
        // Courses are 75 mm high: 1.5 mm apart on a 1 to 50 sheet, 0.75 mm on a 1 to 100 sheet.
        let course_gap = |denominator: f64| {
            let scale = sheet_scale(OpoScale::Model, denominator).expect("a scale");
            let (doc, sheet, _, _) = sheet_with_hatch(&brick_elevation(), "OPO brick", scale);
            let mut heights: Vec<f64> = page_marks(&doc, sheet)
                .into_iter()
                .filter_map(|m| match m {
                    Mark::Line { points, .. }
                        if points.iter().all(|p| near(p[1], points[0][1])) =>
                    {
                        Some(points[0][1])
                    }
                    _ => None,
                })
                .collect();
            heights.sort_by(f64::total_cmp);
            heights.dedup_by(|a, b| near(*a, *b));
            heights
                .windows(2)
                .map(|w| w[1] - w[0])
                .fold(f64::MAX, f64::min)
        };
        assert!(near(course_gap(50.0), 1.5), "{}", course_gap(50.0));
        assert!(near(course_gap(100.0), 0.75), "{}", course_gap(100.0));
    }

    #[test]
    fn the_screen_and_the_sheet_draw_the_same_dots() {
        let (doc, sheet, _, hatch) = sheet_with_hatch(&plaster(), "OPO plaster", 1.0);
        let annotation = Annotation::Hatch(hatch);
        let drawing =
            curva_document::shape::annotation_drawing(&annotation, doc.state(), Some(sheet));
        let screen = with_dots(&annotation, doc.state(), Some(sheet), drawing);
        let sheet_fills = page_marks(&doc, sheet)
            .iter()
            .filter(|m| matches!(m, Mark::Fill { .. }))
            .count();
        assert!(!screen.fills.is_empty());
        assert_eq!(screen.fills.len(), sheet_fills);
    }

    #[test]
    fn the_screen_and_the_sheet_draw_the_same_lines_in_the_same_places() {
        let (doc, sheet, _, hatch) = sheet_with_hatch(&block(), "OPO block", 1.0);
        let annotation = Annotation::Hatch(hatch);
        let screen: Vec<Vec<[f64; 2]>> =
            curva_document::shape::annotation_drawing(&annotation, doc.state(), Some(sheet))
                .lines
                .iter()
                .map(|curve| {
                    let points = curve.sample().expect("a line samples");
                    points.iter().map(|p| [p[0], p[1]]).collect()
                })
                .collect();
        let on_sheet = line_points(&page_marks(&doc, sheet));
        assert!(!screen.is_empty());
        assert_eq!(on_sheet, screen);
    }

    #[test]
    fn a_paper_hatch_is_2_8_millimetres_apart_on_a_sheet_at_1_to_50_and_at_1_to_100() {
        for denominator in [50.0, 100.0] {
            let scale = sheet_scale(OpoScale::Paper, denominator).expect("a scale");
            let (doc, sheet, _, _) = sheet_with_hatch(&block(), "OPO block", scale);
            let lines = line_points(&page_marks(&doc, sheet));
            for degrees in [45.0, 135.0] {
                let gap = spacing_across(&lines, degrees);
                assert!(
                    near(gap, 2.8),
                    "1:{denominator} at {degrees} degrees: {gap}"
                );
            }
        }
    }

    #[test]
    fn a_model_hatch_is_half_as_far_apart_at_1_to_100_as_at_1_to_50() {
        let gap = |denominator: f64| {
            let scale = sheet_scale(OpoScale::Model, denominator).expect("a scale");
            let (doc, sheet, _, _) = sheet_with_hatch(&brick_elevation(), "OPO brick", scale);
            spacing_across(&line_points(&page_marks(&doc, sheet)), 0.0)
        };
        assert!(near(gap(50.0), 1.5), "{}", gap(50.0));
        assert!(near(gap(100.0), 0.75), "{}", gap(100.0));
    }

    #[test]
    fn a_plan_in_a_model_view_reads_paper_hatches_at_1_to_50_and_model_hatches_at_real_size() {
        // Model units are millimetres here, so a pattern's millimetres are the model's own.
        let draw = |definition: &OpoHatch, scale: f64| -> Vec<Vec<[f64; 2]>> {
            let hatch = Hatch {
                loops: vec![rectangle(0.0, 0.0, 1000.0, 1000.0)],
                pattern: "OPO".to_owned(),
                scale,
                rotation: 0.0,
                base: [0.0; 3],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
            };
            hatch
                .pieces(&pattern_of("OPO", definition), 1.0)
                .iter()
                .map(|(a, b)| vec![[a[0], a[1]], [b[0], b[1]]])
                .collect()
        };
        let paper = draw(&block(), model_view_scale(OpoScale::Paper));
        let gap = spacing_across(&paper, 45.0);
        assert!(near(gap, 140.0), "{gap}");
        let model = draw(&brick_elevation(), model_view_scale(OpoScale::Model));
        let gap = spacing_across(&model, 0.0);
        assert!(near(gap, 75.0), "{gap}");
    }

    #[test]
    fn two_walls_of_one_material_meet_their_lines_at_their_joint() {
        let pattern = pattern_of("OPO block", &block());
        // The y of every line end on the joint at x = 50, in order.
        let at_joint = |hatch: &Hatch| {
            let mut ys: Vec<f64> = hatch
                .pieces(&pattern, 1.0)
                .iter()
                .flat_map(|(a, b)| [*a, *b])
                .filter(|p| near(p[0], 50.0))
                .map(|p| p[1])
                .collect();
            ys.sort_by(f64::total_cmp);
            ys
        };
        let left = at_joint(&wall_hatch(10.0, 50.0));
        let right = at_joint(&wall_hatch(50.0, 90.0));
        assert!(!left.is_empty(), "no line reaches the joint");
        assert_eq!(left.len(), right.len());
        for (a, b) in left.iter().zip(&right) {
            assert!(near(*a, *b), "{a} on the left against {b} on the right");
        }
    }
}
