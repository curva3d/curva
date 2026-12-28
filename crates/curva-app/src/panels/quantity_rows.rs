//! The figures of a wall and of an opening in the Properties panel, read-only. They come from the
//! quantities module, the same one the schedules use, so the two agree. A wall's net area takes
//! away the openings it hosts; the volume is the net area times its layers' thickness, and is left
//! out when the wall has no layers of its own. An opening's area is its width times its height, and
//! its volume is that area times the thickness of the wall it is in.

use crate::*;
use curva_document::opo::{OpoObject, PATH};
use curva_document::quantities::walls::{opening_area_m2, openings_area_m2, wall_figures};
use serde_json::Value;

/// The first of an object's numbers that is set, under any of `names`.
fn number_of(opo: &OpoObject, names: &[&str]) -> Option<f64> {
    names
        .iter()
        .find_map(|name| opo.values.get(*name)?.as_f64())
}

/// The metres a wall's own layers add up to, when it has layers of its own.
fn layers_thickness_m(opo: &OpoObject) -> Option<f64> {
    let layers = opo.values.get("layers")?.as_array()?;
    Some(
        layers
            .iter()
            .filter_map(|layer| layer.get("thickness").and_then(Value::as_f64))
            .sum(),
    )
}

/// One figure's row: its label, then its value.
fn figure_row(ui: &mut egui::Ui, label: String, value: String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.label(value);
    });
}

impl Curva {
    /// The figures of a wall, read-only: its length, gross and net areas, thickness and volume.
    pub(crate) fn wall_figures_rows(&self, ui: &mut egui::Ui, wall: u64, opo: &OpoObject) {
        let Some(path) = opo.inputs.get(PATH) else {
            return;
        };
        let Some(height) = number_of(opo, &["unconnected_height"]) else {
            return;
        };
        let millimetres = self.doc.state().unit.millimetres();
        let figures = wall_figures(path, height, millimetres, openings_area_m2(&self.doc, wall));
        let say = |key: &str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.opo.wall_figures"));
        figure_row(
            ui,
            say("ui.opo.wall_length"),
            format!("{:.3} m", figures.length_m),
        );
        figure_row(
            ui,
            say("ui.opo.wall_gross_area"),
            format!("{:.2} m²", figures.gross_m2),
        );
        figure_row(
            ui,
            say("ui.opo.wall_net_area"),
            format!("{:.2} m²", figures.net_m2),
        );
        match layers_thickness_m(opo) {
            Some(thickness) => {
                figure_row(
                    ui,
                    say("ui.opo.wall_thickness"),
                    format!("{:.0} mm", thickness * 1000.0),
                );
                figure_row(
                    ui,
                    say("ui.opo.wall_volume"),
                    format!("{:.3} m³", figures.net_m2 * thickness),
                );
            }
            None => figure_row(ui, say("ui.opo.wall_thickness"), "—".to_owned()),
        }
    }

    /// The figures of an opening, read-only: its area, and its volume in the thickness of its wall.
    pub(crate) fn opening_figures_rows(&self, ui: &mut egui::Ui, opening: &OpoObject) {
        let Some(area) = opening_area_m2(opening) else {
            return;
        };
        let say = |key: &str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.opo.opening_figures"));
        figure_row(ui, say("ui.opo.opening_area"), format!("{area:.2} m²"));
        let thickness = opening
            .host
            .as_ref()
            .and_then(|host| self.doc.opo_object(host.wall))
            .and_then(layers_thickness_m);
        match thickness {
            Some(thickness) => figure_row(
                ui,
                say("ui.opo.opening_volume"),
                format!("{:.3} m³", area * thickness),
            ),
            None => figure_row(ui, say("ui.opo.opening_volume"), "—".to_owned()),
        }
    }
}
