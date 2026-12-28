//! The bar at the bottom left: the current level, where the pointer is and the current layer (owner,
//! 22 December 2026). The level and the layer can be changed here; when room runs out their names
//! shorten, never the numbers. The numbers keep their width, so nothing moves with the pointer.

use crate::*;

/// Each axis of where the pointer aims: its letter and its value with this many decimals.
fn coordinates(at: Point, decimals: usize) -> [(char, String); 3] {
    [('x', 0), ('y', 1), ('z', 2)].map(|(letter, axis)| (letter, rounded(at[axis], decimals)))
}

/// `value` with this many decimals, and no minus before a nought.
fn rounded(value: f64, decimals: usize) -> String {
    let shown = format!("{value:.decimals$}");
    match shown.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.')) => rest.to_owned(),
        _ => shown,
    }
}

/// How `room` is shared between two names that would take `level` and `layer`: each whole when
/// both fit, else the shorter one whole if it takes less than half.
fn shared(room: f32, level: f32, layer: f32) -> (f32, f32) {
    if level + layer <= room {
        return (level, layer);
    }
    let half = room / 2.0;
    if level <= half {
        (level, room - level)
    } else if layer <= half {
        (room - layer, layer)
    } else {
        (half, half)
    }
}

impl Curva {
    /// The level, the coordinates and the layer.
    pub(crate) fn status_piece(&mut self, ui: &mut egui::Ui) {
        let shown = |decimals| match self.last_aim {
            Some(at) => coordinates(at, decimals),
            // Dashes until the pointer is over a view.
            None => ['x', 'y', 'z'].map(|letter| (letter, "–".to_owned())),
        };
        // As wide as the longest number has needed, so a long one never pushes back and forth.
        let widest_of = |values: &[(char, String); 3], before: f32| {
            let widths = values
                .iter()
                .map(|(_, value)| ui_kit::coordinate_width(ui, value));
            widths.fold(before, f32::max)
        };
        let (values, whole) = (shown(2), shown(0));
        let [full, short] = self.frames.coordinate_widths;
        let widths = [widest_of(&values, full), widest_of(&whole, short)];
        self.frames.coordinate_widths = widths;
        let least = ui_kit::name_opener_least();
        // Far from the origin the numbers can need more than a small window has beside the command
        // line. They go without their decimals there, rather than run under it.
        let one_name = ui_kit::PART_LINE.x + ui_kit::BAR_INSET + least;
        let (values, widest) = if 3.0 * widths[0] + one_name <= ui.available_width() {
            (values, widths[0])
        } else {
            (whole, widths[1])
        };
        let current = self.doc.current_layer();
        let layers = self.doc.layers();
        let layer = layers.iter().find(|layer| layer.id == current);
        let (layer, colour) = layer.map_or_else(
            || (String::new(), [0.0; 3]),
            |layer| (layer.name.clone(), layer.colour),
        );
        let level = self.doc.state().levels.current().map(|l| l.name.clone());
        let wanted = |name: &str, look| ui_kit::name_opener_width(ui, look, name);
        let layer_width = wanted(&layer, ui_kit::Opener::Layer);
        let level_width = level
            .as_deref()
            .map_or(0.0, |name| wanted(name, ui_kit::Opener::Words));
        let dividers = if level.is_some() { 2.0 } else { 1.0 };
        let numbers = 3.0 * widest + dividers * ui_kit::PART_LINE.x;
        let room = ui.available_width() - numbers - ui_kit::BAR_INSET;
        // With no room for both, the level goes before the layer.
        let fits = room >= 2.0 * least;
        let (level_room, layer_room) = if fits {
            shared(room, level_width, layer_width)
        } else {
            (0.0, layer_width.min(room.max(least)))
        };
        ui_kit::close_line(ui, |ui| {
            ui.add_space(ui_kit::BAR_INSET);
            if let Some(name) = level.filter(|_| fits) {
                self.level_choice(ui, level_room, &name);
                ui_kit::divider(ui);
            }
            for (letter, value) in &values {
                ui_kit::coordinate(ui, widest, *letter, value);
            }
            ui_kit::divider(ui);
            self.layer_choice(ui, layer_room, &layer, colour);
        });
        // The bar asks for what the full numbers need, so it widens for them where there is room.
        let numbers = 3.0 * widths[0] + dividers * ui_kit::PART_LINE.x;
        let wanted = ui_kit::BAR_INSET + numbers + level_width + layer_width;
        self.bar_width(0, wanted.min(ui_kit::STATUS_WIDTH - 2.0 * ui_kit::PAD));
    }

    /// The current level, opening the list of them.
    fn level_choice(&mut self, ui: &mut egui::Ui, width: f32, name: &str) {
        let mut about = self.about("ui.level.current");
        let opener = ui_kit::name_opener(ui, ui_kit::Opener::Words, width, name, None);
        name.clone_into(&mut about.name);
        let opener = ui_kit::described(opener, || about);
        let levels = &self.doc.state().levels;
        let current = levels.current().map(|level| level.id);
        let mut chosen = None;
        ui_kit::popup_above(&opener, ui_kit::MENU_WIDTH, |ui| {
            for level in levels.highest_first() {
                if ui_kit::menu_choice(ui, Some(level.id) == current, &level.name).clicked() {
                    chosen = Some(level.id);
                }
            }
        });
        if let Some(id) = chosen.filter(|id| Some(*id) != current) {
            self.undoable(|doc| {
                doc.set_current_level(id);
            });
        }
    }

    /// The current layer, opening the list of them.
    fn layer_choice(&mut self, ui: &mut egui::Ui, width: f32, name: &str, colour: [f32; 3]) {
        let mut about = self.about("ui.layer.current");
        let opener = ui_kit::name_opener(ui, ui_kit::Opener::Layer, width, name, Some(colour));
        ui_checks::note_spot(ui.ctx(), ("status", "layer"), opener.rect);
        name.clone_into(&mut about.name);
        let opener = ui_kit::described(opener, || about);
        let current = self.doc.current_layer();
        let mut chosen = None;
        ui_kit::popup_above(&opener, ui_kit::MENU_WIDTH, |ui| {
            for layer in self.doc.layers() {
                if ui_kit::menu_choice(ui, layer.id == current, &layer.name).clicked() {
                    chosen = Some(layer.id);
                }
            }
        });
        if let Some(id) = chosen.filter(|id| *id != current) {
            self.doc.set_current_layer(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_show_two_decimals_for_each_axis() {
        let shown = coordinates([1.0, -2.5, 0.126], 2);
        assert_eq!(shown[0], ('x', "1.00".to_owned()));
        assert_eq!(shown[1], ('y', "-2.50".to_owned()));
        assert_eq!(shown[2], ('z', "0.13".to_owned()));
        assert_eq!(
            coordinates([-0.001, 0.0, 0.0], 2)[0],
            ('x', "0.00".to_owned())
        );
    }

    #[test]
    fn a_long_number_can_be_shown_without_its_decimals() {
        assert_eq!(rounded(50_001_200.254, 0), "50001200");
        assert_eq!(rounded(-0.4, 0), "0");
        assert_eq!(rounded(-10.4, 0), "-10");
    }

    #[test]
    fn long_names_share_the_room_left_by_the_numbers() {
        assert_eq!(shared(200.0, 80.0, 90.0), (80.0, 90.0));
        assert_eq!(shared(200.0, 80.0, 300.0), (80.0, 120.0));
        assert_eq!(shared(200.0, 300.0, 60.0), (140.0, 60.0));
        assert_eq!(shared(200.0, 300.0, 300.0), (100.0, 100.0));
    }
}
