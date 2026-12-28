//! An opening's elevation above zero, shown beside its sill height above the wall's base. The sill
//! stays the stored value; typing an elevation sets the sill to it less the wall's base, and the
//! sill row changes the elevation shown. The wall's base is its path's height plus its own base
//! offset, as the plan and the solids already use it.

use crate::*;
use curva_architecture::opening_elevation::{elevation_of, sill_of};
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};
use serde_json::Value;

/// A wall's base above zero in metres: its path's height, converted from the document's unit,
/// plus its base offset in metres. `None` when the wall has no path.
fn wall_base_m(doc: &Document, wall: u64, millimetres: f64) -> Option<f64> {
    let wall = doc.opo_object(wall)?;
    let height = wall.inputs.get(PATH)?.first()?[2];
    let offset = wall
        .values
        .get("base_offset")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    Some(height * millimetres / 1000.0 + offset)
}

impl Curva {
    /// The opening's elevation above zero, typed or dragged; it sets the sill to the elevation less
    /// the wall's base, as one undo step. Nothing is shown when the opening has no wall or no sill.
    pub(crate) fn opening_elevation_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let Some(host) = opo.host.as_ref() else {
            return;
        };
        let Some(sill) = opo.values.get("sill_height").and_then(Value::as_f64) else {
            return;
        };
        let millimetres = self.doc.state().unit.millimetres();
        let Some(base) = wall_base_m(&self.doc, host.wall, millimetres) else {
            return;
        };
        let label = self.text.render(&Message::new("ui.opo.elevation"));
        let shown = elevation_of(base, sill);
        let key = ui.make_persistent_id(("opening-elevation", id));
        let mut typed = None;
        ui.horizontal(|ui| {
            ui.label(label);
            typed = crate::panels::opo_properties::committed_number(
                ui,
                key,
                shown,
                base..=base + 100.0,
                0.01,
            );
        });
        if let Some(elevation) = typed {
            if let Ok(sill) = sill_of(base, elevation) {
                self.undoable(|doc| {
                    doc.edit_opo(id, |object| {
                        object
                            .values
                            .insert("sill_height".to_owned(), Value::from(sill));
                    });
                });
            }
        }
    }
}
