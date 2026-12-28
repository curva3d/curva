//! The steps of `docs/guide/print-a-drawing.md` on a small model: two sheets from the New layout
//! window, the ticks of the Print panel, one PDF of both, one file per sheet, and the question
//! before files are replaced.

use super::*;

const SHEETS: &str = "sheets";

pub(super) fn print_steps() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a box and open the Layouts panel", |c, _, _| {
            let cube = Body::cuboid([0.0; 3], [1000.0; 3]).map_err(debug_text)?;
            c.doc.add_body(cube);
            c.open_piece(layout::Piece::Layouts);
            Ok("a box of 1 m".to_owned())
        }),
        Step::Wait(SETTLE),
        NEW_LAYOUT,
        Step::Wait(SETTLE),
        Step::Picture("new-layout.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("P1 Return makes an A3 sheet with a detail", first_sheet),
        NEW_LAYOUT,
        Step::Wait(SETTLE),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Check("P2 Escape makes nothing", |c, _, _| sheets(c, 1)),
        NEW_LAYOUT,
        Step::Wait(SETTLE),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("P3 a second sheet", |c, _, _| sheets(c, 2)),
        Step::Do("open the Print panel", |c, _, _| {
            c.open_piece(layout::Piece::Print);
            Ok("Print".to_owned())
        }),
        Step::Wait(SETTLE),
    ];
    steps.extend(ticks());
    steps.extend(files());
    steps
}

const NEW_LAYOUT: Step = Step::Do("New layout", |c, _, _| {
    c.frames.layouts_ui.new_sheet.open = true;
    Ok("the window opens".to_owned())
});

fn ticks() -> Vec<Step> {
    vec![
        Step::Picture("print-panel.png"),
        Step::Check("P4 every sheet starts ticked", |c, _, _| ticked(c, 2)),
        Step::Click(Spot::Noted("print", "none", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("P5 None clears them", |c, _, _| ticked(c, 0)),
        Step::Click(Spot::Noted("print", "all", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("P6 All ticks them", |c, _, _| ticked(c, 2)),
    ]
}

fn files() -> Vec<Step> {
    vec![
        Step::Do("an empty folder", |_, _, run| {
            let folder = run.folder.join(SHEETS);
            std::fs::create_dir_all(&folder).map_err(debug_text)?;
            for file in std::fs::read_dir(&folder).map_err(debug_text)? {
                std::fs::remove_file(file.map_err(debug_text)?.path()).map_err(debug_text)?;
            }
            Ok("emptied".to_owned())
        }),
        PRINT_EACH,
        Step::Wait(SETTLE),
        Step::Check("P7 one file per sheet, without a question", |c, _, run| {
            let written = written(run)?;
            let asks = c.print_panel.asks_to_replace();
            verdict(
                !asks && written == ["Page 1.pdf: PDF", "Page 2.pdf: PDF"],
                format!("asks {asks}, {written:?}"),
            )
        }),
        Step::Do("mark one of the files", |_, _, run| {
            let file = run.folder.join(SHEETS).join("Page 1.pdf");
            std::fs::write(file, "mine").map_err(debug_text)?;
            Ok("Page 1.pdf holds other words".to_owned())
        }),
        PRINT_EACH,
        Step::Wait(SETTLE),
        Step::Picture("replace.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("P8 Cancel leaves the files", |_, _, run| {
            let written = written(run)?;
            verdict(
                written == ["Page 1.pdf: other", "Page 2.pdf: PDF"],
                format!("{written:?}"),
            )
        }),
        PRINT_EACH,
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("replace files", "first", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("P9 Replace writes them again", |_, _, run| {
            let written = written(run)?;
            verdict(
                written == ["Page 1.pdf: PDF", "Page 2.pdf: PDF"],
                format!("{written:?}"),
            )
        }),
    ]
}

/// Prints both sheets as their own files, as choosing the folder does.
const PRINT_EACH: Step = Step::Do("print one file per sheet", |c, _, run| {
    let folder = run.folder.join(SHEETS);
    let job = curva_commands::PrintJob {
        changed_only: false,
        layouts: c.doc.layouts().iter().map(|sheet| sheet.id).collect(),
        colour: curva_commands::JobColour::Colour,
        output: Default::default(),
        to: curva_commands::PrintTo::PdfEachSheet(String::new()),
    };
    c.each_sheet_folder(job, folder);
    Ok("the folder is chosen".to_owned())
});

fn first_sheet(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let sheet = c.doc.layouts().first().ok_or("no sheet")?;
    let details = sheet.details.len();
    verdict(
        sheet.size == [420.0, 297.0] && details == 1 && c.open_layout() == Some(sheet.id),
        format!("{} {:?}, {details} detail", sheet.name, sheet.size),
    )
}

fn sheets(c: &Curva, wanted: usize) -> Result<String, String> {
    let count = c.doc.layouts().len();
    verdict(count == wanted, format!("{count} sheets"))
}

fn ticked(c: &Curva, wanted: usize) -> Result<String, String> {
    let count = c.print_panel.ticked();
    verdict(count == wanted, format!("{count} ticked"))
}

/// The files in the folder, by name, and whether each is a PDF.
fn written(run: &UiChecks) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for file in std::fs::read_dir(run.folder.join(SHEETS)).map_err(debug_text)? {
        let file = file.map_err(debug_text)?;
        let pdf = std::fs::read(file.path())
            .map_err(debug_text)?
            .starts_with(b"%PDF");
        let kind = if pdf { "PDF" } else { "other" };
        found.push(format!("{}: {kind}", file.file_name().display()));
    }
    found.sort();
    Ok(found)
}
