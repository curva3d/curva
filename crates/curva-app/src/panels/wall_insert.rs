//! The wall insert panel: the wall command's own options, shown beside the view while the command
//! asks for its points. The command owns the values; the panel only shows them.

use crate::*;

impl Curva {
    /// Shows the wall insert panel beside the view while the wall command asks for its points. It
    /// lists the command's own options, with their values as the command has them. It never
    /// answers the step. Undo is an action, so it is left off; the style leads the list, with its
    /// total thickness under it.
    pub(crate) fn wall_insert_window(&mut self, ctx: &egui::Context) {
        let asking = self
            .processor
            .current_request()
            .is_some_and(|r| r.panel == Some(curva_commands::Panel::WallInsert));
        if !asking {
            return;
        }
        let mut rows: Vec<(String, String, Kind)> = self
            .processor
            .options()
            .into_iter()
            .filter(|(name, _)| *name != "Undo")
            .map(|(name, value)| {
                // The command reports each value as `Name=value`; the panel shows the value alone.
                let value = value.split_once('=').map_or(value.as_str(), |(_, v)| v).to_owned();
                (name.to_owned(), value, kind_of(name))
            })
            .collect();
        // The style leads: the command's Type option is the wall's style.
        if let Some(at) = rows.iter().position(|(name, _, _)| name == "Type") {
            let style = rows.remove(at);
            rows.insert(0, ("Style".to_owned(), style.1.clone(), Kind::Choice));
            let thickness = wall_thickness_mm(&style.1);
            rows.insert(1, ("Total thickness".to_owned(), thickness, Kind::Readout));
        }
        egui::Window::new("Wall")
            .anchor(egui::Align2::RIGHT_TOP, [-12.0, 130.0])
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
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