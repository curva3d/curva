//! The plan data of an OPO object's built copy as a detail prints it (#987). The copy carries its
//! curves and areas as shapes too, and its plan lists the same curves, so each line is drawn once,
//! from the plan. On a plan (a detail cut by level planes only) a region of the plan prints in its
//! material: a solid fill in its colour, or a hatch of lines at the sheet's scale. Plan data is read
//! at medium detail, the only level the builder makes yet.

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

/// A copy's plan at medium detail, placed where the copy's shapes are: the plan and the shapes are
/// both in the copy's own frame, and the instance that draws the copy places them alike.
#[derive(Debug)]
pub struct Placed {
    /// The plan's lines, each once: its curves, then the outlines of its regions.
    pub lines: Vec<Curve>,
    /// Its hatched regions, with their outlines placed.
    pub regions: Vec<PlanHatch>,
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
    Some(Placed { lines, regions })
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
mod tests {
    use super::super::layout_page;
    use super::*;
    use curva_document::Document;
    use curva_document::blocks::moved_by;
    use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
    use curva_document::drawing::Page;
    use curva_document::fields::FieldContext;
    use curva_document::layouts::Detail;
    use curva_document::opo::{OpoObject, Rebuilt};
    use curva_document::plan::{HatchDef, PlanCurve, PlanRole};

    /// A sheet with one detail framed at 50 to 150 mm, showing the model from above at 1 to 100.
    /// Returns the sheet and the detail's frame.
    fn sheet_with_detail(doc: &mut Document) -> (u64, u64) {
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
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 4000.0,
                scale: Some(0.01),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        doc.set_space(None);
        (sheet, frame)
    }

    /// A level plane at `height` that cuts the detail with frame `frame`, so the detail is a plan.
    fn level_plane(doc: &mut Document, frame: u64, height: f64) {
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [-100.0, -100.0, height],
                    [1100.0, -100.0, height],
                    [1100.0, 1100.0, height],
                    [-100.0, 1100.0, height],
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
    }

    fn printed(doc: &Document, sheet: u64) -> Vec<Mark> {
        let page: Page =
            layout_page(doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
        page.marks
    }

    fn lines_from(marks: &[Mark], object: u64) -> usize {
        marks
            .iter()
            .filter(|mark| matches!(mark, Mark::Line { source: Some(s), .. } if *s == object))
            .count()
    }

    fn fill_colours_from(marks: &[Mark], object: u64) -> Vec<[f32; 3]> {
        marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Fill {
                    colour,
                    source: Some(s),
                    ..
                } if *s == object => Some(*colour),
                _ => None,
            })
            .collect()
    }

    fn square(side: f64) -> Curve {
        Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [side, 0.0, 0.0],
                [side, side, 0.0],
                [0.0, side, 0.0],
            ],
            true,
        )
        .unwrap()
    }

    fn plan_curve(curve: Curve, role: PlanRole) -> PlanCurve {
        PlanCurve {
            curve,
            role,
            category: "symbol".to_owned(),
            level: Level::Medium,
            hatch: None,
        }
    }

    /// The built copy of each object, the same shapes and plan for every one of them.
    fn rebuilt(objects: &[u64], shapes: Vec<Shape>, plan: PlanData) -> Vec<Rebuilt> {
        objects
            .iter()
            .map(|&object| Rebuilt {
                object,
                key: "test door".to_owned(),
                shapes: Some(shapes.clone()),
                plan: Some(plan.clone()),
                ..Rebuilt::default()
            })
            .collect()
    }

    /// The same built copies, placed 1 m along X as a host would place them.
    fn moved_1m(mut built: Vec<Rebuilt>) -> Vec<Rebuilt> {
        for copy in &mut built {
            copy.placement = Some(moved_by([1000.0, 0.0, 0.0]));
        }
        built
    }

    /// A door whose copy carries its swing and jamb as curves, and whose plan lists the same two.
    fn swing_and_jamb(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
        let swing = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
        let jamb = Curve::line([-400.0, 0.0, 0.0], [-400.0, 400.0, 0.0]).unwrap();
        let plan = PlanData {
            curves: vec![
                plan_curve(swing.clone(), PlanRole::Swing),
                plan_curve(jamb.clone(), PlanRole::Cut),
            ],
            ..PlanData::default()
        };
        rebuilt(objects, vec![Shape::Curve(swing), Shape::Curve(jamb)], plan)
    }

    /// A door whose swing is a plan curve only, placed 1 m along X.
    fn placed_swing(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
        let swing = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
        let plan = PlanData {
            curves: vec![plan_curve(swing, PlanRole::Swing)],
            ..PlanData::default()
        };
        moved_1m(rebuilt(objects, Vec::new(), plan))
    }

    /// A door whose open leaf is a region in a solid material, with no shapes of its own.
    fn solid_leaf(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
        let region = PlanHatch {
            loops: vec![square(1000.0)],
            layer: 0,
            level: Level::Medium,
            hatch: HatchDef {
                material: "leaf".to_owned(),
                spec: Some(HatchSpec::Solid {
                    colour: "#ff0000".to_owned(),
                }),
            },
        };
        let plan = PlanData {
            hatches: vec![region],
            ..PlanData::default()
        };
        rebuilt(objects, Vec::new(), plan)
    }

    /// The same open leaf, placed 1 m along X.
    fn placed_leaf(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
        let region = PlanHatch {
            loops: vec![square(1000.0)],
            layer: 0,
            level: Level::Medium,
            hatch: HatchDef {
                material: "leaf".to_owned(),
                spec: Some(HatchSpec::Solid {
                    colour: "#ff0000".to_owned(),
                }),
            },
        };
        let plan = PlanData {
            hatches: vec![region],
            ..PlanData::default()
        };
        moved_1m(rebuilt(objects, Vec::new(), plan))
    }

    /// A door whose open leaf is a region hatched with a family of lines 2 mm apart on the sheet.
    fn hatched_leaf(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
        let family = LineFamily {
            angle: 0.0,
            origin: [0.0, 0.0],
            offset: [0.0, 0.002],
            dashes: Vec::new(),
        };
        let region = PlanHatch {
            loops: vec![square(1000.0)],
            layer: 0,
            level: Level::Medium,
            hatch: HatchDef {
                material: "leaf".to_owned(),
                spec: Some(HatchSpec::Lines {
                    scale: ScaleMode::Paper,
                    families: vec![family],
                }),
            },
        };
        let plan = PlanData {
            hatches: vec![region],
            ..PlanData::default()
        };
        rebuilt(objects, Vec::new(), plan)
    }

    /// A door whose plan has its lines and regions at high detail only, which is not built yet.
    fn high_detail_only(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
        let swing = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
        let plan = PlanData {
            curves: vec![PlanCurve {
                level: Level::High,
                ..plan_curve(swing, PlanRole::Swing)
            }],
            ..PlanData::default()
        };
        rebuilt(objects, Vec::new(), plan)
    }

    #[test]
    fn a_plan_line_the_copy_also_carries_is_drawn_once() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(swing_and_jamb));
        let door = doc.add_opo(OpoObject::new("door"));
        doc.refresh_history();
        let (sheet, _) = sheet_with_detail(&mut doc);
        let marks = printed(&doc, sheet);
        // The swing and the jamb, each once: the copy's curves and the plan's are the same lines.
        assert_eq!(lines_from(&marks, door), 2, "{marks:?}");
    }

    #[test]
    fn a_placed_door_prints_its_plan_where_it_stands() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(placed_swing));
        let door = doc.add_opo(OpoObject::new("door"));
        doc.refresh_history();
        let (sheet, _) = sheet_with_detail(&mut doc);
        let marks = printed(&doc, sheet);
        // 1 m along X is 10 mm on the sheet at 1 to 100, from the sheet's centre at 100 mm.
        let xs: Vec<f64> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line {
                    points,
                    source: Some(s),
                    ..
                } if *s == door => Some(points.iter().map(|p| p[0]).collect::<Vec<f64>>()),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(!xs.is_empty(), "{marks:?}");
        assert!(xs.iter().all(|x| (x - 110.0).abs() < 1e-6), "{xs:?}");
    }

    #[test]
    fn a_region_of_a_plan_prints_in_its_material_on_a_plan() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(solid_leaf));
        let door = doc.add_opo(OpoObject::new("door"));
        doc.refresh_history();
        let (sheet, frame) = sheet_with_detail(&mut doc);
        level_plane(&mut doc, frame, 500.0);
        let marks = printed(&doc, sheet);
        assert_eq!(
            fill_colours_from(&marks, door),
            vec![[1.0, 0.0, 0.0]],
            "{marks:?}"
        );
    }

    #[test]
    fn a_placed_region_fills_where_it_stands() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(placed_leaf));
        let door = doc.add_opo(OpoObject::new("door"));
        doc.refresh_history();
        let (sheet, frame) = sheet_with_detail(&mut doc);
        level_plane(&mut doc, frame, 500.0);
        let marks = printed(&doc, sheet);
        // The leaf runs from 1 m to 2 m along X: 110 to 120 mm on the sheet.
        let xs: Vec<f64> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Fill {
                    contours,
                    source: Some(s),
                    ..
                } if *s == door => Some(
                    contours
                        .iter()
                        .flatten()
                        .map(|p| p[0])
                        .collect::<Vec<f64>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(!xs.is_empty(), "{marks:?}");
        assert!(
            xs.iter().all(|x| (110.0 - 1e-6..=120.0 + 1e-6).contains(x)),
            "{xs:?}"
        );
    }

    #[test]
    fn a_hatched_region_prints_lines_inside_its_outline_on_a_plan() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(hatched_leaf));
        let door = doc.add_opo(OpoObject::new("door"));
        doc.refresh_history();
        let (sheet, frame) = sheet_with_detail(&mut doc);
        level_plane(&mut doc, frame, 500.0);
        let marks = printed(&doc, sheet);
        // Its outline, and the lines of its hatch: more than the outline alone.
        assert!(lines_from(&marks, door) > 2, "{marks:?}");
    }

    #[test]
    fn a_plan_at_a_level_not_built_yet_draws_nothing_from_it() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(high_detail_only));
        let door = doc.add_opo(OpoObject::new("door"));
        doc.refresh_history();
        let (sheet, frame) = sheet_with_detail(&mut doc);
        level_plane(&mut doc, frame, 500.0);
        let marks = printed(&doc, sheet);
        assert_eq!(lines_from(&marks, door), 0, "{marks:?}");
        assert!(fill_colours_from(&marks, door).is_empty(), "{marks:?}");
    }
}
