//! The wall settings in the Properties panel, shown while the wall command asks for its points.
//! The command owns the values: the panel shows them and changes them by typing the same answers
//! the command takes, so each change is one step of the command. While the command runs,
//! Properties comes to the front, and the tab that was showing comes back when the command ends
//! or is cancelled.

use super::opening_rows::{OpeningEdit, OpeningRows, draw_opening_rows};
use super::opo_properties::{FlipRow, WallEdit, WallRows, draw_wall_rows};
use crate::layout::Piece;
use crate::*;
use curva_architecture::wall_types::{total_thickness, wall_type_layers};
use curva_architecture::walls::Alignment;

/// The tab the wall command pushed Properties over, kept until the command ends.
#[derive(Clone, Copy)]
pub(crate) enum WallTab {
    /// Properties was in a place: this piece showed there before.
    Showing(Piece),
    /// Properties was closed: the command reopened it, and ending closes it again.
    Reopened,
}

/// One row of the wall settings: its label, the command's option to answer, its value as the
/// command has it, and how it reads.
struct Row {
    label: &'static str,
    option: String,
    value: String,
    kind: Kind,
}

impl Curva {
    /// Whether the wall command is asking for its points now.
    pub(crate) fn wall_command_asking(&self) -> bool {
        self.processor.current_request().is_some_and(|r| {
            matches!(
                r.panel,
                Some(curva_commands::Panel::WallInsert | curva_commands::Panel::OpeningInsert)
            )
        })
    }

    /// Brings Properties to the front while the wall command asks for its points, and puts the
    /// tab back when it no longer asks. Called once a frame, before the panels are arranged.
    pub(crate) fn follow_wall_command(&mut self) {
        let asking = self.wall_command_asking();
        match (asking, self.frames.wall_tab) {
            (true, None) => {
                let tab = match self
                    .layout
                    .places
                    .iter()
                    .find(|p| p.pieces.contains(&Piece::Properties))
                {
                    Some(place) => WallTab::Showing(place.showing()),
                    None => {
                        self.layout = self.layout.restored(Piece::Properties, self.window_rect);
                        WallTab::Reopened
                    }
                };
                self.frames.wall_tab = Some(tab);
                self.show_piece(Piece::Properties);
            }
            (false, Some(tab)) => {
                self.frames.wall_tab = None;
                match tab {
                    WallTab::Showing(piece) => self.show_piece(piece),
                    WallTab::Reopened => {
                        if let Some(panel) = self
                            .layout
                            .places
                            .iter()
                            .find(|p| p.pieces.contains(&Piece::Properties))
                            .map(|p| p.id())
                        {
                            self.layout = self.layout.closing(panel);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Makes `piece` the tab showing in its place, if it has one.
    pub(crate) fn show_piece(&mut self, piece: Piece) {
        let found = self.layout.places.iter().find_map(|place| {
            let index = place.pieces.iter().position(|p| *p == piece)?;
            Some((place.id(), index))
        });
        if let Some((panel, index)) = found {
            self.layout = self.layout.with_active(panel, index);
        }
    }

    /// The rows the command's options make: the style first, with its total thickness under it,
    /// then the rest. Undo is an action, so it is left off.
    fn wall_rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .processor
            .options()
            .into_iter()
            .filter(|(name, _)| *name != "Undo")
            .map(|(name, value)| {
                // The command reports each value as `Name=value`; the panel shows the value alone.
                let value = value
                    .split_once('=')
                    .map_or(value.as_str(), |(_, v)| v)
                    .to_owned();
                Row {
                    label: label_of(name),
                    option: name.to_owned(),
                    value,
                    kind: kind_of(name),
                }
            })
            .collect();
        if let Some(at) = rows.iter().position(|row| row.option == "Type") {
            let style = rows.remove(at);
            let thickness = wall_thickness_mm(&style.value);
            rows.insert(
                0,
                Row {
                    label: "Style",
                    option: style.option,
                    value: style.value,
                    kind: Kind::Choice,
                },
            );
            rows.insert(
                1,
                Row {
                    label: "Total thickness",
                    option: String::new(),
                    value: thickness,
                    kind: Kind::Readout,
                },
            );
        }
        rows
    }

    /// The wall settings, as the Properties panel shows them while the wall command asks. The
    /// shared rows draw the style, thickness, height, alignment and base offset; a change is typed
    /// to the command as its option and value, so it takes effect at once as one step of the command.
    pub(crate) fn wall_insert_section(&mut self, ui: &mut egui::Ui) {
        let rows = self.wall_rows();
        let shared = rows.iter().any(|r| r.option == "Type");
        let mut answers = if shared {
            shared_wall_answers(ui, &rows)
        } else {
            Vec::new()
        };
        answers.extend(rest_option_answers(ui, &rows, shared));
        for answer in answers {
            self.processor.submit_at(&mut self.doc, &answer, None);
        }
    }
}
/// The answers the shared wall rows give for the command's wall, in order.
fn shared_wall_answers(ui: &mut egui::Ui, rows: &[Row]) -> Vec<String> {
    let value = |option: &str| {
        rows.iter()
            .find(|r| r.option == option)
            .map(|r| r.value.clone())
    };
    let style = value("Type");
    let model = WallRows {
        style: style.clone(),
        thickness_mm: style
            .as_deref()
            .and_then(wall_type_layers)
            .map(|layers| total_thickness(&layers) * 1000.0),
        // The command's own wall has no layer of its own yet, so the total only reads.
        own_layer_mm: None,
        height_mm: value("Height").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        height_by_level: false,
        alignment: value("Alignment")
            .and_then(|v| Alignment::named(&v))
            .unwrap_or_default(),
        offset_mm: value("Offset").and_then(|v| v.parse().ok()),
        flip: match value("Flip") {
            Some(v) => FlipRow::Switch(v == "Yes"),
            None => FlipRow::Hidden,
        },
        base_offset_mm: value("BaseOffset")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0),
    };
    let salt = ui.make_persistent_id("wall insert rows");
    let mut answers = Vec::new();
    for edit in draw_wall_rows(ui, salt, &model) {
        match edit {
            WallEdit::Style(name) => {
                answers.push("Type".to_owned());
                answers.push(name);
            }
            // The command has no thickness option, so its total stays a reading.
            WallEdit::Thickness(_) => {}
            WallEdit::Height(mm) => answers.push(format!("Height={mm}")),
            WallEdit::Alignment(alignment) => {
                answers.push("Alignment".to_owned());
                answers.push(alignment.name().to_owned());
            }
            WallEdit::BaseOffset(mm) => answers.push(format!("BaseOffset={mm}")),
            // The command shows Flip as its own switch, so the shared button is not used here.
            WallEdit::Offset(mm) => answers.push(format!("Offset={mm}")),
            WallEdit::SetFlip(on) => {
                answers.push(format!("Flip={}", if on { "Yes" } else { "No" }));
            }
            WallEdit::Flip => {}
        }
    }
    answers
}

/// The options the shared rows do not show, such as Offset and Flip, in one grid; their answers.
fn rest_option_answers(ui: &mut egui::Ui, rows: &[Row], shared: bool) -> Vec<String> {
    // The options the shared rows do not show, such as Offset and Flip.
    let rest: Vec<&Row> = rows
        .iter()
        .filter(|row| {
            !(shared
                && (matches!(
                    row.option.as_str(),
                    "Type" | "Height" | "Alignment" | "BaseOffset" | "Offset" | "Flip"
                ) || row.label == "Total thickness"))
        })
        .collect();
    let mut answers = Vec::new();
    egui::Grid::new("wall insert options").show(ui, |ui| {
        for row in rest {
            ui.label(row.label);
            match row.kind {
                Kind::Length => {
                    let mut mm: f64 = row.value.parse().unwrap_or(0.0);
                    let drag = egui::DragValue::new(&mut mm)
                        .speed(10.0)
                        .range(0.0..=f64::MAX)
                        .suffix(" mm");
                    if ui.add(drag).changed() {
                        answers.push(format!("{}={mm}", row.option));
                    }
                }
                Kind::Switch => {
                    let mut on = row.value == "Yes";
                    let text = if on { "On" } else { "Off" };
                    if crate::ui_kit::toggle(ui, &mut on, text).changed() {
                        let value = if on { "Yes" } else { "No" };
                        answers.push(format!("{}={value}", row.option));
                    }
                }
                Kind::Choice | Kind::Readout => {
                    ui.label(row.value.as_str());
                }
            }
            ui.end_row();
        }
    });
    answers
}

/// How an option's value reads in the panel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A length, shown in millimetres.
    Length,
    /// A flip, shown as a switch.
    Switch,
    /// A choice from a list, such as the style.
    Choice,
    /// A value the panel only reads, such as the total thickness.
    Readout,
}

/// The kind of each option the wall command declares.
fn kind_of(name: &str) -> Kind {
    match name {
        "Height" | "Offset" | "BaseOffset" => Kind::Length,
        "Flip" => Kind::Switch,
        _ => Kind::Choice,
    }
}

/// The name a row shows: the command's name, written as a person reads it.
fn label_of(name: &str) -> &'static str {
    match name {
        "Height" => "Height",
        "Alignment" => "Alignment",
        "Flip" => "Flip",
        "Offset" => "Offset",
        "BaseOffset" => "Base offset",
        "Type" => "Style",
        _ => "Option",
    }
}

/// The total thickness of a wall style in millimetres, or a dash when the style sets no layers
/// (the default, whose layers are the built-in wall's own).
fn wall_thickness_mm(style: &str) -> String {
    match wall_type_layers(style) {
        Some(layers) => format!("{:.0} mm", total_thickness(&layers) * 1000.0),
        None => "—".to_owned(),
    }
}

impl Curva {
    /// The door or window command's rows, while it asks for its place: width, height, a window's
    /// sill, a door's hinge, then Opens, Panels and Flip. Each change is typed to the command as
    /// its option and value. Opens is the command's own choice; the stored swing depends on the
    /// side the pointer is on at placement, so it is not shown as the placed door's swing.
    pub(crate) fn opening_insert_section(&mut self, ui: &mut egui::Ui) {
        let options: Vec<(String, String)> = self
            .processor
            .options()
            .into_iter()
            .filter(|(name, _)| *name != "Undo")
            .map(|(name, value)| {
                let value = value
                    .split_once('=')
                    .map_or(value.as_str(), |(_, v)| v)
                    .to_owned();
                (name.to_owned(), value)
            })
            .collect();
        let value = |option: &str| {
            options
                .iter()
                .find(|(name, _)| name == option)
                .map(|(_, v)| v.clone())
        };
        let length = |option: &str| value(option).and_then(|v| v.parse().ok());
        let shared = OpeningRows {
            width_mm: length("Width").unwrap_or(0.0),
            height_mm: length("Height").unwrap_or(0.0),
            sill_mm: value("Sill").map(|_| length("Sill").unwrap_or(0.0)),
            hinge: value("Hinge").map(|v| (v == "Right", "Hinge right".to_owned())),
            swing: None,
        };
        let mut answers: Vec<String> = Vec::new();
        let salt = ui.make_persistent_id("opening insert rows");
        for edit in draw_opening_rows(ui, salt, &shared) {
            match edit {
                OpeningEdit::Width(mm) => answers.push(format!("Width={mm}")),
                OpeningEdit::Height(mm) => answers.push(format!("Height={mm}")),
                OpeningEdit::Sill(mm) => answers.push(format!("Sill={mm}")),
                OpeningEdit::HingeRight(on) => {
                    answers.push(format!("Hinge={}", if on { "Right" } else { "Left" }));
                }
                OpeningEdit::SwingFlipped(_) => {}
            }
        }
        answers.extend(opening_option_grid(ui, &options));
        for answer in answers {
            self.processor.submit_at(&mut self.doc, &answer, None);
        }
    }
}
/// The options the shared opening rows do not show, such as Opens, Flip and Panels, in one grid;
/// their answers, in order.
fn opening_option_grid(ui: &mut egui::Ui, options: &[(String, String)]) -> Vec<String> {
    let rest: Vec<(String, String)> = options
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "Width" | "Height" | "Sill" | "Hinge"))
        .cloned()
        .collect();
    let mut answers: Vec<String> = Vec::new();
    egui::Grid::new("opening insert options").show(ui, |ui| {
        for (name, value) in rest {
            ui.label(name.as_str());
            match name.as_str() {
                "Opens" => {
                    let mut inside = value == "In";
                    let text = if inside { "In" } else { "Out" };
                    if crate::ui_kit::toggle(ui, &mut inside, text).changed() {
                        let word = if inside { "In" } else { "Out" };
                        answers.push(format!("Opens={word}"));
                    }
                }
                "Flip" => {
                    let mut on = value == "Yes";
                    let text = if on { "On" } else { "Off" };
                    if crate::ui_kit::toggle(ui, &mut on, text).changed() {
                        answers.push(format!("Flip={}", if on { "Yes" } else { "No" }));
                    }
                }
                "Panels" => {
                    let mut panels: f64 = value.parse().unwrap_or(1.0);
                    let drag = egui::DragValue::new(&mut panels)
                        .range(1.0..=3.0)
                        .fixed_decimals(0);
                    if ui.add(drag).changed() {
                        answers.push(format!("Panels={}", panels as u32));
                    }
                }
                _ => {
                    ui.label(value.as_str());
                }
            }
            ui.end_row();
        }
    });
    answers
}
