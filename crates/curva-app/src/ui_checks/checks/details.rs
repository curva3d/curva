//! The detail checks: a detail on a sheet is copied and deleted, and the copy is undone, with a
//! picture at each step. Run with `--ui-checks <folder>` and the check name `details`.

use super::*;
use curva_document::layouts::Detail;

/// The frame and the sheet, in `run.ids`: the detail's frame first, then the sheet.
pub(super) fn details_steps() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a sheet with one detail", add_sheet_with_detail),
        Step::Wait(SETTLE),
        Step::Picture("D1-sheet.png"),
        Step::Check("D1 the sheet has one detail", one_detail),
        Step::Do("select the detail's frame", select_frame),
        Step::Command("Copy"),
        Step::Command("0,0"),
        Step::Command("50000,0"),
        Step::Command(""),
        Step::Wait(SETTLE),
        Step::Do("select the copy", select_copy),
        Step::Picture("D2-copied.png"),
        Step::Check("D2 the copy of the frame is a detail too", two_details),
        Step::Command("Delete"),
        Step::Wait(SETTLE),
        Step::Picture("D3-deleted.png"),
        Step::Check("D3 deleting the copy takes its detail", one_detail),
        Step::Command("Undo"),
        Step::Wait(SETTLE),
        Step::Picture("D4-undone.png"),
        Step::Check("D4 undo brings the copy's detail back", two_details),
    ]
}

fn add_sheet_with_detail(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let paper = curva_document::layouts::paper_size("A3").ok_or("no A3 paper")?;
    let sheet = c.doc.add_layout("Details".to_owned(), paper, true);
    c.doc.set_space(Some(sheet));
    let outline = curva_kernel::Curve::polyline(
        vec![
            [10.0, 10.0, 0.0],
            [120.0, 10.0, 0.0],
            [120.0, 80.0, 0.0],
            [10.0, 80.0, 0.0],
        ],
        true,
    )
    .map_err(debug_text)?;
    let frame = c.doc.add(outline);
    c.doc.add_detail(
        sheet,
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(0.02),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    run.ids = vec![frame, sheet];
    Ok(format!("frame {frame} on sheet {sheet}"))
}

fn sheet_of(run: &UiChecks) -> Result<u64, String> {
    run.ids.get(1).copied().ok_or_else(|| "no sheet yet".to_owned())
}

fn one_detail(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let count = c.doc.details_on(sheet_of(run)?).len();
    verdict(count == 1, format!("{count} details on the sheet"))
}

fn two_details(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let count = c.doc.details_on(sheet_of(run)?).len();
    verdict(count == 2, format!("{count} details on the sheet"))
}

fn select_frame(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let frame = *run.ids.first().ok_or("no frame yet")?;
    c.doc.select(&[frame]);
    Ok(format!("selected frame {frame}"))
}

/// The detail's copy: the sheet's detail whose frame is not the original.
fn select_copy(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let original = *run.ids.first().ok_or("no frame yet")?;
    let copy = c
        .doc
        .details_on(sheet_of(run)?)
        .into_iter()
        .map(|(detail, _)| detail.frame)
        .find(|frame| *frame != original)
        .ok_or("no copy of the detail on the sheet")?;
    c.doc.select(&[copy]);
    Ok(format!("selected copy {copy}"))
}
