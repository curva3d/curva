//! The plan data of an OPO object's built copy as a detail prints it (#987). On a plan (a detail
//! cut by level planes only) the copy's solids print as its plan says, and the plan prints its own
//! marks: each region in its material, a solid fill in its colour or a hatch of lines at the
//! sheet's scale, and the lines it adds (a jamb, a swing, the outline of each region), each once.
//! Plan data is read at medium detail, the only level the builder makes yet.

use curva_document::annotation::{Annotation, Text};
use curva_document::blocks::shape_placed;
use curva_document::clipping::PlaneCut;
use curva_document::drawing::Mark;
use curva_document::hatch::pattern_pieces;
use curva_document::plan::{HatchSpec, Level, LineFamily, PlanData, PlanHatch, ScaleMode};
use curva_document::{Object, Shape, State};
use curva_kernel::Curve;

use super::{Placing, PrintColour, Style};
use crate::page_hatch::{OpoHatch, OpoLine, OpoScale, colour_of, pattern_of, sheet_scale};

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
#[derive(Debug)]
pub struct Placed {
    /// The plan's lines, each once: its curves, then the outlines of its regions.
    pub lines: Vec<Curve>,
    /// Its hatched regions, with their outlines placed.
    pub regions: Vec<PlanHatch>,
    /// Its text, placed; each one's height is its height on paper, in millimetres.
    pub texts: Vec<Text>,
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

/// The medium-detail plan of an object's built copy, placed by the instance that draws it; `None`
/// for an object with no plan at that level.
#[must_use]
pub fn placed(state: &State, object: &Object) -> Option<Placed> {
    let plan = of(state, object)?;
    let instance = object.shape.as_instance()?;
    let medium = plan.at(Level::Medium).ok()?;
    let place =
        |curve: &Curve| match shape_placed(&Shape::Curve(curve.clone()), &instance.placement) {
            Some(Shape::Curve(placed)) => Some(placed),
            _ => None,
        };
    let outlines = medium.hatches.iter().flat_map(|region| region.loops.iter());
    let mut lines: Vec<Curve> = Vec::new();
    for curve in medium
        .curves
        .iter()
        .map(|line| &line.curve)
        .chain(outlines)
        .filter_map(place)
    {
        if !lines.contains(&curve) {
            lines.push(curve);
        }
    }
    let regions = medium
        .hatches
        .iter()
        .map(|region| {
            let loops: Vec<Curve> = region.loops.iter().filter_map(place).collect();
            PlanHatch {
                loops,
                ..PlanHatch::clone(region)
            }
        })
        .collect();
    let texts = medium
        .texts
        .iter()
        .filter_map(|text| {
            let shape = Shape::Annotation(Annotation::Text(text.text.clone()));
            match shape_placed(&shape, &instance.placement) {
                Some(Shape::Annotation(Annotation::Text(placed))) => Some(placed),
                _ => None,
            }
        })
        .collect();
    Some(Placed {
        lines,
        regions,
        texts,
    })
}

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

/// Appends the marks of a plan's regions, at the detail's scale `denominator`: a solid fill in its
/// colour, or a hatch of lines in its pattern, starting at the model's origin. A region whose
/// material the object does not define has no fill, and its outline is still drawn as a line.
pub(super) fn region_marks(
    regions: &[PlanHatch],
    placing: &Placing<'_>,
    denominator: f64,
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
                let Some(factor) = sheet_scale(scale, denominator) else {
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
                for (from, to) in pattern_pieces(&pattern, &rings, factor, 0.0, start) {
                    marks.push(Mark::Line {
                        points: vec![from, to],
                        closed: false,
                        colour: style.colour,
                        width: 0.0,
                        dashes: Vec::new(),
                        source: Some(source),
                    });
                }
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
