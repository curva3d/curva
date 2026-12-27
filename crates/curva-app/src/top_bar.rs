//! The row along the top (`docs/specs/ui-frame.md`, step 3): Curva's mark, the menus, the tabs of
//! the specialization, the file's name over its folder, Search, the assistant, the specialization
//! menu and Workspaces. Where each goes, and what gives way in a narrow window, is in `places`.

use crate::*;

mod places;
pub(crate) mod search;

/// What the top bar shows.
#[derive(Default)]
pub(crate) struct TopBar {
    /// When the specialization was last changed, for the tabs' fade.
    specialization_changed_at: f64,
    /// Curva's mark, and whether it is the one for dark mode; made the first time it is drawn.
    mark: Option<(bool, egui::TextureHandle)>,
    /// When the file's path was last copied, for its glow and note.
    pub(crate) copied_at: Option<f64>,
    /// An edit asked for from the Edit menu, carried out with the keys' own code this frame.
    pub(crate) wanted_edit: Option<crate::menus::EditAction>,
    /// The search for a command.
    pub(crate) search: search::Search,
}

/// `path` shortened in the middle until `fits` accepts it: the first part and as many of the
/// last parts as fit, with `…` between (spec `feedback-0.4.2.md` §4).
pub(crate) fn shortened_path(path: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(path) {
        return path.to_owned();
    }
    let separator = if path.contains('\\') { '\\' } else { '/' };
    let parts: Vec<&str> = path.split(separator).collect();
    let Some((first, rest)) = parts.split_first() else {
        return path.to_owned();
    };
    let gap = format!("{separator}…{separator}");
    // Keep the most of the end that fits, always keeping at least the file's own name.
    for kept in (1..rest.len()).rev() {
        let tail = rest[rest.len() - kept..].join(&separator.to_string());
        let candidate = format!("{first}{gap}{tail}");
        if fits(&candidate) {
            return candidate;
        }
    }
    let name = rest.last().copied().unwrap_or(first);
    let short = format!("…{separator}{name}");
    if fits(&short) { short } else { name.to_owned() }
}

/// The specializations, in their menu's order (decision 0041); Freeform and Architecture have commands.
pub(crate) const SPECIALIZATIONS: [&str; 5] = [
    "ui.specialization.freeform",
    "ui.specialization.architecture",
    "ui.specialization.urban",
    "ui.specialization.publisher",
    "ui.specialization.analysis",
];

/// Curva's mark on its own, with nothing behind it: white for dark mode, black for light.
const MARK_DARK: &[u8] = include_bytes!("../../../packaging/icons/curva-mark-dark.png");
const MARK_LIGHT: &[u8] = include_bytes!("../../../packaging/icons/curva-mark-light.png");

/// The words of the row, in the language in use.
struct Words {
    tabs: Vec<String>,
    specialization: String,
    workspaces: String,
    name: String,
    /// The folder as it is shown, shortened; none for a model not saved yet.
    folder: Option<String>,
    /// The file's whole path, or its name when it has none.
    full: String,
}

impl Curva {
    /// The row along the top, always there and fixed; only focus mode hides it.
    pub(crate) fn top_bar(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let glass = self.settings.glass;
        let frame = ui_kit::panel_frame_for(glass, 0.0).corner_radius(ui_kit::BAR_RADIUS);
        let mut chosen = None;
        egui::Area::new(egui::Id::NULL.with("top bar"))
            .fixed_pos(rect.min)
            .order(egui::Order::Middle)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect.expand(SHADOW_ROOM));
                if glass {
                    ui_kit::glass_backdrop(ui, rect, ui_kit::BAR_RADIUS);
                }
                frame.show(ui, |ui| {
                    let inner = rect.shrink(PANEL_MARGIN);
                    ui.set_min_size(inner.size());
                    ui.set_max_size(inner.size());
                    chosen = self.top_row(ui, inner);
                });
                if glass {
                    ui_kit::glass_edge_light(ui, rect, ui_kit::BAR_RADIUS);
                }
            });
        if let Some(name) = chosen {
            self.run_from_button(name);
        }
    }

    /// What is in the row. Returns a command to run.
    fn top_row(&mut self, ui: &mut egui::Ui, inner: egui::Rect) -> Option<&'static str> {
        let mut chosen = None;
        let now = ui.input(|input| input.time);
        let sheet = self.open_layout().is_some();
        self.command_bar.follow_sheet(sheet, now);
        let left = ui
            .horizontal_centered(|ui| {
                if let Some(mark) = self.top_mark(ui.ctx()) {
                    let size = egui::Vec2::splat(ui_kit::BRAND_MARK);
                    ui.add(egui::Image::new(&mark).fit_to_exact_size(size));
                }
                ui.scope(|ui| {
                    ui_kit::quiet_buttons(ui);
                    ui_kit::with_gap(ui, ui_kit::TIGHT_GAP, |ui| chosen = self.menus(ui));
                });
            })
            .response
            .rect;
        let words = self.top_words(ui);
        let room = egui::Rect::from_min_max(
            egui::pos2(left.max.x + ui_kit::BAR_PART_GAP, inner.min.y),
            inner.max,
        );
        let places = places::arrange(room, &widths(ui, &words));
        places.note_for_checks(ui.ctx());
        self.top_tabs(ui, &places, &words.tabs);
        self.file_label(ui, places.file, &words, places.shown.folder);
        let found = self.search(ui, places.search, places.shown.search_field);
        self.assistant_button(ui, places.assistant);
        self.specialization_menu(ui, places.specialization, &words.specialization);
        self.workspaces_menu(ui, &places, &words.workspaces);
        chosen.or(found)
    }

    /// The row's words as they are now.
    fn top_words(&self, ui: &egui::Ui) -> Words {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let (name, folder, full) = path_parts(self.doc.path(), say("ui.untitled"));
        let font = ui_kit::caption_font();
        let folder = folder.map(|folder| {
            shortened_path(folder.trim_end_matches(std::path::MAIN_SEPARATOR), |text| {
                ui_kit::text_width(ui, text, &font) <= ui_kit::FOLDER_WIDEST
            })
        });
        let on_sheet = self.command_bar.on_sheet();
        let groups = command_bar::tab_groups(self.settings.specialization, on_sheet);
        Words {
            tabs: groups.map(|group| say(group.name)).collect(),
            specialization: say(SPECIALIZATIONS[self.settings.specialization]),
            workspaces: say("ui.workspaces"),
            name,
            folder: folder.filter(|folder| !folder.is_empty()),
            full,
        }
    }

    /// Curva's mark for the theme in use, read once for each.
    pub(crate) fn top_mark(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let dark = ui_kit::colours::dark();
        if self.bar.mark.as_ref().is_none_or(|(of, _)| *of != dark) {
            let icon = crate::app_window::read_icon(if dark { MARK_DARK } else { MARK_LIGHT })?;
            let size = [icon.width as usize, icon.height as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
            let texture = ctx.load_texture("curva mark", image, egui::TextureOptions::LINEAR);
            self.bar.mark = Some((dark, texture));
        }
        self.bar.mark.as_ref().map(|(_, mark)| mark.clone())
    }

    /// The specialization's tabs, which choose what the command bar holds; those that do not fit
    /// are behind dots. They fade in when the specialization changes.
    fn top_tabs(&mut self, ui: &mut egui::Ui, places: &places::Places, names: &[String]) {
        let now = ui.input(|input| input.time);
        let shown = faded_in(now - self.bar.specialization_changed_at);
        if shown < 1.0 {
            ui.ctx().request_repaint();
        }
        let group = self.command_bar.group();
        let on_sheet = self.command_bar.on_sheet();
        let specialization = self.settings.specialization;
        let tabs: Vec<ui_kit::Description> = command_bar::tab_groups(specialization, on_sheet)
            .map(|group| self.about(group.name))
            .collect();
        let mut clicked = ui
            .scope(|ui| {
                ui.multiply_opacity(shown);
                ui_kit::bar_tabs(ui, &places.tabs, &tabs, group)
            })
            .inner;
        if let Some(dots) = places.dots {
            let face = ui_kit::BarFace {
                icon: Some(icons::panels::dots),
                ..Default::default()
            };
            let about = self.about("ui.tabs.more");
            let button = ui_kit::bar_button(ui, dots, "more tabs", face, about);
            ui_kit::bar_menu(&button, |ui| {
                for (index, name) in names.iter().enumerate().skip(places.tabs.len()) {
                    if ui_kit::menu_choice(ui, index == group, name).clicked() {
                        clicked = Some(index);
                        ui.close();
                    }
                }
            });
        }
        if let Some(index) = clicked {
            self.command_bar.choose_group(index, now);
        }
    }

    /// The file's name, with a dot before it when there are changes not saved, over its folder.
    /// The whole path shows on hover; a click offers to copy it or open its folder.
    fn file_label(&mut self, ui: &egui::Ui, rect: egui::Rect, words: &Words, with_folder: bool) {
        // The glow after copying, strongest at first and fading out.
        let now = ui.input(|i| i.time);
        let glow = glow_left(self.bar.copied_at, now);
        #[allow(clippy::cast_possible_truncation)]
        let strength = glow.map(|left| (left * left) as f32);
        if glow.is_some() {
            ui.ctx().request_repaint();
        }
        let folder = words.folder.as_deref().filter(|_| with_folder);
        let changes = self.doc.unsaved_changes();
        let label = ui_kit::name_over_folder(ui, rect, (&words.name, folder), changes, strength);
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let saved_in = self.doc.path().and_then(|path| path.parent());
        let mut copied = false;
        let opened = ui_kit::bar_menu(&label, |ui| {
            let saved = saved_in.is_some();
            if ui_kit::menu_item(ui, saved, say("ui.path.copy"), None).clicked() {
                ui.ctx().copy_text(words.full.clone());
                copied = true;
                ui.close();
            }
            if ui_kit::menu_item(ui, saved, say("ui.path.open_folder"), None).clicked() {
                if let Some(folder) = saved_in {
                    open_folder(folder);
                }
                ui.close();
            }
        });
        if copied {
            self.bar.copied_at = Some(now);
        } else if glow.is_some() {
            let at = label.rect.center_bottom() + egui::vec2(0.0, ui_kit::MENU_GAP);
            let note = say("ui.path_copied");
            ui_kit::note(ui.ctx(), "path copied", at, egui::Align2::CENTER_TOP, note);
        } else if opened.is_none() {
            let changed = if changes {
                format!("\n{}", say("ui.unsaved"))
            } else {
                String::new()
            };
            ui_kit::whole_text(label, format!("{}{changed}", words.full));
        }
    }

    /// The assistant's icon, with a dot while an agent is connected. It opens and closes the
    /// assistant's panel.
    fn assistant_button(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        let connected = self.agent_connected();
        let mut about = self.about(layout::Piece::Agent.name_key());
        if connected {
            about.line = self.text.render(&Message::new("ui.agent.active"));
        }
        let face = ui_kit::BarFace {
            icon: Some(icons::panels::spark),
            dot: connected,
            ..Default::default()
        };
        if ui_kit::bar_button(ui, rect, "assistant", face, about).clicked() {
            if self.layout.is_in_view(layout::Piece::Agent) {
                self.layout = self.layout.without(layout::Piece::Agent);
                self.save_layout();
            } else {
                self.open_piece(layout::Piece::Agent);
            }
        }
    }

    /// The specialization in use and the menu of all of them.
    fn specialization_menu(&mut self, ui: &egui::Ui, rect: egui::Rect, showing: &str) {
        let face = ui_kit::BarFace {
            words: Some(showing),
            opens: true,
            ..Default::default()
        };
        let about = self.about("ui.specialization.choose");
        let button = ui_kit::bar_button(ui, rect, "specialization", face, about);
        ui_kit::bar_menu(&button, |ui| {
            for (index, key) in SPECIALIZATIONS.iter().enumerate() {
                let name = self.text.render(&Message::new(key));
                if ui_kit::menu_choice(ui, index == self.settings.specialization, &name).clicked() {
                    if index != self.settings.specialization {
                        let now = ui.input(|input| input.time);
                        self.bar.specialization_changed_at = now;
                        self.command_bar.enter(index, now);
                        self.settings.specialization = index;
                        self.save_settings();
                    }
                    ui.close();
                }
            }
        });
    }

    /// Workspaces, which opens the list of them.
    fn workspaces_menu(&mut self, ui: &egui::Ui, places: &places::Places, name: &str) {
        let face = workspaces_face(places.shown.workspaces_name.then_some(name));
        let button = ui_kit::bar_button(
            ui,
            places.workspaces,
            "workspaces",
            face,
            self.about("ui.workspaces"),
        );
        ui_kit::bar_menu(&button, |ui| {
            self.workspaces_list(ui);
        });
    }

    /// Runs a command as typing it would, ending any command already running, as a Rhino
    /// toolbar button does.
    pub(crate) fn run_from_button(&mut self, name: &str) {
        if self.processor.is_running() {
            self.processor.cancel(&mut self.doc);
        }
        self.typed.clear();
        self.highlight = 0;
        self.processor.submit(&mut self.doc, name);
    }

    /// Brings a closed or hidden panel piece out, as Settings is.
    pub(crate) fn open_piece(&mut self, piece: layout::Piece) {
        self.show_panels_again();
        let window = self.window_rect;
        self.layout = self.layout.restored(piece, window);
        if let Some(panel) = self.layout.panel_of(piece)
            && let Some(index) = self
                .layout
                .place(panel)
                .and_then(|p| p.pieces.iter().position(|p| *p == piece))
        {
            self.layout = self
                .layout
                .with_active(panel, index)
                .with_hidden(panel, false)
                .with_opened(piece);
        }
        self.save_layout();
    }
}

/// The face of the Workspaces button, with its `name` or its icon alone.
fn workspaces_face(name: Option<&str>) -> ui_kit::BarFace<'_> {
    ui_kit::BarFace {
        icon: Some(icons::panels::workspaces),
        words: name,
        opens: true,
        ..Default::default()
    }
}

/// How wide each part of the row is with these words.
fn widths(ui: &egui::Ui, words: &Words) -> places::Widths {
    let specialization = ui_kit::BarFace {
        words: Some(&words.specialization),
        opens: true,
        ..Default::default()
    };
    let folder = words.folder.as_deref().map_or(0.0, |folder| {
        ui_kit::text_width(ui, folder, &ui_kit::caption_font()) + 2.0 * ui_kit::UNSAVED_ROOM
    });
    places::Widths {
        tabs: words
            .tabs
            .iter()
            .map(|name| ui_kit::words_width(ui, name))
            .collect(),
        name: ui_kit::file_name_width(ui, &words.name),
        folder,
        search: ui_kit::SEARCH_FIELD,
        specialization: ui_kit::bar_button_width(ui, specialization),
        workspaces: ui_kit::bar_button_width(ui, workspaces_face(Some(&words.workspaces))),
    }
}

/// How far tabs that changed `since` seconds ago have faded in, from 0 to 1.
pub(crate) fn faded_in(since: f64) -> f32 {
    if ui_kit::reduce_motion() {
        return 1.0;
    }
    (since / GROUP_FADE).clamp(0.0, 1.0) as f32
}

/// What the file label shows for a model saved at `path`, or an untitled one: its name, its
/// folder with a trailing separator (none when untitled), and the full path that a click copies.
fn path_parts(
    path: Option<&std::path::Path>,
    untitled: String,
) -> (String, Option<String>, String) {
    let name = path
        .and_then(|p| p.file_name())
        .map_or(untitled, |file| file.to_string_lossy().into_owned());
    let folder = path
        .and_then(|p| p.parent())
        .map(|f| format!("{}{}", f.to_string_lossy(), std::path::MAIN_SEPARATOR));
    let full = path.map_or_else(|| name.clone(), |p| p.to_string_lossy().into_owned());
    (name, folder, full)
}

/// How much of the glow after copying is left at `now`: 1 just after, fading to nothing over
/// [`COPIED_FOR`] seconds; `None` once it has gone or before anything was copied.
fn glow_left(copied_at: Option<f64>, now: f64) -> Option<f64> {
    copied_at
        .map(|at| 1.0 - ((now - at) / COPIED_FOR).clamp(0.0, 1.0))
        .filter(|left| *left > 0.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_file_label_shows_name_folder_and_copies_the_full_path() {
        let path = std::path::Path::new("models").join("tower.curva");
        let (name, folder, full) = super::path_parts(Some(&path), "Untitled".to_owned());
        assert_eq!(name, "tower.curva");
        assert_eq!(folder, Some(format!("models{}", std::path::MAIN_SEPARATOR)));
        assert_eq!(full, path.to_string_lossy());
        let untitled = super::path_parts(None, "Untitled".to_owned());
        assert_eq!(
            untitled,
            ("Untitled".to_owned(), None, "Untitled".to_owned())
        );
    }

    #[test]
    fn a_deep_folder_is_shortened_to_fit_under_the_name() {
        let folder = "/home/ana/projects/2026/Riverside House/Drawings/Phase 2";
        let fits = |text: &str| text.chars().count() <= 32;
        assert_eq!(super::shortened_path(folder, fits), "/…/Drawings/Phase 2");
    }

    #[test]
    fn the_copy_glow_fades_out_and_then_is_gone() {
        assert_eq!(super::glow_left(None, 5.0), None);
        assert_eq!(super::glow_left(Some(5.0), 5.0), Some(1.0));
        let halfway = super::glow_left(Some(5.0), 5.0 + super::COPIED_FOR / 2.0).unwrap();
        assert!((halfway - 0.5).abs() < 1e-9);
        assert_eq!(
            super::glow_left(Some(5.0), 5.0 + super::COPIED_FOR + 0.01),
            None
        );
    }

    #[test]
    fn a_long_path_is_shortened_in_the_middle_keeping_the_file_name() {
        let fits = |limit: usize| move |text: &str| text.chars().count() <= limit;
        let path = r"V:\projects\client\2026\tower.curva";
        assert_eq!(super::shortened_path(path, fits(100)), path);
        assert_eq!(
            super::shortened_path(path, fits(26)),
            r"V:\…\2026\tower.curva"
        );
        assert_eq!(super::shortened_path(path, fits(20)), r"V:\…\tower.curva");
        assert_eq!(super::shortened_path(path, fits(12)), "tower.curva");
        assert_eq!(
            super::shortened_path("/home/me/models/tower.curva", fits(22)),
            "/…/models/tower.curva"
        );
    }

    use super::*;

    #[test]
    fn the_specialization_pill_sits_its_names_side_by_side_centred() {
        let segments = ui_kit::pill_segments(&[60.0, 90.0, 70.0, 56.0], 500.0);
        assert_eq!(segments.len(), 4);
        for pair in segments.windows(2) {
            assert!((pair[0].1 - pair[1].0).abs() < 1e-4, "touching, in order");
        }
        let (left, right) = (segments[0].0, segments[3].1);
        assert!(((left + right) / 2.0 - 500.0).abs() < 1e-4, "centred");
        assert!((segments[1].1 - segments[1].0 - (90.0 + 2.0 * ui_kit::PILL_PAD.x)).abs() < 1e-4);
        let names_and_room = 60.0 + 90.0 + 70.0 + 56.0 + 8.0 * ui_kit::PILL_PAD.x;
        assert!(
            (right - left - names_and_room).abs() < 1e-4,
            "no wider than its names and the room round them"
        );
    }
}
