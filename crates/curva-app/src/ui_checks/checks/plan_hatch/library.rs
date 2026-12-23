//! The library's hatch definitions (from `assets/IfcWall/object.ifcx`) in large sample regions of
//! their own: paper hatches keep their size at 1:50 and at 1:100, a model hatch shrinks with the
//! scale, and a material with no definition is named and draws its outline only (#1186, Ph4–Ph6).

use super::*;
use curva_document::Document;
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_document::opo::{OpoObject, Rebuilt};
use curva_document::plan::{
    HatchDef, HatchSpec, Level, LineFamily, PlanData, PlanHatch, ScaleMode,
};
use curva_viewport::print::{LayoutDrawing, PrintColour, layout_drawing};

/// Paper x and y of the detail's target, the middle of the sheet's frame in `synthetic_drawing`.
const SAMPLE_CENTRE_X: f64 = 115.0;
const SAMPLE_CENTRE_Y: f64 = 105.0;
/// The model x of the target and the first region's model x.
const SAMPLE_TARGET_X: f64 = 4350.0;
/// Each region is 1200 mm wide and starts every 1500 mm from x = 0.
const SAMPLE_TEXTURE: [(f64, f64); 6] = [
    (0.0, 1200.0),
    (1500.0, 2700.0),
    (3000.0, 4200.0),
    (4500.0, 5700.0),
    (6000.0, 7200.0),
    (7500.0, 8700.0),
];

/// A freshly made document with one OPO object whose plan is the six sample regions, on an A4
/// landscape sheet whose detail shows it at 1 to `denominator` cut at z = 500. Returns the
/// drawing and the object's id.
fn synthetic_drawing(denominator: f64) -> Result<(LayoutDrawing, u64), String> {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(sample_regions));
    let object = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let paper = curva_document::layouts::paper_size("A4").ok_or("no A4 paper")?;
    let sheet = doc.add_layout("Plan".to_owned(), paper, true);
    doc.set_space(Some(sheet));
    let corners = vec![
        [10.0, 80.0, 0.0],
        [220.0, 80.0, 0.0],
        [220.0, 130.0, 0.0],
        [10.0, 130.0, 0.0],
    ];
    let frame = doc.add(Curve::polyline(corners, true).map_err(debug_text)?);
    doc.add_detail(
        sheet,
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [SAMPLE_TARGET_X, 500.0, 0.0],
            distance: 9000.0,
            scale: Some(1.0 / denominator),
            display: "Wireframe".to_owned(),
            locked: false,
            overhead: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    doc.set_space(None);
    let level = vec![
        [-100.0, -500.0, 500.0],
        [9000.0, -500.0, 500.0],
        [9000.0, 1500.0, 500.0],
        [-100.0, 1500.0, 500.0],
    ];
    let plane = doc.add(Curve::polyline(level, true).map_err(debug_text)?);
    doc.add_clipping_plane(ClippingPlane {
        frame: plane,
        flipped: false,
        views: vec![ClipView::Detail(frame)],
        section: SectionFill::Solid([0.0; 3]),
        hatch: None,
    });
    if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[2] > 0.0) {
        doc.change_clipping_plane(plane, |clip| clip.flipped = true);
    }
    let drawing = layout_drawing(&doc, sheet, &FieldContext::default(), PrintColour::Display)
        .ok_or_else(|| "the sample sheet has no page".to_owned())?;
    Ok((drawing, object))
}

/// The builder of the sample object: its plan is six 1200 × 1000 mm regions.
fn sample_regions(_doc: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    objects
        .iter()
        .map(|&object| Rebuilt {
            object,
            key: "plan-hatch sample".to_owned(),
            shapes: Some(Vec::new()),
            plan: Some(sample_plan()),
            ..Rebuilt::default()
        })
        .collect()
}

/// One line family of an OPO hatch, its angle in degrees and its lengths in metres.
fn family(angle: f64, origin: [f64; 2], offset: [f64; 2], dashes: &[f64]) -> LineFamily {
    LineFamily {
        angle: angle.to_radians(),
        origin,
        offset,
        dashes: dashes.to_vec(),
    }
}

/// A closed rectangle 1000 mm tall, from model x `x0` to `x1`.
fn square(x0: f64, x1: f64) -> Curve {
    Curve::polyline(
        vec![
            [x0, 0.0, 0.0],
            [x1, 0.0, 0.0],
            [x1, 1000.0, 0.0],
            [x0, 1000.0, 0.0],
        ],
        true,
    )
    .expect("four points make a closed polyline")
}

/// The six regions, in the sheet's order: block, insulation, plaster, plasterboard, brickwork
/// (model scale), and a material the library does not define.
fn sample_plan() -> PlanData {
    let block = HatchSpec::Lines {
        scale: ScaleMode::Paper,
        families: vec![
            family(45.0, [0.0, 0.0], [0.0, 0.0028], &[]),
            family(135.0, [0.0, 0.0], [0.0, 0.0028], &[]),
        ],
    };
    let insulation = HatchSpec::Lines {
        scale: ScaleMode::Paper,
        families: vec![
            family(
                51.34019174590991,
                [0.0, 0.0],
                [0.001952172, 0.001561738],
                &[0.003201562, -0.003201562],
            ),
            family(
                -51.34019174590991,
                [0.002, 0.0025],
                [-0.001952172, 0.001561738],
                &[0.003201562, -0.003201562],
            ),
        ],
    };
    let plaster = HatchSpec::Lines {
        scale: ScaleMode::Paper,
        families: vec![family(0.0, [0.0, 0.0], [0.0006, 0.0009], &[0.0, -0.0013])],
    };
    let plasterboard = HatchSpec::Solid {
        colour: "#d4d4d4".to_owned(),
    };
    let brick = HatchSpec::Lines {
        scale: ScaleMode::Model,
        families: vec![
            family(0.0, [0.0, 0.0], [0.0, 0.075], &[]),
            family(90.0, [0.0, 0.0], [0.075, -0.1125], &[0.075, -0.075]),
        ],
    };
    let specs: [(&str, Option<HatchSpec>); 6] = [
        ("concrete_block", Some(block)),
        ("mineral_wool", Some(insulation)),
        ("plaster", Some(plaster)),
        ("plasterboard", Some(plasterboard)),
        ("brick_masonry", Some(brick)),
        ("made_up_one", None),
    ];
    let hatches = specs
        .into_iter()
        .zip(SAMPLE_TEXTURE)
        .map(|((material, spec), (x0, x1))| PlanHatch {
            category: String::new(),
            loops: vec![square(x0, x1)],
            layer: 0,
            level: Level::Medium,
            hatch: HatchDef {
                material: material.to_owned(),
                spec,
            },
        })
        .collect();
    PlanData {
        hatches,
        ..PlanData::default()
    }
}

/// The sample region `index`'s paper x-range at 1 to `denominator`, as (low, high).
fn sample_x_range(index: usize, denominator: f64) -> (f64, f64) {
    let (x0, x1) = SAMPLE_TEXTURE[index];
    let at = |x: f64| SAMPLE_CENTRE_X + (x - SAMPLE_TARGET_X) / denominator;
    (at(x0) - 0.05, at(x1) + 0.05)
}

/// The segments of region `index` at `denominator` that lie inside it, away from its outline.
fn inner(parts: &Parts, index: usize, denominator: f64) -> Vec<Segment> {
    let (x0, x1) = SAMPLE_TEXTURE[index];
    let at = |x: f64| SAMPLE_CENTRE_X + (x - SAMPLE_TARGET_X) / denominator;
    let half = 500.0 / denominator;
    let margin = 0.05;
    parts
        .segs
        .iter()
        .filter(|s| {
            let [x, y] = midpoint(s);
            x > at(x0) + margin
                && x < at(x1) - margin
                && y > SAMPLE_CENTRE_Y - half + margin
                && y < SAMPLE_CENTRE_Y + half - margin
        })
        .cloned()
        .collect()
}

/// Selects the parts of `parts` whose midpoint lies inside region `index` at `denominator`.
fn region(parts: &Parts, index: usize, denominator: f64) -> Parts {
    let (lo, hi) = sample_x_range(index, denominator);
    let inside = |x: f64| x >= lo && x <= hi;
    Parts {
        segs: parts
            .segs
            .iter()
            .filter(|s| inside(midpoint(s)[0]))
            .cloned()
            .collect(),
        dots: parts
            .dots
            .iter()
            .filter(|p| inside(p[0]))
            .copied()
            .collect(),
        fills: parts
            .fills
            .iter()
            .filter(|(p, _)| inside(p[0]))
            .copied()
            .collect(),
    }
}

/// Ph4: block 2.8 mm apart on paper, insulation dashed at ±51.34° and 1.561738 mm across,
/// plaster dots 1.3 mm along and 0.9 mm between rows, plasterboard one solid light grey fill —
/// the same on paper at 1:50 and at 1:100.
pub(super) fn library_paper_hatches(
    _c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let mut said = Vec::new();
    let mut ok = true;
    for denominator in [50.0, 100.0] {
        let (drawing, object) = synthetic_drawing(denominator)?;
        let parts = parts(&drawing, object);

        let block = region(&parts, 0, denominator);
        let a = spacing(&near_angle(&block.segs, 45.0, 0.5), 45.0);
        let b = spacing(&near_angle(&block.segs, 135.0, 0.5), 135.0);
        let block_ok =
            a.len() >= 2 && b.len() >= 2 && all_near(&a, 2.8, 0.02) && all_near(&b, 2.8, 0.02);
        ok &= block_ok;

        let wool = region(&parts, 1, denominator);
        let plus = near_angle(&wool.segs, 51.34, 0.5);
        let minus = near_angle(&wool.segs, 128.66, 0.5);
        let g = spacing(&plus, 51.34);
        let g2 = spacing(&minus, 128.66);
        let longest = plus
            .iter()
            .chain(&minus)
            .map(segment_length)
            .fold(0.0_f64, f64::max);
        let wool_ok = g.len() >= 2
            && g2.len() >= 2
            && all_near(&g, 1.561738, 0.02)
            && all_near(&g2, 1.561738, 0.02)
            && near(longest, 3.201562, 0.02);
        ok &= wool_ok;

        let dots = region(&parts, 2, denominator);
        let rows = distinct_of(&dots.dots, |p| p[1], 1e-4);
        let row_gaps = gaps(&rows);
        let rows_ok = rows.len() >= 2 && all_near(&row_gaps, 0.9, 0.02);
        let fullest = rows
            .iter()
            .map(|y| row_points(&dots.dots, *y, 1e-4))
            .max_by_key(Vec::len)
            .unwrap_or_default();
        let along = gaps(&fullest);
        let dots_ok = rows_ok && along.len() >= 2 && all_near(&along, 1.3, 0.02);
        ok &= dots_ok;

        let solid = region(&parts, 3, denominator);
        let paint = 212.0 / 255.0;
        let fills_ok = !solid.fills.is_empty()
            && solid
                .fills
                .iter()
                .all(|(_, c)| c.iter().all(|v| (v - paint).abs() < 0.01));
        ok &= fills_ok;

        said.push(format!(
            "1:{denominator:.0}: block {} mm and {} mm; insulation {} lines at {} mm, dash {}; \
             plaster {} rows {} mm and dots {} mm; plasterboard {} fills, colour {}",
            gaps_text(&a),
            gaps_text(&b),
            plus.len(),
            gaps_text(&g),
            round3(longest),
            rows.len(),
            gaps_text(&row_gaps),
            gaps_text(&along),
            solid.fills.len(),
            solid
                .fills
                .first()
                .map_or("none".to_owned(), |(_, c)| format!("{c:?}")),
        ));
    }
    verdict(ok, said.join("; "))
}

/// Ph5: the brickwork's real-size courses (75 mm) shrink with the plan's scale: 1.5 mm apart on
/// the paper at 1:50 and 0.75 mm at 1:100, its 75 mm bricks turning 1.5 mm long and 0.75 mm.
pub(super) fn model_hatch_shrinks(
    _c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let mut said = Vec::new();
    let mut ok = true;
    for denominator in [50.0, 100.0] {
        let (drawing, object) = synthetic_drawing(denominator)?;
        let parts = parts(&drawing, object);
        let brick = inner(&parts, 4, denominator);
        let courses = near_angle(&brick, 0.0, 0.5);
        let joints = near_angle(&brick, 90.0, 0.5);
        let course_gaps = spacing(&courses, 0.0);
        let brick_length = joints.iter().map(segment_length).fold(0.0_f64, f64::max);
        let expected = 75.0 / denominator;
        let good = course_gaps.len() >= 2
            && all_near(&course_gaps, expected, 0.02)
            && near(brick_length, expected, 0.03);
        ok &= good;
        said.push(format!(
            "1:{denominator:.0}: {} courses {} mm apart (want {}), longest brick {} mm (want {})",
            course_gaps.len() + 1,
            gaps_text(&course_gaps),
            round3(expected),
            round3(brick_length),
            round3(expected),
        ));
    }
    verdict(ok, said.join("; "))
}

/// Ph6: the region whose material the library does not define is named once, draws its outline
/// and no hatch, and has no fill.
pub(super) fn unhatched_material_named(
    _c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let (drawing, object) = synthetic_drawing(50.0)?;
    let parts = parts(&drawing, object);
    let plain = region(&parts, 5, 50.0);
    let outline = plain
        .segs
        .iter()
        .filter(|s| near(angle(s), 0.0, 0.5) || near(angle(s), 90.0, 0.5))
        .count();
    let slanted = plain
        .segs
        .iter()
        .filter(|s| !near(angle(s), 0.0, 0.5) && !near(angle(s), 90.0, 0.5))
        .count();
    let ok = drawing.unhatched == vec!["made_up_one".to_owned()]
        && outline >= 4
        && slanted == 0
        && plain.fills.is_empty();
    verdict(
        ok,
        format!(
            "unhatched {:?}; {outline} outline lines, {slanted} hatch lines, {} fills",
            drawing.unhatched,
            plain.fills.len(),
        ),
    )
}
