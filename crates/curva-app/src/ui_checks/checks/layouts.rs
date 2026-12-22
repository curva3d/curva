//! The layout checks: the floating Layouts panel closed and folded, and the sheets it opens.

use super::*;

// ---- Check 1 (the step 1 layouts check, unchanged in what it tests) ----

/// The floating Layouts panel: its close cross and hide V, each pressed with the release in the press
/// frame and one frame later. This is the check that did not reproduce the owner's fault.
pub(super) fn layouts(options: &Options) -> Vec<Step> {
    let mut steps = vec![Step::Start];
    if !options.saved_layout {
        // The saved layout already has Layouts open, so it is opened here only for the standard one.
        steps.push(Step::Do("open Layouts", open_layouts));
    }
    steps.push(Step::Settle);
    if options.first_sheet {
        steps.push(Step::Do("show the first sheet", first_sheet));
    }
    steps.push(Step::Wait(SETTLE));
    steps.extend([
        Step::Picture("R1-before.png"),
        Step::Click(Spot::Layouts(Target::Close), true),
        Step::Check(
            "R1 close cross, press and release in one frame",
            layouts_closed,
        ),
        Step::Do("reopen Layouts", open_layouts),
        Step::Wait(SETTLE),
        Step::Picture("R2-before.png"),
        Step::Click(Spot::Layouts(Target::Fold), false),
        Step::Check("R2 hide V, release one frame later", layouts_folded),
        Step::Do("reopen Layouts", open_layouts),
        Step::Wait(SETTLE),
        Step::Picture("R3-before.png"),
        Step::Click(Spot::Layouts(Target::Close), false),
        Step::Check("R3 close cross, release one frame later", layouts_closed),
        Step::Do("reopen Layouts", open_layouts),
        Step::Wait(SETTLE),
        Step::Picture("R4-before.png"),
        Step::Click(Spot::Layouts(Target::Fold), true),
        Step::Check("R4 hide V, press and release in one frame", layouts_folded),
    ]);
    steps
}

pub(super) fn open_layouts(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    c.open_piece(layout::Piece::Layouts);
    Ok("opened the way the Layouts command opens it".to_owned())
}

/// The model's first sheet, open.
pub(super) fn first_sheet(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    // In a model without one, as where the checks run without a drawing, a new one.
    let first = c.doc.layouts().first().map(|sheet| sheet.id);
    let sheet = match first {
        Some(sheet) => sheet,
        None => {
            let a3 = curva_document::layouts::paper_size("A3").ok_or("no A3")?;
            c.doc.add_layout("Sheet".to_owned(), a3, true)
        }
    };
    c.go_to_space(Some(sheet));
    Ok(format!(
        "sheet {sheet} shown; {} objects in the model",
        c.doc.state().objects.len()
    ))
}

pub(super) fn layouts_closed(
    c: &mut Curva,
    ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let placed = c.layout.panel_of(layout::Piece::Layouts).is_some();
    let closed = c.layout.closed.contains(&layout::Piece::Layouts);
    verdict(
        !placed && closed,
        format!(
            "still placed: {placed}; in closed list: {closed}; pixels_per_point {}",
            ui.ctx().pixels_per_point()
        ),
    )
}

pub(super) fn layouts_folded(
    c: &mut Curva,
    ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let place = c
        .layout
        .panel_of(layout::Piece::Layouts)
        .and_then(|panel| c.layout.place(panel));
    let placed = place.is_some();
    let hidden = place.is_some_and(|place| c.layout.is_tucked(place));
    verdict(
        hidden,
        format!(
            "placed: {placed}; hidden: {hidden}; pixels_per_point {}",
            ui.ctx().pixels_per_point()
        ),
    )
}
