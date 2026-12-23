//! The chosen style: its name, then its layers, drawn and in rows, or its sizes in rows.

use super::super::opo_properties::plain;
use super::{Asked, Edit};
use crate::*;
use curva_architecture::style::{Kind, Size, StyleLayer};
use curva_architecture::style_edit;
use curva_architecture::style_panel::Row;
use ui_kit::Fill;

/// What a layer can be for, as the wall types name it.
const FUNCTIONS: [&str; 3] = ["structure", "insulation", "finish"];

/// The materials a layer can be made of, each with its hatch.
const MATERIALS: [(&str, Fill); 9] = [
    ("brick_masonry", Fill::Lines),
    ("concrete_block", Fill::Crossed),
    ("reinforced_concrete", Fill::Dots),
    ("cement_screed", Fill::Dots),
    ("mineral_wool", Fill::Close),
    ("rigid_insulation", Fill::Close),
    ("plasterboard", Fill::Plain),
    ("plaster", Fill::Plain),
    ("render", Fill::Plain),
];

/// The hatch of a layer: its material's, or without one the hatch usual for what it is for.
fn fill_of(layer: &StyleLayer) -> Fill {
    let material = layer.material.as_deref();
    let known = MATERIALS.iter().find(|(name, _)| Some(*name) == material);
    match (known, layer.layer.function.as_str()) {
        (Some((_, fill)), _) => *fill,
        (None, "insulation") => Fill::Close,
        (None, "structure") => Fill::Lines,
        _ => Fill::Plain,
    }
}

/// What the button numbered `button` does to the layers as `shown`, of which the one at `picked` is
/// picked; they are kept the other way round when `inside_first`.
fn layer_edit(
    button: usize,
    picked: Option<usize>,
    shown: &[&StyleLayer],
    inside_first: bool,
) -> Option<Edit> {
    let last = shown.len() - 1;
    let stored = |at: usize| if inside_first { last - at } else { at };
    let id = picked.map(|at| shown[at].id);
    Some(match (button, picked, id) {
        (0, picked, _) => {
            // Under the picked one, or last.
            let over = stored(picked.unwrap_or(last));
            let at = if inside_first { over } else { over + 1 };
            Box::new(move |styles, kind, name| {
                let new = style_edit::new_layer();
                styles.add_layer(kind, name, at, new).map(|_| ())
            })
        }
        (1, _, Some(id)) => Box::new(move |styles, kind, name| styles.delete_layer(kind, name, id)),
        (way, Some(at), Some(id)) => {
            let to = stored(if way == 2 { at - 1 } else { at + 1 });
            Box::new(move |styles, kind, name| styles.move_layer(kind, name, id, to))
        }
        _ => return None,
    })
}

impl Curva {
    /// The chosen style under the list.
    pub(super) fn chosen_style(&self, ui: &mut egui::Ui, list: &[Row]) -> Option<Asked> {
        let state = &self.frames.styles_ui;
        let row = list.iter().find(|row| row.name == state.chosen)?;
        let styles = style_edit::styles_of(&self.doc).ok()?;
        ui_kit::rule(ui);
        let key = egui::Id::unique(("style name", state.kind.stored_name(), &row.name));
        let layers = styles.layers(state.kind, &row.name);
        let whole = layers.map_or_else(String::new, |layers| {
            let whole = layers.iter().map(|l| l.layer.thickness).sum();
            let unit = self.doc.state().unit.symbol();
            format!("{} {unit}", self.length_shown(whole))
        });
        // The first style of a kind keeps its name.
        let named = if row.built_in {
            ui_kit::panel_title(ui, &row.name, &whole);
            None
        } else {
            ui_kit::titled_field(ui, key, &row.name, &whole)
        };
        let asked = if let Some(layers) = layers {
            self.layers_shown(ui, layers, row.users)
        } else {
            let sizes = styles.sizes(state.kind, &row.name)?;
            self.sizes_shown(ui, sizes, &row.name)
        };
        let named = named.filter(|name| !name.is_empty());
        asked.or(named.map(Asked::Rename))
    }

    /// The section, a row for each layer from the outside or the top, and the buttons under them.
    fn layers_shown(
        &self,
        ui: &mut egui::Ui,
        layers: &[StyleLayer],
        users: usize,
    ) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let state = &self.frames.styles_ui;
        // A wall's layers are kept from the inside out.
        let inside_first = state.kind == Kind::Wall;
        let mut shown: Vec<&StyleLayer> = layers.iter().collect();
        if inside_first {
            shown.reverse();
        }
        let ends = if inside_first {
            ["ui.styles.outside", "ui.styles.inside"]
        } else {
            ["ui.styles.top", "ui.styles.bottom"]
        };
        let ends = ends.map(say);
        let picked = shown.iter().position(|l| Some(l.id) == state.layer);
        let parts = shown.iter().map(|l| (l.layer.thickness as f32, fill_of(l)));
        let parts: Vec<(f32, Fill)> = parts.collect();
        let clicked = ui_kit::build_up(ui, &parts, picked, ends.each_ref().map(String::as_str));
        let mut asked = clicked.map(|at| Asked::PickLayer(shown[at].id));
        let unit = self.doc.state().unit.symbol();
        let heads = [
            say("ui.styles.material"),
            say("ui.styles.function"),
            say("ui.styles.core"),
            unit.to_owned(),
        ];
        ui_kit::cell_heads(ui, &ui_kit::STYLE_COLUMNS, &heads);
        ui_kit::with_row_gap(ui, 0.0, |ui| {
            for (at, layer) in shown.iter().enumerate() {
                asked = self
                    .layer_line(ui, layer, picked == Some(at))
                    .or(asked.take());
            }
        });
        let buttons = [
            ("list.add", true, say("ui.styles.layer_add")),
            (
                "layer.delete",
                picked.is_some() && shown.len() > 1,
                say("ui.styles.layer_delete"),
            ),
            (
                "layer.move_up",
                picked.is_some_and(|at| at > 0),
                say("ui.styles.layer_up"),
            ),
            (
                "layer.move_down",
                picked.is_some_and(|at| at + 1 < shown.len()),
                say("ui.styles.layer_down"),
            ),
        ];
        let used = self.used_words(users);
        let Some(button) = ui_kit::foot_icons(ui, &buttons, &used) else {
            return asked;
        };
        let edit = layer_edit(button, picked, &shown, inside_first);
        edit.map(Asked::Change).or(asked)
    }

    pub(super) fn used_words(&self, users: usize) -> String {
        let words = match users {
            0 => Message::new("ui.styles.not_used"),
            users => Message::with("ui.styles.used", vec![users.to_string()]),
        };
        self.text.render(&words)
    }

    /// One layer: its material, what it is for, whether it is in the core, and its thickness.
    fn layer_line(&self, ui: &mut egui::Ui, layer: &StyleLayer, picked: bool) -> Option<Asked> {
        let id = layer.id;
        let mut set = layer.layer.clone();
        let mut material = layer.material.clone();
        let none = self.text.render(&Message::new("ui.styles.no_material"));
        let core = self.text.render(&Message::new("ui.styles.core"));
        let row = ui_kit::list_row(ui, false, picked, |ui| {
            ui_kit::row_cells(ui, &ui_kit::STYLE_COLUMNS, |ui, cell| match cell {
                0 => {
                    let shown = material.as_deref().map_or_else(|| none.clone(), plain);
                    let width = ui.available_width();
                    ui_kit::dropdown_quiet(ui, ("material", id), shown, width, |ui| {
                        ui_kit::pick(ui, &mut material, None, none.as_str());
                        for (name, _) in MATERIALS {
                            let made_of = Some(name.to_owned());
                            ui_kit::pick(ui, &mut material, made_of, plain(name));
                        }
                    });
                }
                1 => {
                    let shown = plain(&set.function);
                    let width = ui.available_width();
                    ui_kit::dropdown_quiet(ui, ("function", id), shown, width, |ui| {
                        for name in FUNCTIONS {
                            ui_kit::pick(ui, &mut set.function, name.to_owned(), plain(name));
                        }
                    });
                }
                2 => {
                    ui_kit::tick_cell(ui, &mut set.core, &core);
                }
                _ => {
                    let shown = self.length_shown(set.thickness);
                    let key = egui::Id::unique(("layer thickness", id));
                    let typed = ui_kit::typed_value(ui, key, &shown);
                    if let Some(thick) = typed.and_then(|text| self.length_typed(&text)) {
                        set.thickness = thick;
                    }
                }
            });
        });
        let noted = usize::try_from(id).unwrap_or_default();
        if let Some(name) = ["1", "2", "3", "4", "5"].get(noted.wrapping_sub(1)) {
            ui_checks::note_spot(ui.ctx(), ("style layer", name), row.rect);
        }
        if set != layer.layer {
            let edit: Edit =
                Box::new(move |styles, kind, name| styles.set_layer(kind, name, id, set));
            return Some(Asked::Change(edit));
        }
        if material != layer.material {
            let edit: Edit =
                Box::new(move |styles, kind, name| styles.set_material(kind, name, id, material));
            return Some(Asked::Change(edit));
        }
        ui_kit::row_pressed(ui, &row).then_some(Asked::PickLayer(id))
    }

    /// A row for each size with how many objects are on it, and the buttons under them.
    fn sizes_shown(&self, ui: &mut egui::Ui, sizes: &[Size], name: &str) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let state = &self.frames.styles_ui;
        let users = style_edit::users(&self.doc, state.kind, name);
        let heads = [
            say("ui.styles.size"),
            say("ui.styles.width"),
            say("ui.styles.height"),
            say("ui.styles.used_head"),
        ];
        ui_kit::cell_heads(ui, &ui_kit::STYLE_SIZES, &heads);
        let picked = sizes
            .iter()
            .find(|size| Some(&size.name) == state.size.as_ref());
        let mut asked = None;
        ui_kit::with_row_gap(ui, 0.0, |ui| {
            for size in sizes {
                let on_it = users
                    .iter()
                    .filter(|u| u.as_ref() == Some(&size.name))
                    .count();
                let lit = picked.is_some_and(|picked| picked.name == size.name);
                asked = self.size_line(ui, size, on_it, lit).or(asked.take());
            }
        });
        let on_picked = picked.map_or(0, |picked| {
            users
                .iter()
                .filter(|u| u.as_ref() == Some(&picked.name))
                .count()
        });
        let can_delete = picked.is_some() && on_picked == 0 && sizes.len() > 1;
        let buttons = [
            ("list.add", true, say("ui.styles.size_add")),
            ("layer.delete", can_delete, say("ui.styles.size_delete")),
        ];
        let own = users.iter().filter(|user| user.is_none()).count();
        let words = match own {
            0 => String::new(),
            own => self
                .text
                .render(&Message::with("ui.styles.own_size", vec![own.to_string()])),
        };
        match (ui_kit::foot_icons(ui, &buttons, &words), picked) {
            (Some(0), picked) => {
                let from = picked.or(sizes.last())?.clone();
                let free = (2..)
                    .map(|n| format!("{} ({n})", from.name))
                    .find(|name| !sizes.iter().any(|size| size.name == *name))?;
                let size = Size { name: free, ..from };
                Some(Asked::Change(Box::new(move |styles, kind, name| {
                    styles.add_size(kind, name, size)
                })))
            }
            (Some(_), Some(picked)) => {
                let gone = picked.name.clone();
                Some(Asked::Change(Box::new(move |styles, kind, name| {
                    styles.delete_size(kind, name, &gone)
                })))
            }
            _ => asked,
        }
    }

    /// One size: its name, width and height, and how many objects are on it.
    fn size_line(
        &self,
        ui: &mut egui::Ui,
        size: &Size,
        on_it: usize,
        picked: bool,
    ) -> Option<Asked> {
        let mut set = size.clone();
        let row = ui_kit::list_row(ui, false, picked, |ui| {
            ui_kit::row_cells(ui, &ui_kit::STYLE_SIZES, |ui, cell| {
                let key = egui::Id::unique(("style size", &size.name, cell));
                match cell {
                    // Objects hold their size by its name, so one in use keeps it.
                    0 if on_it > 0 => ui_kit::row_words(ui, size.name.as_str()),
                    0 => {
                        let typed = ui_kit::typed_name(ui, key, &size.name);
                        if let Some(name) = typed.filter(|name| !name.is_empty()) {
                            set.name = name;
                        }
                    }
                    1 | 2 => {
                        let number = if cell == 1 {
                            &mut set.width
                        } else {
                            &mut set.height
                        };
                        let shown = self.length_shown(*number / 1000.0);
                        let typed = ui_kit::typed_value(ui, key, &shown);
                        if let Some(metres) = typed.and_then(|text| self.length_typed(&text)) {
                            *number = metres * 1000.0;
                        }
                    }
                    _ => ui_kit::cell_end(ui, |ui| {
                        ui_kit::row_words(ui, ui_kit::quiet(on_it.to_string()));
                    }),
                }
            });
        });
        ui_checks::note_spot(ui.ctx(), ("style size", &size.name), row.rect);
        if set == *size {
            return ui_kit::row_pressed(ui, &row).then(|| Asked::PickSize(size.name.clone()));
        }
        let from = size.name.clone();
        Some(Asked::Change(Box::new(move |styles, kind, name| {
            styles.rename_size(kind, name, &from, &set.name)?;
            styles.set_size_numbers(kind, name, &set.name, set.width, set.height)
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::style::{Content, Styles};
    use curva_architecture::wall_types::WallLayer;

    /// The numbers of a wall's layers as kept, from the inside, after `button` with the layer at
    /// `picked` from the outside picked.
    fn after(button: usize, picked: Option<usize>) -> Vec<u32> {
        let layer = WallLayer {
            thickness: 0.1,
            function: "finish".to_owned(),
            core: false,
        };
        let mut styles = Styles::new();
        let three = Content::numbered_layers(vec![layer.clone(), layer.clone(), layer]);
        styles.create(Kind::Wall, "A", three).expect("made");
        let kept = styles.layers(Kind::Wall, "A").expect("layers").to_vec();
        let shown: Vec<&StyleLayer> = kept.iter().rev().collect();
        let edit = layer_edit(button, picked, &shown, true).expect("an edit");
        edit(&mut styles, Kind::Wall, "A").expect("changed");
        let layers = styles.layers(Kind::Wall, "A").expect("layers");
        layers.iter().map(|layer| layer.id).collect()
    }

    #[test]
    fn the_buttons_go_by_the_order_shown_from_the_outside() {
        // Shown as 3, 2, 1.
        assert_eq!(after(0, None), [4, 1, 2, 3]);
        assert_eq!(after(0, Some(0)), [1, 2, 4, 3]);
        assert_eq!(after(1, Some(0)), [1, 2]);
        assert_eq!(after(2, Some(2)), [2, 1, 3]);
        assert_eq!(after(3, Some(0)), [1, 3, 2]);
    }
}
