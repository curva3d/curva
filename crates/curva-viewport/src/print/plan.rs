//! The plan data of an OPO object's built copy as a detail prints it (#987). On a plan (a detail
//! cut by level planes only) the copy's solids print as its plan says, and the plan prints its own
//! marks: each region in its material, a solid fill in its colour or a hatch of lines at the
//! sheet's scale, and the lines it adds (a jamb, a swing, the outline of each region), each once.
//! Plan data is read at medium detail, the only level the builder makes yet.

use super::{Placing, PrintColour, Style};
use crate::page_hatch::{HatchScale, OpoHatch, OpoLine, OpoScale, colour_of, pattern_of};
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::blocks::shape_placed;
use curva_document::clipping::PlaneCut;
use curva_document::drawing::Mark;
use curva_document::plan::{
    HatchDef, HatchSpec, Level, LineFamily, PlanData, PlanHatch, ScaleMode, shown_on_plan,
};
use curva_document::shape_store::{Box2, Footprint, ShapeKeeper, Viewpoint};
use curva_document::{Object, Shape, State};
use curva_kernel::{Curve, Point};

/// A plane's kept side is level when its first two components are within this of zero.
const LEVEL_TOLERANCE: f64 = 1e-9;

/// What a plan at medium detail does with a part of a category (OPO proposal 0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Drawn from the part's solid: its cut prints, and the solid hides what is behind it.
    Show,
    /// Left out of the plan: the solid neither prints nor hides what is behind it.
    Hide,
    /// Left out of the solid's cut, and drawn in its place by the copy's own overlay (a door leaf
    /// drawn open). Shown when the copy has no overlay to draw.
    Symbol,
}

/// The default table of OPO proposal 0005 (`proposals/0005-lod-part-categories.md`, the second
/// table), plan column at medium detail. Membrane, trim, lintel and hardware are hidden; leaf and
/// sash are symbols. Every other category is shown, and so is one the table does not name.
#[must_use]
pub fn medium_plan(category: &str) -> Shown {
    match category {
        "membrane" | "trim" | "lintel" | "hardware" => Shown::Hide,
        "leaf" | "sash" => Shown::Symbol,
        _ => Shown::Show,
    }
}

/// A copy's plan at medium detail, placed where the copy's shapes are: the plan and the shapes are
/// both in the copy's own frame, and the instance that draws the copy places them alike.
/// What a plan line is, for the weight and dash it is drawn with, on the screen and on paper alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// A cut, or a line of the object at its cut: full weight.
    Cut,
    /// Seen below the cut and not cut, such as a line of a piece of furniture: thinner.
    Below,
    /// Above the cut, such as a stair's treads: dashed.
    Above,
}

/// One object's plan, placed: its lines by kind, its cut outlines and its regions.
#[derive(Clone, Debug)]
pub struct Placed {
    /// The plan's own lines, each once: its curves.
    pub lines: Vec<Curve>,
    /// The plan's lines seen below the cut (`LineKind::Below`), each once.
    pub below: Vec<Curve>,
    /// The plan's lines above the cut (`LineKind::Above`), each once.
    pub above: Vec<Curve>,
    /// Whether its own `plan_visibility` fixes how its lines above the cut draw, or the style does.
    pub above_choice: parts::AboveChoice,
    /// The outlines of its regions, each once, with the parts that lie inside another region of their
    /// material left out (so joined regions read as one area, with no line through their joint).
    /// Drawn as cut outlines, heavier than `lines`.
    pub cut_outlines: Vec<Curve>,
    /// Its hatched regions, with their outlines placed.
    pub regions: Vec<PlanHatch>,
    /// Its text, placed; each one's height is its height on paper, in millimetres.
    pub texts: Vec<PlacedText>,
}

/// One placed piece of a plan's text.
#[derive(Clone, Debug)]
pub struct PlacedText {
    /// The text, its height the height on paper, in millimetres.
    pub text: Text,
    /// The length it must fit in to be drawn, in the model's unit (`None` to draw it always).
    pub room: Option<f64>,
}

/// The height a plan text takes in the model, in the model's units, so that it is `paper_mm` tall
/// on the sheet at a plan whose denominator is `denominator` (1 to `denominator`); `unit_mm` is
/// how many millimetres a model unit is.
#[must_use]
pub fn text_model_height(paper_mm: f64, denominator: f64, unit_mm: f64) -> f64 {
    paper_mm * denominator / unit_mm
}

/// The text as a plan at `denominator` draws it: the same text, its height in the model's units.
#[must_use]
pub fn text_at_scale(text: &Text, denominator: f64, unit_mm: f64) -> Text {
    Text {
        height: text_model_height(text.height, denominator, unit_mm),
        ..text.clone()
    }
}

mod fingerprint;
mod keep;
mod outlines;
mod parts;
mod phases;

use fingerprint::*;
use keep::*;
use outlines::*;
use parts::*;
use phases::*;

pub use keep::placed_sheet_kept;
pub use parts::{AboveChoice, Band, band_of, placed, placed_sheet, placed_sheet_cut, shown_level};
pub use phases::{record_phases, take_phases};

/// The plan data of an object's built copy, if it has any.
fn of<'a>(state: &'a State, object: &Object) -> Option<&'a PlanData> {
    let definition = object.shape.as_instance()?.definition;
    state
        .blocks
        .iter()
        .find(|block| block.id == definition)?
        .plan
        .as_ref()
}

/// Whether every plane that cuts a detail is level, so that the detail is a plan and its regions
/// lie on the cut. A detail with no plane is not a plan.
#[must_use]
pub fn is_plan(cuts: &[PlaneCut]) -> bool {
    !cuts.is_empty()
        && cuts
            .iter()
            .all(|cut| cut.keep[0].abs() < LEVEL_TOLERANCE && cut.keep[1].abs() < LEVEL_TOLERANCE)
}

/// How a medium-detail plan treats the solids of an object's built copy, by their index among the
/// copy's shapes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SolidPlan {
    /// The solids whose cut prints: their part is shown.
    pub drawn: Vec<usize>,
    /// The solids the plan leaves out: hidden parts, and symbols the copy draws in their place.
    /// They print nothing and hide nothing. A solid no part names is in neither list: it hides
    /// what is behind it and prints nothing (a door's frame, which its jambs draw; a wall's layers,
    /// which their regions draw).
    pub left_out: Vec<usize>,
}

/// The medium-detail solid plan of an object's built copy. `None` for an object with no plan at
/// that level, whose solids are cut as they are.
#[must_use]
pub fn solid_plan(state: &State, object: &Object) -> Option<SolidPlan> {
    let plan = of(state, object)?.at(Level::Medium).ok()?;
    if plan.hatches.is_empty() && plan.curves.is_empty() && plan.parts.is_empty() {
        return None;
    }
    // A symbol is left out only where the copy draws something in its place.
    let overlay = !plan.hatches.is_empty() || !plan.curves.is_empty();
    let mut solids = SolidPlan::default();
    for part in &plan.parts {
        match medium_plan(&part.category) {
            Shown::Show => solids.drawn.push(part.shape),
            Shown::Hide => solids.left_out.push(part.shape),
            Shown::Symbol if overlay => solids.left_out.push(part.shape),
            Shown::Symbol => solids.drawn.push(part.shape),
        }
    }
    Some(solids)
}

/// Adds the materials of a plan's regions that have no hatch definition to `names`, each once. Such
/// a region has no fill, only its outline (see `region_marks`), so the drawing names the material.
pub(super) fn unhatched(regions: &[PlanHatch], names: &mut Vec<String>) {
    for region in regions {
        let material = &region.hatch.material;
        if region.hatch.spec.is_none() && !region.loops.is_empty() && !names.contains(material) {
            names.push(material.clone());
        }
    }
}

/// Appends the marks of a plan's regions on a page whose hatches follow `hatches`: a solid fill in
/// its colour, or a hatch of lines in its pattern, starting at the model's origin, scaled by
/// [`HatchScale::factor`]. A region whose material the object does not define has no fill, and its
/// outline is still drawn as a line.
pub(super) fn region_marks(
    regions: &[PlanHatch],
    placing: &Placing<'_>,
    hatches: HatchScale,
    colour_mode: PrintColour,
    style: &Style,
    source: u64,
    marks: &mut Vec<Mark>,
) {
    for region in regions {
        let rings: Vec<Vec<[f64; 2]>> = region
            .loops
            .iter()
            .filter_map(|outline| outline.sample().ok())
            .filter_map(|points| placing.outline(&points))
            .collect();
        if rings.is_empty() {
            continue;
        }
        match &region.hatch.spec {
            Some(HatchSpec::Solid { colour }) => {
                if let Some(fill) = colour_of(colour) {
                    marks.push(Mark::Fill {
                        contours: rings,
                        colour: colour_mode.ink(fill),
                        source: Some(source),
                    });
                }
            }
            Some(HatchSpec::Lines { scale, families }) => {
                let scale = opo_scale(*scale);
                let Some(factor) = hatches.factor(scale) else {
                    continue;
                };
                let Some(start) = (placing.project)([0.0; 3]) else {
                    continue;
                };
                let hatch = OpoHatch::Lines {
                    scale,
                    lines: families.iter().map(opo_line).collect(),
                };
                let pattern = pattern_of(&region.hatch.material, &hatch);
                marks.push(Mark::Hatch {
                    rings,
                    pattern,
                    scale: factor,
                    base: start,
                    colour: style.colour,
                    width: super::paper_weights::HATCH_MM,
                    source: Some(source),
                });
            }
            None => {}
        }
    }
}

/// How an OPO hatch's sizes are read on a drawing, as the plan gives them.
fn opo_scale(scale: ScaleMode) -> OpoScale {
    match scale {
        ScaleMode::Paper => OpoScale::Paper,
        ScaleMode::Model => OpoScale::Model,
    }
}

/// One family of an OPO hatch: the plan gives its angle in radians, the hatch takes degrees.
fn opo_line(family: &LineFamily) -> OpoLine {
    OpoLine {
        angle: family.angle.to_degrees(),
        origin: family.origin,
        offset: family.offset,
        dashes: family.dashes.clone(),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod joins {
    use super::*;

    fn square(x0: f64) -> Vec<Point> {
        vec![
            [x0, 0.0, 0.0],
            [x0 + 1.0, 0.0, 0.0],
            [x0 + 1.0, 1.0, 0.0],
            [x0, 1.0, 0.0],
        ]
    }

    fn edges(regions: &[(&str, Vec<Point>)]) -> EdgeIndex {
        let mut out = Vec::new();
        for (index, (material, points)) in regions.iter().enumerate() {
            for (a, b) in edges_of(points) {
                out.push(OutlineEdge {
                    region: index,
                    material: (*material).to_owned(),
                    a,
                    b,
                });
            }
        }
        EdgeIndex::new(out)
    }

    fn has_piece(runs: &[Vec<Point>], from: Point, to: Point) -> bool {
        runs.iter()
            .any(|run| run.windows(2).any(|w| w[0] == from && w[1] == to))
    }

    #[test]
    fn a_shared_edge_of_one_material_is_left_out_of_both_outlines() {
        let (a, b) = (square(0.0), square(1.0));
        let all = edges(&[("brick", a.clone()), ("brick", b.clone())]);
        // The right side of the first square, from (1,0) to (1,1), is the second square's left.
        let runs = open_runs(&a, 0, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let runs = open_runs(&b, 1, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]));
    }

    #[test]
    fn a_short_wall_meeting_a_long_one_in_a_t_leaves_the_long_one_its_ends() {
        // A long wall from (0,0) to (4,1), and a short one standing on its top edge from x 1 to 3.
        let long = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let short = vec![
            [1.0, 1.0, 0.0],
            [3.0, 1.0, 0.0],
            [3.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
        ];
        let all = edges(&[("brick", long.clone()), ("brick", short.clone())]);
        let runs = open_runs(&long, 0, "brick", &all).expect("a shared part");
        // The part of the top edge under the short wall is gone; its two ends remain.
        assert!(!has_piece(&runs, [3.0, 1.0, 0.0], [1.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [4.0, 1.0, 0.0], [3.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]));
        // The short wall's bottom, all of it under the long wall's top, is gone.
        let runs = open_runs(&short, 1, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 1.0, 0.0], [3.0, 1.0, 0.0]));
    }

    #[test]
    fn a_mitred_corner_has_no_line_through_the_joined_square() {
        // A horizontal wall mitred at 45 degrees where it meets a vertical wall that covers the
        // corner square. The mitre runs inside the vertical wall, so it is no outline; the outside
        // edges stay.
        let across = vec![
            [0.0, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [4.9, 0.1, 0.0],
            [0.0, 0.1, 0.0],
        ];
        let up = vec![
            [4.9, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [5.1, 3.0, 0.0],
            [4.9, 3.0, 0.0],
        ];
        let all = edges(&[("brick", across.clone()), ("brick", up.clone())]);
        let runs = open_runs(&across, 0, "brick", &all).expect("a shared part");
        assert!(!has_piece(&runs, [5.1, -0.1, 0.0], [4.9, 0.1, 0.0]));
        assert!(has_piece(&runs, [4.9, 0.1, 0.0], [0.0, 0.1, 0.0]));
        // The bottom edge stays where it is outside the vertical wall.
        // Its end is where the vertical wall's edge meets it: 4.9 up to rounding, within the tolerance.
        let near = |p: Point, q: Point| (0..3).all(|i| (p[i] - q[i]).abs() < COLLINEAR_TOLERANCE);
        assert!(runs.iter().any(|run| {
            run.windows(2)
                .any(|w| near(w[0], [0.0, -0.1, 0.0]) && near(w[1], [4.9, -0.1, 0.0]))
        }));
        // The vertical wall's inner side, inside the horizontal one, is gone too.
        let runs = open_runs(&up, 1, "brick", &all).expect("a shared part");
        assert!(!has_piece(&runs, [4.9, 0.1, 0.0], [4.9, -0.1, 0.0]));
        assert!(has_piece(&runs, [5.1, 3.0, 0.0], [4.9, 3.0, 0.0]));
    }

    #[test]
    fn a_mitre_sampled_on_two_grids_is_left_out() {
        // Two plaster layers meet at the 45 degree mitre x + y = 5000 (in mm), from the inner corner
        // (4900, 100) to the outer one (4885, 115). Each samples that mitre on its own grid, as the
        // real outlines do: one walks from the inner corner, the other from the outer one.
        let steps = 37;
        let mitre_from_inner: Vec<Point> = (0..=steps)
            .map(|k| {
                let t = 15.0 * k as f64 / steps as f64;
                [4900.0 - t, 100.0 + t, 0.0]
            })
            .collect();
        let mitre_from_outer: Vec<Point> = (0..=steps)
            .map(|k| {
                let t = 15.0 * k as f64 / steps as f64;
                [4885.0 + t, 115.0 - t, 0.0]
            })
            .collect();
        let mut top = vec![[4800.0, 100.0, 0.0]];
        top.extend(mitre_from_inner.iter().copied());
        top.push([4885.0, 115.0, 0.0]);
        top.push([4800.0, 115.0, 0.0]);
        // The mitre from the outer corner runs to the inner one: the left wall's end.
        let mut left: Vec<Point> = mitre_from_outer.clone();
        left.push([4900.0, 160.0, 0.0]);
        left.push([4885.0, 160.0, 0.0]);
        let all = edges(&[("plaster", top.clone()), ("plaster", left.clone())]);
        let runs = open_runs(&top, 0, "plaster", &all).expect("a shared part");
        let mitre_kept = runs.iter().any(|run| {
            run.windows(2).any(|w| {
                let on_mitre = |p: Point| (p[0] + p[1] - 5000.0).abs() < 1.0e-6;
                on_mitre(w[0]) && on_mitre(w[1])
            })
        });
        assert!(!mitre_kept, "the mitre between the two plasters is drawn");
    }

    #[test]
    fn a_mitre_in_millimetres_between_two_plaster_layers_is_left_out() {
        // The real L's corner, in millimetres: the horizontal wall's top plaster ends in a 45 degree
        // mitre from (900, 100) to (885, 115), and the vertical wall's left plaster ends on it.
        let top = vec![
            [0.0, 100.0, 0.0],
            [900.0, 100.0, 0.0],
            [885.0, 115.0, 0.0],
            [0.0, 115.0, 0.0],
        ];
        let left = vec![
            [885.0, 115.0, 0.0],
            [900.0, 100.0, 0.0],
            [900.0, 160.0, 0.0],
            [885.0, 160.0, 0.0],
        ];
        let all = edges(&[("plaster", top.clone()), ("plaster", left.clone())]);
        let runs = open_runs(&top, 0, "plaster", &all).expect("a shared part");
        assert!(!has_piece(&runs, [885.0, 115.0, 0.0], [900.0, 100.0, 0.0]));
        assert!(!has_piece(&runs, [900.0, 100.0, 0.0], [885.0, 115.0, 0.0]));
    }

    #[test]
    fn an_l_of_two_materials_keeps_the_line_at_its_mitre() {
        // The same mitred corner, the vertical wall of another material: the mitre stays an outline,
        // since the joint is between materials.
        let across = vec![
            [0.0, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [4.9, 0.1, 0.0],
            [0.0, 0.1, 0.0],
        ];
        let up = vec![
            [4.9, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [5.1, 3.0, 0.0],
            [4.9, 3.0, 0.0],
        ];
        let all = edges(&[("brick", across.clone()), ("concrete", up.clone())]);
        assert!(open_runs(&across, 0, "brick", &all).is_none());
        assert!(open_runs(&up, 1, "concrete", &all).is_none());
    }

    #[test]
    fn two_plaster_loops_meeting_at_a_chamfer_lose_it_from_both() {
        let top = vec![
            [0.0, 100.0, 0.0],
            [900.0, 100.0, 0.0],
            [885.0, 115.0, 0.0],
            [0.0, 115.0, 0.0],
        ];
        let left = vec![
            [885.0, 115.0, 0.0],
            [900.0, 100.0, 0.0],
            [900.0, 160.0, 0.0],
            [885.0, 160.0, 0.0],
        ];
        let all = edges(&[("plaster", top.clone()), ("plaster", left.clone())]);
        let left_runs = open_runs(&left, 1, "plaster", &all).expect("a shared chamfer");
        let top_runs = open_runs(&top, 0, "plaster", &all).expect("a shared chamfer");
        assert!(
            !has_piece(&left_runs, [885.0, 115.0, 0.0], [900.0, 100.0, 0.0]),
            "left keeps the chamfer: {left_runs:?}"
        );
        assert!(
            !has_piece(&top_runs, [900.0, 100.0, 0.0], [885.0, 115.0, 0.0]),
            "top keeps the chamfer: {top_runs:?}"
        );
    }

    #[test]
    fn a_curved_wall_meeting_a_straight_one_loses_the_shared_stretch() {
        // A straight wall whose end side lies along a curved wall's side, which is sampled as many
        // short pieces: the shared stretch is left out of both, whatever the samples are.
        let straight = vec![
            [1000.0, 0.0, 0.0],
            [1000.0, 100.0, 0.0],
            [0.0, 100.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        let mut curved: Vec<Point> = (0..=20)
            .map(|i| [1000.0, 100.0 * i as f64 / 20.0, 0.0])
            .collect();
        curved.push([1100.0, 100.0, 0.0]);
        curved.push([1100.0, 0.0, 0.0]);
        let all = edges(&[("brick", straight.clone()), ("brick", curved.clone())]);
        let runs = open_runs(&straight, 0, "brick", &all).expect("a shared side");
        let on_shared_side = |runs: &[Vec<Point>]| {
            runs.iter().any(|run| {
                run.windows(2)
                    .any(|w| w[0][0] == 1000.0 && w[1][0] == 1000.0)
            })
        };
        assert!(!on_shared_side(&runs));
        assert!(has_piece(&runs, [1000.0, 100.0, 0.0], [0.0, 100.0, 0.0]));
        let runs = open_runs(&curved, 1, "brick", &all).expect("a shared side");
        assert!(!on_shared_side(&runs));
    }

    #[test]
    fn two_thousand_walls_are_joined_in_time() {
        // Two thousand separate walls on a grid: each is compared only with the walls near it.
        let mut walls: Vec<(&str, Vec<Point>)> = Vec::new();
        for i in 0..2000usize {
            let x = (i % 40) as f64 * 1000.0;
            let y = (i / 40) as f64 * 1000.0;
            walls.push((
                "brick",
                vec![
                    [x, y, 0.0],
                    [x + 900.0, y, 0.0],
                    [x + 900.0, y + 200.0, 0.0],
                    [x, y + 200.0, 0.0],
                ],
            ));
        }
        let start = std::time::Instant::now();
        let all = edges(&walls);
        let joined = walls
            .iter()
            .enumerate()
            .filter(|(i, (material, points))| open_runs(points, *i, material, &all).is_some())
            .count();
        let elapsed = start.elapsed();
        eprintln!("joins of 2000 walls: {elapsed:?}");
        assert_eq!(joined, 0);
        assert!(elapsed.as_secs() < 20, "took {elapsed:?}");
    }

    #[test]
    fn different_materials_keep_their_shared_edge() {
        let all = edges(&[("brick", square(0.0)), ("concrete", square(1.0))]);
        assert!(open_runs(&square(0.0), 0, "brick", &all).is_none());
        assert!(open_runs(&square(1.0), 1, "concrete", &all).is_none());
    }
}
