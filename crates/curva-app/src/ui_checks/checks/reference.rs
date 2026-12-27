//! The reference plan: a small building with walls, a door, a window and a dimension, printed as a PDF
//! at 1:50 and 1:100 and compared with stored pictures, so a change in line weights, hatches or cut lines
//! is noticed. The stair is not in it until the stair object is on main (#1549).

use super::printing::add_sheets_at;
use super::*;
use curva_document::fields::FieldContext;
use curva_viewport::print::{LayoutDrawing, PrintColour, layout_drawing_styled};

/// The pictures are written at this resolution.
const DPI: f64 = 150.0;
/// The reference pictures, one per scale, kept in the repository under tests/reference/print.
const REFERENCE: [(&str, &str); 2] = [("plan-1-50.png", "1:50"), ("plan-1-100.png", "1:100")];

pub(super) fn reference_print_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        // Four walls round a 6 m by 4 m room, each from the last one's end.
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("6000,0"),
        Step::Command("6000,4000"),
        Step::Command("0,4000"),
        Step::Command("0,0"),
        Step::Command(""),
        Step::Wait(8),
        Step::Command("door"),
        Step::Command("1500,300"),
        Step::Wait(6),
        Step::Command("window"),
        Step::Command("4500,4000"),
        Step::Wait(6),
        Step::Command("dim"),
        Step::Command("0,-800"),
        Step::Command("6000,-800"),
        Step::Command("3000,-900"),
        Step::Wait(6),
        Step::Do(
            "add the reference sheets at 1:50 and 1:100",
            add_reference_sheets,
        ),
        Step::Check("R1 the reference plan prints to a PDF", print_reference_pdf),
        Step::Check(
            "R2 the reference plans match their stored pictures",
            match_stored_pictures,
        ),
    ]
}

fn add_reference_sheets(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let scales = [("Reference 50", 0.02), ("Reference 100", 0.01)];
    add_sheets_at(c, run, "Paper", [3000.0, 2000.0, 0.0], &scales)?;
    verdict(run.ids.len() == 3, format!("{} sheet ids", run.ids.len()))
}

/// The page of sheet `number` (0 for 1:50, 1 for 1:100), as printed.
fn reference_drawing(c: &Curva, run: &UiChecks, number: usize) -> Result<LayoutDrawing, String> {
    let sheet = *run
        .ids
        .get(1 + number)
        .ok_or("the reference sheets were not added")?;
    let style = crate::styles::style_of(&c.doc, &c.panes[0]);
    layout_drawing_styled(
        &c.doc,
        sheet,
        &FieldContext::default(),
        PrintColour::Display,
        Some(&*style),
    )
    .ok_or_else(|| "the sheet has no page".to_owned())
}

fn print_reference_pdf(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let path = run.folder.join("reference.pdf");
    let layouts = run.ids.iter().skip(1).copied().collect();
    c.print(&curva_commands::PrintJob {
        layouts,
        black: false,
        to: curva_commands::PrintTo::Pdf(path.display().to_string()),
    });
    let pdf = std::fs::read(&path).map_err(debug_text)?;
    verdict(
        pdf.starts_with(b"%PDF") && pdf.len() > 1000,
        format!("reference.pdf, {} bytes", pdf.len()),
    )
}

/// Writes both plans as PNG pictures to the check's folder, and compares each with its stored picture.
/// A picture with no stored one fails, so the first run shows which pictures to keep.
fn match_stored_pictures(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference/print");
    let mut report = Vec::new();
    let mut pass = true;
    for (number, (name, label)) in REFERENCE.iter().enumerate() {
        let drawing = reference_drawing(c, run, number)?;
        let bytes = curva_viewport::print::page_png(&drawing.page, DPI)?;
        std::fs::write(run.folder.join(name), &bytes).map_err(debug_text)?;
        match std::fs::read(folder.join(name)) {
            Err(_) => {
                pass = false;
                report.push(format!(
                    "{label}: no stored picture yet, written to the check's folder"
                ));
            }
            Ok(stored) => {
                let same = bytes == stored;
                pass &= same;
                report.push(format!(
                    "{label}: {}",
                    if same { "same" } else { "different" }
                ));
            }
        }
    }
    verdict(pass, report.join("; "))
}
