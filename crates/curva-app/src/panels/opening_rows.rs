//! The rows of a door or window, shared by the selected opening and the command that places one:
//! its width, height, and for a window its sill, and a door's hinge and swing. Each change comes
//! back as an edit for the caller to apply to its own opening or command.

use eframe::egui;

/// The values the opening rows show, in millimetres for lengths.
pub(crate) struct OpeningRows {
    pub width_mm: f64,
    pub height_mm: f64,
    /// The sill height, for a window only.
    pub sill_mm: Option<f64>,
    /// The hinge side and its label, when the opening has a hinge to set.
    pub hinge: Option<(bool, String)>,
    /// Whether the swing is flipped, and its label.
    pub swing: Option<(bool, String)>,
}

/// A change the opening rows report.
pub(crate) enum OpeningEdit {
    Width(f64),
    Height(f64),
    Sill(f64),
    HingeRight(bool),
    SwingFlipped(bool),
}

/// Draws the opening rows, and returns the changes the user made.
pub(crate) fn draw_opening_rows(
    ui: &mut egui::Ui,
    salt: egui::Id,
    rows: &OpeningRows,
) -> Vec<OpeningEdit> {
    let mut width = rows.width_mm;
    let mut height = rows.height_mm;
    let mut sill = rows.sill_mm.unwrap_or(0.0);
    let mut hinge = rows.hinge.as_ref().map_or(false, |(on, _)| *on);
    let mut swing = rows.swing.as_ref().map_or(false, |(on, _)| *on);
    let (mut width_changed, mut height_changed, mut sill_changed) = (false, false, false);
    let (mut hinge_changed, mut swing_changed) = (false, false);

    egui::Grid::new(salt).show(ui, |ui| {
        ui.label("Width");
        let drag = egui::DragValue::new(&mut width)
            .speed(10.0)
            .range(1.0..=f64::MAX)
            .suffix(" mm");
        width_changed = ui.add(drag).changed();
        ui.end_row();

        ui.label("Height");
        let drag = egui::DragValue::new(&mut height)
            .speed(10.0)
            .range(1.0..=f64::MAX)
            .suffix(" mm");
        height_changed = ui.add(drag).changed();
        ui.end_row();

        if rows.sill_mm.is_some() {
            ui.label("Sill height");
            let drag = egui::DragValue::new(&mut sill)
                .speed(10.0)
                .range(0.0..=f64::MAX)
                .suffix(" mm");
            sill_changed = ui.add(drag).changed();
            ui.end_row();
        }

        if let Some((_, label)) = &rows.hinge {
            ui.label("Hinge");
            hinge_changed = crate::ui_kit::toggle(ui, &mut hinge, label.as_str()).changed();
            ui.end_row();
        }

        if let Some((_, label)) = &rows.swing {
            ui.label("Swing");
            swing_changed = crate::ui_kit::toggle(ui, &mut swing, label.as_str()).changed();
            ui.end_row();
        }
    });

    let mut edits = Vec::new();
    if width_changed {
        edits.push(OpeningEdit::Width(width));
    }
    if height_changed {
        edits.push(OpeningEdit::Height(height));
    }
    if sill_changed {
        edits.push(OpeningEdit::Sill(sill));
    }
    if hinge_changed {
        edits.push(OpeningEdit::HingeRight(hinge));
    }
    if swing_changed {
        edits.push(OpeningEdit::SwingFlipped(swing));
    }
    edits
}
