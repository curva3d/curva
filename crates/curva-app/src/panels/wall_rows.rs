//! The wall rows of the Properties panel and of the wall command: one set of rows for a wall's
//! style, thickness, height, alignment, base offset and flip. Each change comes back as an edit,
//! which the caller applies: to the selected wall, or as an answer to the command.

use crate::*;
use curva_architecture::wall_types::wall_types;
use curva_architecture::walls::Alignment;

/// The values of the wall rows, as the selected wall or the wall command gives them. Each row's
/// value is in the units the panel shows: millimetres for lengths.
pub(crate) struct WallRows {
    /// The style's name, or `None` when the wall has none.
    pub style: Option<String>,
    /// The total thickness in millimetres, or `None` when no layers set it.
    pub thickness_mm: Option<f64>,
    /// The wall's own single layer in millimetres, when it has one: only then is the total typed.
    pub own_layer_mm: Option<f64>,
    pub height_mm: f64,
    /// Whether a level above sets the height, so the row only reads it.
    pub height_by_level: bool,
    pub alignment: Alignment,
    pub base_offset_mm: f64,
    /// The command's Offset, in millimetres, which moves its drawn line. `None` for a selected wall.
    pub offset_mm: Option<f64>,
    /// How the Flip row shows: not at all, as a button that flips a selected wall's layers, or as
    /// the command's switch with its current value.
    pub flip: FlipRow,
}

/// How the shared rows show Flip.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlipRow {
    Hidden,
    Button,
    Switch(bool),
}

/// A change the shared rows report, for the caller to apply to its own wall or command.
pub(crate) enum WallEdit {
    Style(String),
    Thickness(f64),
    Height(f64),
    Alignment(Alignment),
    BaseOffset(f64),
    Offset(f64),
    /// The Flip button: swap a selected wall's layers over.
    Flip,
    /// The command's Flip switch, set to a value.
    SetFlip(bool),
}

/// Draws the wall rows in the command's order: Style, Total thickness, Height, Alignment and Base
/// offset. Returns what the user changed; the caller applies it.
pub(crate) fn draw_wall_rows(ui: &mut egui::Ui, salt: egui::Id, rows: &WallRows) -> Vec<WallEdit> {
    let style_text = rows.style.clone().unwrap_or_else(|| "—".to_owned());
    let mut thickness = rows.own_layer_mm.or(rows.thickness_mm).unwrap_or(0.0);
    let mut height = rows.height_mm;
    let mut offset = rows.base_offset_mm;
    let mut command_offset = rows.offset_mm.unwrap_or(0.0);
    let mut flip_switch = match rows.flip {
        FlipRow::Switch(on) => Some(on),
        _ => None,
    };
    let (mut thickness_changed, mut height_changed, mut offset_changed) = (false, false, false);
    let (mut offset_move_changed, mut flip_clicked, mut flip_switch_changed) =
        (false, false, false);
    let mut style_pick: Option<String> = None;
    let mut alignment_pick: Option<Alignment> = None;

    egui::Grid::new(salt).show(ui, |ui| {
        style_pick = style_row(ui, salt, &style_text);
        thickness_changed = thickness_row(ui, rows, &mut thickness);
        height_changed = height_row(ui, rows, &mut height);
        alignment_pick = alignment_row(ui, salt, rows.alignment);
        ui.label("Base offset");
        let drag = egui::DragValue::new(&mut offset).speed(10.0).suffix(" mm");
        offset_changed = ui.add(drag).changed();
        ui.end_row();
        if rows.offset_mm.is_some() {
            ui.label("Offset");
            let drag = egui::DragValue::new(&mut command_offset)
                .speed(10.0)
                .suffix(" mm");
            offset_move_changed = ui.add(drag).changed();
            ui.end_row();
        }
        (flip_clicked, flip_switch_changed) = flip_row(ui, &rows.flip, &mut flip_switch);
    });

    let mut edits = Vec::new();
    if let Some(name) = style_pick {
        edits.push(WallEdit::Style(name));
    }
    if thickness_changed {
        edits.push(WallEdit::Thickness(thickness));
    }
    if height_changed {
        edits.push(WallEdit::Height(height));
    }
    if let Some(alignment) = alignment_pick {
        edits.push(WallEdit::Alignment(alignment));
    }
    if offset_changed {
        edits.push(WallEdit::BaseOffset(offset));
    }
    if offset_move_changed {
        edits.push(WallEdit::Offset(command_offset));
    }
    if flip_clicked {
        edits.push(WallEdit::Flip);
    }
    if flip_switch_changed && let Some(on) = flip_switch {
        edits.push(WallEdit::SetFlip(on));
    }
    edits
}

/// The Style row: a dropdown of the wall types. Returns the style picked, if any.
fn style_row(ui: &mut egui::Ui, salt: egui::Id, style_text: &str) -> Option<String> {
    let mut pick = None;
    ui.label("Style");
    ui_kit::dropdown(ui, ("wall rows style", salt), style_text, |ui| {
        for wall in wall_types() {
            let on = wall.name == style_text;
            if ui_kit::choice(ui, on, wall.name.as_str()).clicked() {
                pick = Some(wall.name);
            }
        }
    });
    ui.end_row();
    pick
}

/// The Total thickness row: an own layer's thickness can be typed; a style's total only reads.
/// Returns whether the typed value changed.
fn thickness_row(ui: &mut egui::Ui, rows: &WallRows, thickness: &mut f64) -> bool {
    ui.label("Total thickness");
    let mut changed = false;
    if rows.own_layer_mm.is_some() {
        let drag = egui::DragValue::new(thickness)
            .speed(1.0)
            .range(0.0..=f64::MAX)
            .suffix(" mm");
        changed = ui
            .add(drag)
            .on_hover_text("This wall's own layer. The style keeps its own.")
            .changed();
    } else {
        let text = rows
            .thickness_mm
            .map_or("—".to_owned(), |mm| format!("{mm:.0} mm"));
        let hint = match &rows.style {
            Some(name) => format!("The layers of the style {name} set it."),
            None => "The wall's own layers set it.".to_owned(),
        };
        ui.label(text).on_hover_text(hint);
    }
    ui.end_row();
    changed
}

/// The Height row: typed, or said to be set by the level above. Returns whether it changed.
fn height_row(ui: &mut egui::Ui, rows: &WallRows, height: &mut f64) -> bool {
    ui.label("Height");
    let mut changed = false;
    if rows.height_by_level {
        ui.label("Set by the level above");
    } else {
        let drag = egui::DragValue::new(height)
            .speed(10.0)
            .range(0.0..=f64::MAX)
            .suffix(" mm");
        changed = ui.add(drag).changed();
    }
    ui.end_row();
    changed
}

/// The Alignment row: a dropdown of the alignments. Returns the alignment picked, if any.
fn alignment_row(ui: &mut egui::Ui, salt: egui::Id, current: Alignment) -> Option<Alignment> {
    let mut pick = None;
    ui.label("Alignment");
    ui_kit::dropdown(ui, ("wall rows alignment", salt), current.name(), |ui| {
        for alignment in Alignment::ALL {
            if ui_kit::choice(ui, alignment == current, alignment.name()).clicked() {
                pick = Some(alignment);
            }
        }
    });
    ui.end_row();
    pick
}

/// The Flip row: a button, a switch, or nothing. Returns whether the button was clicked and
/// whether the switch changed.
fn flip_row(ui: &mut egui::Ui, flip: &FlipRow, switch: &mut Option<bool>) -> (bool, bool) {
    match flip {
        FlipRow::Hidden => (false, false),
        FlipRow::Button => {
            ui.label("Flip");
            let clicked = ui.button("Flip layers").clicked();
            ui.end_row();
            (clicked, false)
        }
        FlipRow::Switch(_) => {
            ui.label("Flip");
            let mut changed = false;
            if let Some(on) = switch.as_mut() {
                let text = if *on { "On" } else { "Off" };
                changed = crate::ui_kit::toggle(ui, on, text).changed();
            }
            ui.end_row();
            (false, changed)
        }
    }
}
