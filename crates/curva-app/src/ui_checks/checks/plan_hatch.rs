//! The plan-hatch checks (#1186): a wall's plan from its command, and the OPO library's hatch
//! definitions on plan sheets at 1:50 and at 1:100. The definitions here are the ones in
//! `assets/IfcWall/object.ifcx` (`opo::hatches`), in metres as the file has them: concrete block
//! two crossed families 2.8 mm apart on paper, mineral wool dashed at ±51.34°, plaster a row of
//! dots 0.9 mm apart, plasterboard solid light grey, brickwork in real size (model scale).

use super::*;
use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
use curva_document::drawing::{Mark, with_strokes};
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_viewport::print::{LayoutDrawing, PrintColour, layout_drawing};

mod library;
use library::*;

/// The check: a cavity wall drawn by its command on plan sheets at 1:50 and 1:100, then six large
/// regions of the library's definitions on their own sheets at both scales.
pub(super) fn plan_hatch_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("type"),
        Step::Command("External cavity wall, brick / insulation / block"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("add plan sheets at 1:50 and 1:100", add_wall_sheets),
        Step::Check(
            "Ph1 the wall's block hatch prints 2.8 mm apart on paper at 1:50 and 1:100",
            wall_block_hatch,
        ),
        Step::Check(
            "Ph2 the wall's insulation prints its slanted lines on both plans",
            wall_insulation_lines,
        ),
        Step::Check(
            "Ph3 no material of the wall's plan is left without a hatch",
            wall_all_hatched,
        ),
        Step::Check(
            "Ph4 the library's paper hatches keep their paper size at 1:50 and 1:100",
            library_paper_hatches,
        ),
        Step::Check(
            "Ph5 a model hatch is half as far apart at 1:100 as at 1:50",
            model_hatch_shrinks,
        ),
        Step::Check(
            "Ph6 a material with no hatch definition is named and draws its outline only",
            unhatched_material_named,
        ),
        // A second wall of the same type, turning a corner at the first wall's end (item 5),
        // and the Print panel's notice for a clipped wireframe detail (item 13).
        Step::Command("wall"),
        Step::Command("type"),
        Step::Command("External cavity wall, brick / insulation / block"),
        Step::Command("5000,0"),
        Step::Command("5000,3000"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("add a plan sheet at the joint", add_joint_sheet),
        Step::Check(
            "Ph7 two walls of one material keep their hatch lines through their joint",
            walls_meet_at_joint,
        ),
        Step::Check(
            "Ph8 the Print panel's notice is due only for shaded or ghosted details",
            print_notice_rule,
        ),
        // A live model view with no sheet in front (item 4), and its lines against the 1:50
        // printed plan's (item 6): the pane draws its plan from its page behind the setting.
        Step::Do("show the pane's plan from its page", show_live_plan),
        Step::Settle,
        Step::Check(
            "Ph9 a live model view reads paper hatches as on a sheet at 1:50 (2.8 mm paper = 140 mm)",
            live_plan_hatch_at_1_50,
        ),
        Step::Check(
            "Ph10 the live plan's lines are the 1:50 printed plan's lines",
            live_plan_matches_print,
        ),
    ]
}

/// Adds an A4 sheet whose Top detail shows `target` at 1 to `denominator`, framed on the sheet
/// by `frame` (`[x0, y0, x1, y1]`), cut at the height of `level[2]` by a clipping plane that
/// keeps what stands below it (a plan). `level` is `[x0, y0, z, x1, y1]`. Returns the sheet id.
fn add_plan_sheet(
    c: &mut Curva,
    name: &str,
    target: [f64; 3],
    denominator: f64,
    frame: [f64; 4],
    level: [f64; 5],
) -> Result<u64, String> {
    let paper = curva_document::layouts::paper_size("A4").ok_or("no A4 paper")?;
    let sheet = c.doc.add_layout(name.to_owned(), paper, true);
    c.doc.set_space(Some(sheet));
    let corners = vec![
        [frame[0], frame[1], 0.0],
        [frame[2], frame[1], 0.0],
        [frame[2], frame[3], 0.0],
        [frame[0], frame[3], 0.0],
    ];
    let frame = c
        .doc
        .add(Curve::polyline(corners, true).map_err(debug_text)?);
    c.doc.add_detail(
        sheet,
        Detail {
            frame,
            projection: "Top".to_owned(),
            target,
            distance: 8000.0,
            scale: Some(1.0 / denominator),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    c.doc.set_space(None);
    let outline = vec![
        [level[0], level[1], level[2]],
        [level[3], level[1], level[2]],
        [level[3], level[4], level[2]],
        [level[0], level[4], level[2]],
    ];
    let plane = c
        .doc
        .add(Curve::polyline(outline, true).map_err(debug_text)?);
    c.doc.add_clipping_plane(ClippingPlane {
        frame: plane,
        flipped: false,
        views: vec![ClipView::Detail(frame)],
        section: SectionFill::Solid([0.0; 3]),
        hatch: None,
    });
    // A plan keeps what stands below its plane.
    if c.doc
        .plane_cut_of(plane)
        .is_some_and(|cut| cut.keep[2] > 0.0)
    {
        c.doc
            .change_clipping_plane(plane, |clip| clip.flipped = true);
    }
    Ok(sheet)
}

/// The wall's id and the two plan sheets' go in `run.ids`: the wall is the last object added.
fn add_wall_sheets(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let wall = c.doc.state().objects.last().ok_or("no wall was made")?.id;
    run.ids = vec![wall];
    for (name, denominator) in [("Plan 50", 50.0), ("Plan 100", 100.0)] {
        let sheet = add_plan_sheet(
            c,
            name,
            [2500.0, 0.0, 0.0],
            denominator,
            [20.0, 20.0, 180.0, 180.0],
            [-1000.0, -2000.0, 1200.0, 6000.0, 2000.0],
        )?;
        run.ids.push(sheet);
    }
    Ok(format!("wall {wall}, two plan sheets"))
}

/// The second wall's id and the joint sheet's go in `run.ids` after the first three: the wall at
/// index 3, the sheet at index 4.
fn add_joint_sheet(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let wall = c
        .doc
        .state()
        .objects
        .last()
        .ok_or("no second wall was made")?
        .id;
    if Some(&wall) == run.ids.first() {
        return Err("the second wall was not made".to_owned());
    }
    let sheet = add_plan_sheet(
        c,
        "Plan joint",
        JOINT_TARGET,
        JOINT_DENOMINATOR,
        [20.0, 20.0, 180.0, 180.0],
        [-1000.0, -3000.0, 1200.0, 7000.0, 4000.0],
    )?;
    run.ids.push(wall);
    run.ids.push(sheet);
    Ok(format!("wall {wall} and the joint sheet {sheet}"))
}

/// The joint sheet's detail: the middle of the 20–180 mm frame is paper (100, 100); the detail
/// shows the model at 1:50 centred on `JOINT_TARGET`, so the corner `JOINT_MODEL` lands beside it.
const JOINT_TARGET: [f64; 3] = [4600.0, 400.0, 0.0];
const JOINT_DENOMINATOR: f64 = 50.0;
const JOINT_MODEL: [f64; 2] = [5000.0, 0.0];

/// Plan sheet `number` (0 for 1:50, 1 for 1:100) of the wall as it prints.
fn wall_drawing(c: &Curva, run: &UiChecks, number: usize) -> Result<LayoutDrawing, String> {
    let sheet = *run.ids.get(1 + number).ok_or("the sheets were not added")?;
    sheet_drawing(c, sheet)
}

/// The sheet `sheet` as it prints.
fn sheet_drawing(c: &Curva, sheet: u64) -> Result<LayoutDrawing, String> {
    let fields = FieldContext::default();
    layout_drawing(&c.doc, sheet, &fields, PrintColour::Display)
        .ok_or_else(|| "the sheet has no page".to_owned())
}

/// Ph1: the block layer's two crossed families, 2.8 mm apart on the paper at both scales. The
/// 135° lines are only the block layer's; the 45° lines inside their band are the block's too (the
/// brick layer is 45° alone, in its own band, and the insulation runs at ±51.34°).
fn wall_block_hatch(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let wall = *run.ids.first().ok_or("no wall was made")?;
    let mut said = Vec::new();
    let mut ok = true;
    for (number, denominator) in [(0, 50.0), (1, 100.0)] {
        let drawing = wall_drawing(c, run, number)?;
        let parts = parts(&drawing, wall);
        let across = near_angle(&parts.segs, 135.0, 0.5);
        let band = y_range(&across);
        let along = near_angle(&parts.segs, 45.0, 0.5)
            .into_iter()
            .filter(|s| in_range(midpoint(s)[1], band))
            .collect::<Vec<_>>();
        let a = spacing(&across, 135.0);
        let b = spacing(&along, 45.0);
        let good =
            a.len() >= 2 && b.len() >= 2 && all_near(&a, 2.8, 0.02) && all_near(&b, 2.8, 0.02);
        ok &= good;
        said.push(format!(
            "1:{denominator:.0}: 135° {} lines {} mm apart, 45° {} lines {} mm apart",
            a.len() + 1,
            gaps_text(&a),
            b.len() + 1,
            gaps_text(&b),
        ));
    }
    verdict(ok, said.join("; "))
}

/// Ph2: the mineral wool's two families at ±51.34°, on both plans.
fn wall_insulation_lines(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let wall = *run.ids.first().ok_or("no wall was made")?;
    let mut said = Vec::new();
    let mut ok = true;
    for (number, denominator) in [(0, 50.0), (1, 100.0)] {
        let drawing = wall_drawing(c, run, number)?;
        let parts = parts(&drawing, wall);
        let plus = near_angle(&parts.segs, 51.34, 0.5).len();
        let minus = near_angle(&parts.segs, 128.66, 0.5).len();
        ok &= plus > 0 && minus > 0;
        said.push(format!(
            "1:{denominator:.0}: {plus} lines at +51.34° and {minus} at -51.34°"
        ));
    }
    verdict(ok, said.join("; "))
}

/// Ph3: every material the plan names has a hatch definition.
fn wall_all_hatched(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let a = wall_drawing(c, run, 0)?.unhatched;
    let b = wall_drawing(c, run, 1)?.unhatched;
    verdict(
        a.is_empty() && b.is_empty(),
        format!("unhatched at 1:50: {a:?}; at 1:100: {b:?}"),
    )
}

/// The paper position of a model point on the joint sheet.
fn joint_paper(p: [f64; 2]) -> [f64; 2] {
    [
        100.0 + (p[0] - JOINT_TARGET[0]) / JOINT_DENOMINATOR,
        100.0 + (p[1] - JOINT_TARGET[1]) / JOINT_DENOMINATOR,
    ]
}

/// Ph7: the second wall, of the same type, turns a corner where the first wall ends. Each wall's
/// block hatch starts its pattern at the model origin, so the lines of both walls near the
/// corner lie on one set of lines: every 45° and 135° line of the second wall lies a whole
/// number of 2.8 mm paper steps from a line of the first.
fn walls_meet_at_joint(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let first = *run.ids.first().ok_or("no first wall")?;
    let second = *run.ids.get(3).ok_or("no second wall")?;
    let sheet = *run.ids.get(4).ok_or("no joint sheet")?;
    let drawing = sheet_drawing(c, sheet)?;
    let parts = parts_of(&drawing, &[first, second]);
    let joint = joint_paper(JOINT_MODEL);
    // Lines that pass within this many paper millimetres of the corner: every layer's band of
    // both walls (each a few millimetres wide on paper) reaches this close to their joint.
    let near_joint = |s: &Segment| distance_to_segment(joint, s) <= 8.0;
    let mut said = Vec::new();
    let mut ok = true;
    for deg in [45.0_f64, 135.0] {
        let t = deg.to_radians();
        let (sin, cos) = t.sin_cos();
        let offset = |s: &Segment| -s.a[0] * sin + s.a[1] * cos;
        let lines: Vec<&Segment> = parts
            .segs
            .iter()
            .filter(|s| near(angle(s), deg, 0.5) && near_joint(s))
            .collect();
        let offsets = |wall: u64| {
            let mut values: Vec<f64> = lines
                .iter()
                .filter(|s| s.source == wall)
                .map(|s| offset(s))
                .collect();
            values.sort_by(f64::total_cmp);
            values.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
            values
        };
        let one = offsets(first);
        let two = offsets(second);
        let aligned = !one.is_empty()
            && !two.is_empty()
            && two.iter().all(|o| {
                one.iter().any(|p| {
                    let steps = ((o - p) / 2.8).round();
                    (o - p - 2.8 * steps).abs() < 0.05
                })
            });
        ok &= aligned;
        said.push(format!(
            "{deg:.0}°: first wall {} lines, second {} lines near the joint, aligned {aligned}",
            one.len(),
            two.len()
        ));
    }
    verdict(ok, said.join("; "))
}

/// Ph8: the Print panel's notice is due only when a chosen detail prints differently from the
/// screen. A clipped wireframe detail prints as it shows, so the two wall plans give no notice
/// (#1245, #1341); a ghosted detail gives the notice text.
fn print_notice_rule(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let wire = *run.ids.get(1).ok_or("the 1:50 plan sheet is missing")?;
    let quiet = crate::panels::print::print_notice(&c.doc, &[wire]);
    let paper = curva_document::layouts::paper_size("A4").ok_or("no A4 paper")?;
    let ghost = c.doc.add_layout("Ghosted plan".to_owned(), paper, true);
    c.doc.set_space(Some(ghost));
    let corners = vec![
        [20.0, 20.0, 0.0],
        [180.0, 20.0, 0.0],
        [180.0, 180.0, 0.0],
        [20.0, 180.0, 0.0],
    ];
    let frame = c
        .doc
        .add(Curve::polyline(corners, true).map_err(debug_text)?);
    c.doc.add_detail(
        ghost,
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [2500.0, 0.0, 0.0],
            distance: 8000.0,
            scale: Some(0.02),
            display: "Ghosted".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    c.doc.set_space(None);
    let shown = crate::panels::print::print_notice(&c.doc, &[ghost]);
    let both = crate::panels::print::print_notice(&c.doc, &[wire, ghost]);
    let text = shown.map(|key| c.text.render(&Message::new(key)));
    let ok = quiet.is_none()
        && shown == Some("ui.print.differs")
        && both == Some("ui.print.differs")
        && text
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains("print differently"));
    verdict(
        ok,
        format!(
            "clipped wireframe notice {quiet:?}; ghosted notice {shown:?} (\"{}\"); both {both:?}",
            text.unwrap_or_default()
        ),
    )
}

/// Turns the live plan page on and looks at it from the top, with no sheet in front: the pane
/// draws its plan from its page (the `plan_pages` setting is on only for this check).
fn show_live_plan(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.settings.plan_pages = true;
    let pane = c.active;
    let plane = c.panes[pane].plane;
    c.panes[pane].view = curva_viewport::StandardView::Top;
    c.panes[pane].camera.plan(&plane);
    let lines = c.plan_page_drawing(pane).map_or(0, |(l, _)| l.len());
    verdict(
        lines > 0,
        format!("pane {pane} draws {lines} line vertices from its plan page"),
    )
}

/// The straight lines the live plan page draws for one object, in model units: the page's
/// vertices come two to a segment, each pair carrying the object the mark came from. A sliver
/// shorter than a micrometre is not a line: the live page's coordinates are 32-bit, and clipping
/// a hatch line that passes almost exactly through the wall's end corner leaves a piece 0.0002 mm
/// long there, which the 1:50 printed plan does not have.
fn screen_segments(lines: &[curva_viewport::Vertex], source: u64) -> Vec<Segment> {
    const SHORTEST: f64 = 1e-3;
    let id = u32::try_from(source).unwrap_or(u32::MAX);
    let mut segs = Vec::new();
    for pair in lines.as_chunks::<2>().0 {
        if pair[0].object != id || pair[1].object != id {
            continue;
        }
        let a = [
            f64::from(pair[0].position[0]),
            f64::from(pair[0].position[1]),
        ];
        let b = [
            f64::from(pair[1].position[0]),
            f64::from(pair[1].position[1]),
        ];
        if (a[0] - b[0]).hypot(a[1] - b[1]) < SHORTEST {
            continue;
        }
        segs.push(Segment { a, b, source });
    }
    segs
}

/// Ph9 (item 4): in a live model view, with no sheet, the paper hatches are read as on a sheet
/// at 1:50, so the block hatch's 2.8 mm on paper is 140 mm in the model. The insulation's two
/// families are drawn too.
fn live_plan_hatch_at_1_50(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let wall = *run.ids.first().ok_or("no wall was made")?;
    let pane = c.active;
    let Some((lines, _)) = c.plan_page_drawing(pane) else {
        return Err("the pane draws no plan page".to_owned());
    };
    let segs = screen_segments(&lines, wall);
    let across = near_angle(&segs, 135.0, 0.5);
    let band = y_range(&across);
    let along = near_angle(&segs, 45.0, 0.5)
        .into_iter()
        .filter(|s| in_range(midpoint(s)[1], band))
        .collect::<Vec<_>>();
    let a = spacing(&across, 135.0);
    let b = spacing(&along, 45.0);
    let plus = near_angle(&segs, 51.34, 0.5).len();
    let minus = near_angle(&segs, 128.66, 0.5).len();
    let ok = all_near(&a, 140.0, 1.0) && all_near(&b, 140.0, 1.0) && plus > 0 && minus > 0;
    verdict(
        ok,
        format!(
            "135° {} lines {} mm apart in the model, 45° {} lines {} mm apart; insulation {plus} lines at +51.34° and {minus} at -51.34°",
            a.len() + 1,
            gaps_text(&a),
            b.len() + 1,
            gaps_text(&b),
        ),
    )
}

/// Ph10 (item 6): the live plan's lines for the first wall are the 1:50 printed plan's lines:
/// the same count in each block-hatch family, and the same spacing across the wall once the
/// sheet's paper millimetres are read at 1:50 (x50) as model millimetres.
fn live_plan_matches_print(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let wall = *run.ids.first().ok_or("no wall was made")?;
    let printed = parts(&wall_drawing(c, run, 0)?, wall);
    let pane = c.active;
    let Some((lines, _)) = c.plan_page_drawing(pane) else {
        return Err("the pane draws no plan page".to_owned());
    };
    let screen = screen_segments(&lines, wall);
    let mut said = Vec::new();
    let mut ok = true;
    for deg in [135.0_f64, 45.0] {
        let t = deg.to_radians();
        let across = [-t.sin(), t.cos()];
        let offsets = |segs: &[Segment], scale: f64| {
            let mut values: Vec<f64> = segs
                .iter()
                .filter(|s| near(angle(s), deg, 0.5))
                .map(|s| (s.a[0] * scale) * across[0] + (s.a[1] * scale) * across[1])
                .collect();
            values.sort_by(f64::total_cmp);
            values.dedup_by(|a, b| (*a - *b).abs() < 1e-2);
            gaps(&values)
        };
        // Paper at 1:50 is 50 times the model, so scale the sheet's paper millimetres by 50
        // (and the screen's model units by 1). The two sets of gaps must agree.
        let paper = offsets(&printed.segs, 50.0);
        let live = offsets(&screen, 1.0);
        let same =
            paper.len() == live.len() && paper.iter().zip(&live).all(|(a, b)| (a - b).abs() < 0.5);
        ok &= same;
        said.push(format!(
            "{deg:.0}°: printed {} lines, live {} lines, spacing {}",
            paper.len() + 1,
            live.len() + 1,
            if same { "match" } else { "differ" }
        ));
    }
    verdict(ok, said.join("; "))
}

// ---- Reading a sheet's marks ----

/// The straight lines, dots and fills (a point of each, and its colour) a sheet draws for one
/// object.
#[derive(Default)]
struct Parts {
    segs: Vec<Segment>,
    dots: Vec<[f64; 2]>,
    fills: Vec<([f64; 2], [f32; 3])>,
}

#[derive(Clone)]
struct Segment {
    a: [f64; 2],
    b: [f64; 2],
    /// The object the mark came from.
    source: u64,
}

/// What a sheet draws for one source object.
fn parts(drawing: &LayoutDrawing, source: u64) -> Parts {
    parts_of(drawing, &[source])
}

/// What a sheet draws for the source objects in `sources`.
fn parts_of(drawing: &LayoutDrawing, sources: &[u64]) -> Parts {
    let mut parts = Parts::default();
    // A hatched region is one `Mark::Hatch` (#1657, #1660); `with_strokes` makes it the lines a
    // writer draws, leaving every other mark as it is.
    for mark in &with_strokes(&drawing.page.marks) {
        match mark {
            Mark::Line {
                points, source: s, ..
            } if s.is_some_and(|id| sources.contains(&id)) => {
                let source = s.unwrap_or_default();
                // A dot is a mark of one point (or two equal ones); a longer mark, closed or
                // open, is a run of straight pieces.
                if points.len() <= 2 {
                    if let (Some(a), Some(b)) = (points.first(), points.last()) {
                        if (b[0] - a[0]).hypot(b[1] - a[1]) < 1e-6 {
                            parts.dots.push(*a);
                        } else {
                            parts.segs.push(Segment {
                                a: *a,
                                b: *b,
                                source,
                            });
                        }
                    }
                } else {
                    for w in points.windows(2) {
                        parts.segs.push(Segment {
                            a: w[0],
                            b: w[1],
                            source,
                        });
                    }
                }
            }
            Mark::Fill {
                contours,
                colour,
                source: s,
            } if s.is_some_and(|id| sources.contains(&id)) => {
                if let Some(p) = contours.first().and_then(|c| c.first()) {
                    parts.fills.push((*p, *colour));
                }
            }
            _ => {}
        }
    }
    parts
}

fn segment_length(s: &Segment) -> f64 {
    (s.b[0] - s.a[0]).hypot(s.b[1] - s.a[1])
}

/// The segment's angle in degrees, from 0 up to 180.
fn angle(s: &Segment) -> f64 {
    let mut d = (s.b[1] - s.a[1]).atan2(s.b[0] - s.a[0]).to_degrees();
    while d < 0.0 {
        d += 180.0;
    }
    while d >= 180.0 {
        d -= 180.0;
    }
    d
}

fn midpoint(s: &Segment) -> [f64; 2] {
    [(s.a[0] + s.b[0]) / 2.0, (s.a[1] + s.b[1]) / 2.0]
}

/// The shortest distance from `p` to the segment.
fn distance_to_segment(p: [f64; 2], s: &Segment) -> f64 {
    let (dx, dy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
    let length2 = dx * dx + dy * dy;
    let along = if length2 <= 0.0 {
        0.0
    } else {
        (((p[0] - s.a[0]) * dx + (p[1] - s.a[1]) * dy) / length2).clamp(0.0, 1.0)
    };
    let x = s.a[0] + along * dx;
    let y = s.a[1] + along * dy;
    (p[0] - x).hypot(p[1] - y)
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn in_range(v: f64, [lo, hi]: [f64; 2]) -> bool {
    v >= lo - 0.05 && v <= hi + 0.05
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// The segments whose angle is `deg`, within `tolerance` degrees.
fn near_angle(segs: &[Segment], deg: f64, tolerance: f64) -> Vec<Segment> {
    segs.iter()
        .filter(|s| near(angle(s), deg, tolerance))
        .cloned()
        .collect()
}

/// The lowest and highest midpoint y of the segments; `[0, 0]` when there are none.
fn y_range(segs: &[Segment]) -> [f64; 2] {
    let (lo, hi) = segs
        .iter()
        .map(|s| midpoint(s)[1])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), y| {
            (lo.min(y), hi.max(y))
        });
    if lo > hi { [0.0, 0.0] } else { [lo, hi] }
}

/// The sorted distances across a family of parallel segments at `deg`, each line once.
fn spacing(segs: &[Segment], deg: f64) -> Vec<f64> {
    let t = deg.to_radians();
    let across = [-t.sin(), t.cos()];
    let mut values: Vec<f64> = segs
        .iter()
        .map(|s| s.a[0] * across[0] + s.a[1] * across[1])
        .collect();
    values.sort_by(f64::total_cmp);
    values.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    gaps(&values)
}

fn gaps(values: &[f64]) -> Vec<f64> {
    values.windows(2).map(|w| (w[1] - w[0]).abs()).collect()
}

fn all_near(values: &[f64], target: f64, tolerance: f64) -> bool {
    !values.is_empty() && values.iter().all(|v| near(*v, target, tolerance))
}

fn gaps_text(values: &[f64]) -> String {
    if values.is_empty() {
        return "none".to_owned();
    }
    let (lo, hi) = values
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(*v), hi.max(*v))
        });
    if (hi - lo).abs() < 0.005 {
        format!("{}", round3(lo))
    } else {
        format!("{} to {}", round3(lo), round3(hi))
    }
}

/// The values of `key` over `points`, sorted and merged within `tolerance`.
fn distinct_of(points: &[[f64; 2]], key: impl Fn(&[f64; 2]) -> f64, tolerance: f64) -> Vec<f64> {
    let mut values: Vec<f64> = points.iter().map(key).collect();
    values.sort_by(f64::total_cmp);
    values.dedup_by(|a, b| (*a - *b).abs() <= tolerance);
    values
}

/// The points on the row at `y` (within `tolerance`), sorted by x.
fn row_points(points: &[[f64; 2]], y: f64, tolerance: f64) -> Vec<f64> {
    let mut xs: Vec<f64> = points
        .iter()
        .filter(|p| (p[1] - y).abs() <= tolerance)
        .map(|p| p[0])
        .collect();
    xs.sort_by(f64::total_cmp);
    xs
}
