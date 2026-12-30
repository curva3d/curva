//! The print checks: what a sheet's details print, and the PDF `Print` writes (#1186).

use super::*;
use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
use curva_document::drawing::{Mark, with_strokes};
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_viewport::print::{LayoutDrawing, PrintColour, layout_drawing_styled, layout_page};

// ---- Check: clipped and shaded details in print ----

/// A 1000 mm box with a line under it and two above, on three sheets: a Wireframe detail, a Shaded
/// one, and a Shaded one a clipping plane cuts across the middle of the box. The three are printed
/// to one PDF, which a person can open beside the screen.
pub(super) fn print_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add the box, the lines and three sheets", add_print_sheets),
        Step::Check(
            "Pr1 a wireframe detail prints the line under the box",
            wireframe_shows_all,
        ),
        Step::Check(
            "Pr2 a shaded detail leaves out the line the box hides",
            shaded_hides,
        ),
        Step::Check(
            "Pr3 a clipped detail prints only the kept side and fills the cut",
            clipped_keeps,
        ),
        Step::Check("Pr4 the three sheets print to a PDF", print_to_pdf),
    ]
}

/// The box, the line under it, the line above the side the plane cuts away, and the line above
/// the side it keeps: their ids go in `run.ids`, then the three sheets'.
fn add_print_sheets(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let cube = Body::cuboid([0.0; 3], [1000.0; 3]).map_err(debug_text)?;
    let block = c.doc.add_body(cube);
    let mut ids = vec![block];
    for (from, to) in [
        ([100.0, 500.0, -500.0], [900.0, 500.0, -500.0]),
        ([200.0, 500.0, 1200.0], [200.0, 600.0, 1200.0]),
        ([800.0, 500.0, 1200.0], [800.0, 600.0, 1200.0]),
    ] {
        ids.push(c.doc.add(Curve::line(from, to).map_err(debug_text)?));
    }
    let paper = curva_document::layouts::paper_size("A4").ok_or("no A4 paper")?;
    let mut frames = Vec::new();
    for (name, display) in [
        ("Wireframe", "Wireframe"),
        ("Shaded", "Shaded"),
        ("Clipped", "Shaded"),
    ] {
        let sheet = c.doc.add_layout(name.to_owned(), paper, true);
        c.doc.set_space(Some(sheet));
        let corners = vec![
            [50.0, 50.0, 0.0],
            [150.0, 50.0, 0.0],
            [150.0, 150.0, 0.0],
            [50.0, 150.0, 0.0],
        ];
        let frame = c
            .doc
            .add(Curve::polyline(corners, true).map_err(debug_text)?);
        c.doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [500.0, 500.0, 0.0],
                distance: 4000.0,
                scale: Some(0.05),
                display: display.to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        c.doc.set_space(None);
        ids.push(sheet);
        frames.push(frame);
    }
    // A plane across the box at x = 500, cutting the third detail and keeping the side towards +X.
    let across = vec![
        [500.0, -100.0, -600.0],
        [500.0, 1100.0, -600.0],
        [500.0, 1100.0, 1400.0],
        [500.0, -100.0, 1400.0],
    ];
    let plane = c
        .doc
        .add(Curve::polyline(across, true).map_err(debug_text)?);
    c.doc.add_clipping_plane(ClippingPlane {
        frame: plane,
        flipped: false,
        views: vec![ClipView::Detail(frames[2])],
        section: SectionFill::Solid([1.0, 0.0, 0.0]),
        hatch: None,
    });
    if c.doc
        .plane_cut_of(plane)
        .is_some_and(|cut| cut.keep[0] < 0.0)
    {
        c.doc
            .change_clipping_plane(plane, |clip| clip.flipped = true);
    }
    run.ids = ids;
    Ok("box, three lines, three sheets and a clipping plane added".to_owned())
}

/// The marks sheet `number` (0 to 2) prints.
fn marks_of_sheet(c: &Curva, run: &UiChecks, number: usize) -> Result<Vec<Mark>, String> {
    let sheet = *run.ids.get(4 + number).ok_or("the sheets were not added")?;
    let fields = FieldContext::default();
    layout_page(&c.doc, sheet, &fields, PrintColour::Display)
        .map(|page| page.marks)
        .ok_or_else(|| "the sheet has no page".to_owned())
}

/// Which of the box and the three lines print as lines, in that order.
fn printed_of(marks: &[Mark], ids: &[u64]) -> [bool; 4] {
    std::array::from_fn(|i| {
        marks
            .iter()
            .any(|mark| matches!(mark, Mark::Line { source, .. } if *source == ids.get(i).copied()))
    })
}

fn wireframe_shows_all(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let found = printed_of(&marks_of_sheet(c, run, 0)?, &run.ids);
    verdict(
        found == [true; 4],
        format!("box, line under, line cut side, line kept side printed: {found:?}"),
    )
}

fn shaded_hides(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let found = printed_of(&marks_of_sheet(c, run, 1)?, &run.ids);
    verdict(
        found == [true, false, true, true],
        format!("box, line under, line cut side, line kept side printed: {found:?}"),
    )
}

fn clipped_keeps(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let marks = marks_of_sheet(c, run, 2)?;
    let found = printed_of(&marks, &run.ids);
    let filled = marks.iter().any(
        |mark| matches!(mark, Mark::Fill { source, .. } if *source == run.ids.first().copied()),
    );
    verdict(
        found == [true, false, false, true] && filled,
        format!(
            "box, line under, line cut side, line kept side printed: {found:?}; cut face filled {filled}"
        ),
    )
}

fn print_to_pdf(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let layouts = run
        .ids
        .get(4..)
        .ok_or("the sheets were not added")?
        .to_vec();
    pdf_of(c, run, "print-details.pdf", layouts)
}

/// Prints `layouts` to the PDF `name` in the check's folder, as `ExportPDF` does.
fn pdf_of(c: &mut Curva, run: &UiChecks, name: &str, layouts: Vec<u64>) -> Result<String, String> {
    let path = run.folder.join(name);
    c.print(&curva_commands::PrintJob {
        layouts,
        colour: curva_commands::JobColour::Colour,
        output: Default::default(),
        to: curva_commands::PrintTo::Pdf(path.display().to_string()),
    });
    let pdf = std::fs::read(&path).map_err(debug_text)?;
    verdict(
        pdf.starts_with(b"%PDF") && pdf.len() > 1000,
        format!("{name}, {} bytes", pdf.len()),
    )
}

// ---- Check: a wall's plan in print ----

/// A wall made by its command, on two plan sheets (1:50 and 1:100) cut 1200 mm up, printed to one
/// PDF. What the wall's plan draws is counted, so that a plan which stops printing its hatch shows.
pub(super) fn plan_print_check() -> Vec<Step> {
    plan_print_steps(add_plan_sheets)
}

/// The same plan check with its sheets' details drawn in Paper. Their cut fills and hatches print
/// as in Shaded: the display only chooses between edges and hidden lines.
pub(super) fn paper_plan_print_check() -> Vec<Step> {
    plan_print_steps(add_paper_plan_sheets)
}

fn plan_print_steps(
    add_sheets: fn(&mut Curva, &egui::Ui, &mut UiChecks) -> Result<String, String>,
) -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        // A second wall from the first one's end, so the plan shows a corner join (its pictures
        // are for looking at by eye; the checks below read the last wall).
        Step::Command("wall"),
        Step::Command("5000,0"),
        Step::Command("5000,3000"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("add plan sheets at 1:50 and 1:100", add_sheets),
        Step::Check("Pl1 the wall prints on both plans", wall_on_both_plans),
        Step::Check(
            "Pl2 every material of the wall's plan has a hatch",
            all_hatched,
        ),
        Step::Check("Pl3 the two plans print to a PDF", print_plans_to_pdf),
        Step::Check("Pl5 the two plans write PNG pictures", plans_to_png),
        // A door on the wall, on the room's side: its open leaf and swing are the plan's marks (#987).
        Step::Command("door"),
        Step::Command("1500,300"),
        Step::Wait(6),
        Step::Check("Pl4 the door's open leaf and swing print", door_on_the_plan),
    ]
}

fn add_plan_sheets(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    add_sheets_shown(c, ui, run, "Wireframe")
}

fn add_paper_plan_sheets(
    c: &mut Curva,
    ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    add_sheets_shown(c, ui, run, "Paper")
}

// ---- Checks: a joint at 1:50, 1:100 and 1:20, for the corner pictures (#1399) ----

/// The sheets of a joint, at 1:50, 1:100 and 1:20.
const JOINT_SCALES: [(&str, f64); 3] = [("Plan 50", 0.02), ("Plan 100", 0.01), ("Plan 20", 0.05)];

/// An L joint: two walls meeting at (5000, 0), for the pictures.
pub(super) fn joint_l_check() -> Vec<Step> {
    joint_steps(
        &[
            "wall",
            "0,0",
            "5000,0",
            "",
            "wall",
            "5000,0",
            "5000,3000",
            "",
        ],
        add_joint_l_sheets,
    )
}

/// A T joint: a short wall standing on the middle of a long one, at (3000, 0), for the pictures.
pub(super) fn joint_t_check() -> Vec<Step> {
    joint_steps(
        &[
            "wall",
            "0,0",
            "6000,0",
            "",
            "wall",
            "3000,0",
            "3000,2000",
            "",
        ],
        add_joint_t_sheets,
    )
}

/// Two walls end to end with no overlap: the shared end is a butt joint, for the pictures.
pub(super) fn joint_butt_check() -> Vec<Step> {
    joint_steps(
        &["wall", "0,0", "5000,0", "", "wall", "5000,0", "10000,0", ""],
        add_joint_butt_sheets,
    )
}

fn joint_steps(
    commands: &[&'static str],
    add_sheets: fn(&mut Curva, &egui::Ui, &mut UiChecks) -> Result<String, String>,
) -> Vec<Step> {
    let mut steps = vec![Step::Start, Step::Settle];
    steps.extend(commands.iter().map(|command| Step::Command(command)));
    steps.push(Step::Wait(6));
    steps.push(Step::Do(
        "add plan sheets at 1:50, 1:100 and 1:20",
        add_sheets,
    ));
    steps.push(Step::Check(
        "J1 the joint's three plans write PNG pictures",
        joint_pictures,
    ));
    steps
}

fn add_joint_l_sheets(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    add_joint_sheets(c, ui, run, [5000.0, 0.0, 0.0])
}

fn add_joint_t_sheets(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    add_joint_sheets(c, ui, run, [3000.0, 0.0, 0.0])
}

fn add_joint_butt_sheets(
    c: &mut Curva,
    ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    add_joint_sheets(c, ui, run, [5000.0, 0.0, 0.0])
}

/// The joint's sheets in Paper, each looking at `target`.
fn add_joint_sheets(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
    target: [f64; 3],
) -> Result<String, String> {
    let wall = add_sheets_at(c, run, "Paper", target, &JOINT_SCALES)?;
    Ok(format!("last wall {wall}, three plan sheets"))
}

/// Writes the joint's three plans as PNG pictures at 300 dpi, named by scale, for looking at by eye.
fn joint_pictures(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let mut written = Vec::new();
    for (number, label) in ["1-50", "1-100", "1-20"].into_iter().enumerate() {
        let drawing = plan_drawing(c, run, number)?;
        let bytes = curva_viewport::print::page_png(&drawing.page, 300.0)?;
        let name = format!("join-{label}.png");
        std::fs::write(run.folder.join(&name), &bytes).map_err(debug_text)?;
        written.push(format!("{name}, {} bytes", bytes.len()));
    }
    verdict(written.len() == 3, written.join("; "))
}

/// Writes both plans as PNG pictures at 300 dpi to the check's folder, for looking at by eye.
fn plans_to_png(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let mut written = Vec::new();
    for (number, name) in [(0, "plan-1-50.png"), (1, "plan-1-100.png")] {
        let drawing = plan_drawing(c, run, number)?;
        let bytes = curva_viewport::print::page_png(&drawing.page, 300.0)?;
        std::fs::write(run.folder.join(name), &bytes).map_err(debug_text)?;
        written.push(format!("{name}, {} bytes", bytes.len()));
    }
    verdict(written.len() == 2, written.join("; "))
}

/// The wall is the last object; its id and the two sheets' go in `run.ids`. The sheets' details
/// draw as `display` says.
fn add_sheets_shown(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
    display: &str,
) -> Result<String, String> {
    let wall = add_sheets_at(
        c,
        run,
        display,
        [2500.0, 0.0, 0.0],
        &[("Plan 50", 0.02), ("Plan 100", 0.01)],
    )?;
    Ok(format!("wall {wall}, two plan sheets"))
}

/// Adds one A4 plan sheet per `scales` entry, each looking down at `target`, after the last object
/// (its id is the first of `run.ids`, then the sheets). Returns that object's id.
fn add_sheets_at(
    c: &mut Curva,
    run: &mut UiChecks,
    display: &str,
    target: [f64; 3],
    scales: &[(&str, f64)],
) -> Result<u64, String> {
    let wall = c.doc.state().objects.last().ok_or("no wall was made")?.id;
    let paper = curva_document::layouts::paper_size("A4").ok_or("no A4 paper")?;
    run.ids = vec![wall];
    for &(name, scale) in scales {
        let sheet = c.doc.add_layout(name.to_owned(), paper, true);
        c.doc.set_space(Some(sheet));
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
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target,
                distance: 8000.0,
                scale: Some(scale),
                display: display.to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        c.doc.set_space(None);
        let level = vec![
            [-1000.0, -2000.0, 1200.0],
            [6000.0, -2000.0, 1200.0],
            [6000.0, 2000.0, 1200.0],
            [-1000.0, 2000.0, 1200.0],
        ];
        let plane = c.doc.add(Curve::polyline(level, true).map_err(debug_text)?);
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
        run.ids.push(sheet);
    }
    Ok(wall)
}

/// Plan sheet `number` (0 or 1) as it prints.
fn plan_drawing(c: &Curva, run: &UiChecks, number: usize) -> Result<LayoutDrawing, String> {
    let sheet = *run.ids.get(1 + number).ok_or("the sheets were not added")?;
    let fields = FieldContext::default();
    // The cut lines take the same style as the screen's plan of the first pane, from one function.
    let style = crate::styles::style_of(&c.doc, &c.panes[0]);
    layout_drawing_styled(&c.doc, sheet, &fields, PrintColour::Display, Some(&*style))
        .ok_or_else(|| "the sheet has no page".to_owned())
}

/// How many lines and fills the wall prints.
fn wall_marks(drawing: &LayoutDrawing, wall: Option<&u64>) -> (usize, usize) {
    let wall = wall.copied();
    // A hatched region (a door's swing among them) is one `Mark::Hatch` since #1657/#1660;
    // `with_strokes` makes it the lines a writer draws.
    let marks = with_strokes(&drawing.page.marks);
    let lines = marks
        .iter()
        .filter(|mark| matches!(mark, Mark::Line { source, .. } if *source == wall))
        .count();
    let fills = marks
        .iter()
        .filter(|mark| matches!(mark, Mark::Fill { source, .. } if *source == wall))
        .count();
    (lines, fills)
}

fn wall_on_both_plans(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let (near_lines, near_fills) = wall_marks(&plan_drawing(c, run, 0)?, run.ids.first());
    let (far_lines, far_fills) = wall_marks(&plan_drawing(c, run, 1)?, run.ids.first());
    verdict(
        near_lines > 0 && far_lines > 0,
        format!(
            "1:50: {near_lines} lines and {near_fills} fills; 1:100: {far_lines} lines and {far_fills} fills"
        ),
    )
}

/// The door is the last object. Its plan must print an open leaf and a swing, which are lines
/// the wall's cut does not have, and print them again to the PDF.
fn door_on_the_plan(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let door = c.doc.state().objects.last().ok_or("no door was made")?.id;
    let (leaf, swing) = door_leaf_and_swing(&plan_drawing(c, run, 0)?, door, 50.0);
    let (far_leaf, far_swing) = door_leaf_and_swing(&plan_drawing(c, run, 1)?, door, 100.0);
    verdict(
        leaf && swing && far_leaf && far_swing,
        format!(
            "door {door}: 1:50 leaf {leaf}, swing {swing}; 1:100 leaf {far_leaf}, swing {far_swing}"
        ),
    )
}

/// Whether a door's plan prints its closed leaf and its swing, in paper millimetres. A leaf 900 mm
/// wide is `900 / denominator` across on paper: its outline must close on itself and be about that
/// wide. Its swing is a quarter turn of that radius, so its line must be most of that arc long.
fn door_leaf_and_swing(drawing: &LayoutDrawing, door: u64, denominator: f64) -> (bool, bool) {
    let width = 900.0 / denominator;
    let mut leaf = false;
    let mut swing = false;
    for mark in &drawing.page.marks {
        let Mark::Line { points, source, .. } = mark else {
            continue;
        };
        if *source != Some(door) || points.len() < 2 {
            continue;
        }
        let length: f64 = points
            .windows(2)
            .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
            .sum();
        let first = points[0];
        let last = points[points.len() - 1];
        let closes = (first[0] - last[0]).abs() < 0.01 && (first[1] - last[1]).abs() < 0.01;
        let (lo, hi) = points.iter().fold(
            ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
            |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1])],
                    [hi[0].max(p[0]), hi[1].max(p[1])],
                )
            },
        );
        let across = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        if closes && (0.6 * width..=1.2 * width).contains(&across) {
            leaf = true;
        }
        if length >= 0.8 * std::f64::consts::FRAC_PI_2 * width {
            swing = true;
        }
    }
    (leaf, swing)
}

fn all_hatched(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let unhatched = plan_drawing(c, run, 0)?.unhatched;
    verdict(
        unhatched.is_empty(),
        format!("materials with no hatch: {unhatched:?}"),
    )
}

fn print_plans_to_pdf(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let layouts = run
        .ids
        .get(1..)
        .ok_or("the sheets were not added")?
        .to_vec();
    pdf_of(c, run, "print-plans.pdf", layouts)
}

/// The plan of the sample house, drawn on the screen from its page and saved beside the PDF page of
/// the same cut (live-plans spec §2). The setting is on only for this check.
pub(super) fn plan_view_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Command("wall"),
        Step::Command("5000,0"),
        Step::Command("5000,3000"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("show the pane's plan from its page", show_plan_page),
        Step::Settle,
        Step::Check(
            "Pv1 the plan's page is drawn on the screen",
            plan_page_on_screen,
        ),
        Step::Do("save the screen's picture of the plan", save_screen_plan),
        Step::Settle,
        Step::Do("add plan sheets at 1:50 and 1:100", add_plan_sheets),
        Step::Check(
            "Pv2 the PDF page of the same plan writes a PNG",
            pdf_plan_png,
        ),
    ]
}

pub(super) fn show_plan_page(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    c.settings.plan_pages = true;
    let pane = c.active;
    let plane = c.panes[pane].plane;
    c.panes[pane].view = curva_viewport::StandardView::Top;
    c.panes[pane].camera.plan(&plane);
    verdict(
        c.plan_page_drawing(pane).is_some(),
        format!("pane {pane} is a top view with its plan page"),
    )
}

fn plan_page_on_screen(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let lines = c
        .plan_page_drawing(c.active)
        .map_or(0, |(lines, _)| lines.len());
    verdict(
        lines > 0,
        format!("{lines} line vertices drawn from the page"),
    )
}

fn save_screen_plan(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let _ = c;
    run.snapshot(ui.ctx(), "plan-view-screen.png");
    verdict(true, "plan-view-screen.png requested".to_string())
}

fn pdf_plan_png(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let drawing = plan_drawing(c, run, 0)?;
    let bytes = curva_viewport::print::page_png(&drawing.page, 300.0)?;
    std::fs::write(run.folder.join("plan-view-pdf.png"), &bytes).map_err(debug_text)?;
    verdict(true, format!("plan-view-pdf.png, {} bytes", bytes.len()))
}
