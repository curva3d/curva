//! The clipboard checks: copy and paste inside Curva. None of them writes the Windows clipboard.

use super::*;

// ---- Check 8: clipboard (Curva's own copy and paste; the Windows clipboard is not written) ----

/// Copy into Curva's clipboard, then the paste a Ctrl+V gives when the clipboard holds Curva's mark.
/// The copy's Windows-clipboard write (`ctx.copy_text`) is left out so the owner's clipboard is not
/// replaced; the paste itself reads nothing from the system.
pub(super) fn clipboard() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a line and select it", add_line),
        Step::Do("note the object count", note_count),
        Step::Do(
            "copy into Curva's clipboard, without the Windows write",
            copy_internal,
        ),
        Step::Wait(3),
        Step::Do(
            "send the paste a Ctrl+V gives when the clipboard holds Curva's mark",
            paste_mark,
        ),
        Step::Wait(6),
        Step::Check(
            "8a Ctrl+V pastes one object of the same kind and bounds",
            pasted_copy,
        ),
        Step::Picture("clipboard-pasted.png"),
        Step::Wait(2),
    ]
}

pub(super) fn copy_internal(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    // The same step the Copy shortcut takes before it writes the mark to the system clipboard.
    let shapes: Vec<_> = c
        .selected_shapes()
        .into_iter()
        .map(|(id, shape)| (shape, c.doc.layer_of(id), c.doc.copy_memory_of(id)))
        .collect();
    let copied = shapes.len();
    c.clipboard = shapes;
    Ok(format!("{copied} object copied into Curva's clipboard"))
}

pub(super) fn paste_mark(
    _c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    run.timed
        .push((0, egui::Event::Paste(crate::CLIPBOARD_MARK.to_owned())));
    Ok("paste event sent".to_owned())
}

pub(super) fn pasted_copy(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let Some((kind, bounds)) = c
        .clipboard
        .first()
        .map(|entry| (std::mem::discriminant(&entry.0), entry.0.bounds()))
    else {
        return Err("Curva's clipboard is empty".to_owned());
    };
    let objects = c.doc.state().objects.len();
    let Some(last) = c.doc.state().objects.last() else {
        return Err("no object in the model".to_owned());
    };
    let same_kind = std::mem::discriminant(&last.shape) == kind;
    let same_bounds = last.shape.bounds() == bounds;
    let typed = c.typed.clone();
    verdict(
        objects == run.count + 1 && same_kind && same_bounds && typed.is_empty(),
        format!(
            "objects {objects} (was {}); same kind {same_kind}; same bounds {same_bounds}; command line {typed:?}",
            run.count
        ),
    )
}

// ---- Wall and Door, probed: is anything still drawn as a preview once they are placed? ----

/// What the viewport would draw now and what is running, as one line: the probe the wall checks read.
pub(super) fn probe_line(c: &Curva, ui: &egui::Ui) -> String {
    let aim = c.last_aim;
    let bodies = c.processor.preview_bodies(&c.doc, aim, &c.typed).len();
    let curves = c.processor.preview(&c.doc, aim, &c.typed).len();
    let replaces = c.processor.preview_replaces(&c.doc, aim, &c.typed).len();
    format!(
        "running {}, preview bodies {bodies}, preview curves {curves}, replaces {replaces}, ghosted bodies {}, ghosted corners {}, origin {:?}, objects {}, selected {}, real pointer {:?}, over pane {:?}, aim {aim:?}",
        c.processor.is_running(),
        c.ghosted.0.len(),
        c.ghosted.1.len(),
        c.drawing.origin,
        c.doc.state().objects.len(),
        c.doc.selection().len(),
        ui.input(|input| input.pointer.latest_pos()),
        c.mouse.over,
    )
}

pub(super) fn probe(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    Ok(probe_line(c, ui))
}
