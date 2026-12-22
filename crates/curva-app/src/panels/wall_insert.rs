//! The wall settings in the Properties panel, shown while the wall command asks for its points.
//! The command owns the values; the panel only shows them. While the command runs, Properties
//! comes to the front, and the tab that was showing comes back when the command ends or is
//! cancelled.

use crate::layout::Piece;
use crate::*;

/// The tab the wall command pushed Properties over, kept until the command ends.
#[derive(Clone, Copy)]
pub(crate) enum WallTab {
    /// Properties was in a place: this piece showed there before.
    Showing(Piece),
    /// Properties was closed: the command reopened it, and ending closes it again.
    Reopened,
}

impl Curva {
    /// Whether the wall command is asking for its points now.
    pub(crate) fn wall_command_asking(&self) -> bool {
        self.processor
            .current_request()
            .is_some_and(|r| r.panel == Some(curva_commands::Panel::WallInsert))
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
    fn show_piece(&mut self, piece: Piece) {
        let found = self.layout.places.iter().find_map(|place| {
            let index = place.pieces.iter().position(|p| *p == piece)?;
            Some((place.id(), index))
        });
        if let Some((panel, index)) = found {
            self.layout = self.layout.with_active(panel, index);
        }
    }

    /// The wall settings, as the Properties panel shows them while the wall command asks: the
    /// style first, with its total thickness under it, then the command's own options. Undo is an
    /// action, so it is left off.
    pub(crate) fn wall_insert_section(&self, ui: &mut egui::Ui) {
        let mut rows: Vec<(String, String, Kind)> = self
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
                (name.to_owned(), value, kind_of(name))
            })
            .collect();
        // The style leads: the command's Type option is the wall's style.
        if let Some(at) = rows.iter().position(|(name, _, _)| name == "Type") {
            let style = rows.remove(at);
            let thickness = wall_thickness_mm(&style.1);
            rows.insert(0, ("Style".to_owned(), style.1, Kind::Choice));
            rows.insert(1, ("Total thickness".to_owned(), thickness, Kind::Readout));
        }
        egui::Grid::new("wall insert options").show(ui, |ui| {
            for (name, value, kind) in &rows {
                ui.label(label_of(name));
                match kind {
                    Kind::Length => ui.label(format!("{value} mm")),
                    Kind::Switch => ui.label(if value == "Yes" { "On" } else { "Off" }),
                    Kind::Choice | Kind::Readout => ui.label(value.as_str()),
                };
                ui.end_row();
            }
        });
    }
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
fn label_of(name: &str) -> &str {
    match name {
        "BaseOffset" => "Base offset",
        other => other,
    }
}

/// The total thickness of a wall style in millimetres, or a dash when the style sets no layers
/// (the default, whose layers are the built-in wall's own).
fn wall_thickness_mm(style: &str) -> String {
    use curva_architecture::wall_types::{total_thickness, wall_type_layers};
    match wall_type_layers(style) {
        Some(layers) => format!("{:.0} mm", total_thickness(&layers) * 1000.0),
        None => "—".to_owned(),
    }
}
