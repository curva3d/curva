//! The Styles panel (spec `styles-panel.md`, plan `ui-frame.md` §7d): the styles of one kind of
//! object, with how many use each; and the chosen one, its layers drawn to scale over their rows,
//! or its sizes. Everything is changed in place, each change one undo step with the objects that
//! follow it. The rules are in `curva_architecture::style_edit`; the rows are in `rows`.

mod rows;

use crate::*;
use curva_architecture::style::{Error, Kind, Styles};
use curva_architecture::style_edit;
use curva_architecture::style_panel::{PanelError, Row};

/// The kinds of object that take a style, with the keys of their names.
const KINDS: [(Kind, &str); 6] = [
    (Kind::Wall, "ui.styles.walls"),
    (Kind::Slab, "ui.styles.slabs"),
    (Kind::Column, "ui.styles.columns"),
    (Kind::Beam, "ui.styles.beams"),
    (Kind::Door, "ui.styles.doors"),
    (Kind::Window, "ui.styles.windows"),
];

/// What the Styles panel remembers between frames.
pub(crate) struct StylesUi {
    kind: Kind,
    /// The style shown under the list.
    chosen: String,
    /// The layer picked in it, by its number, or the size, by its name.
    layer: Option<u32>,
    size: Option<String>,
}

impl Default for StylesUi {
    fn default() -> Self {
        Self {
            kind: Kind::Wall,
            chosen: String::new(),
            layer: None,
            size: None,
        }
    }
}

impl StylesUi {
    /// The kind shown, for the window checks.
    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }

    /// The layer picked, for the window checks.
    pub(crate) fn picked_layer(&self) -> Option<u32> {
        self.layer
    }
}

/// A change to the chosen style's layers or sizes.
type Edit = Box<dyn FnOnce(&mut Styles, Kind, &str) -> Result<(), Error>>;

/// What was asked for, done after the panel is drawn.
enum Asked {
    Kind(Kind),
    Choose(String),
    Add,
    Copy,
    Delete,
    Rename(String),
    PickLayer(u32),
    PickSize(String),
    Change(Edit),
}

impl Curva {
    /// Opens the Styles panel on the style `name` of `kind`.
    pub(crate) fn edit_style(&mut self, kind: Kind, name: &str) {
        self.frames.styles_ui = StylesUi {
            kind,
            chosen: name.to_owned(),
            ..StylesUi::default()
        };
        self.open_piece(layout::Piece::ObjectStyles);
    }

    /// The Styles panel's contents.
    pub(crate) fn object_styles_panel(&mut self, ui: &mut egui::Ui) {
        let kind = self.frames.styles_ui.kind;
        let listed = style_edit::rows(&self.doc, kind);
        let list = listed.as_deref().unwrap_or_default();
        if !list
            .iter()
            .any(|row| row.name == self.frames.styles_ui.chosen)
        {
            let first = list.first().map(|row| row.name.clone());
            self.frames.styles_ui.chosen = first.unwrap_or_default();
        }
        let mut asked = self.styles_head(ui, list);
        ui_kit::scroll(ui, ui_kit::Scroll::Down, |ui| {
            if list.is_empty() {
                let key = if listed.is_err() {
                    "ui.styles.unreadable"
                } else {
                    "ui.styles.none"
                };
                ui.label(ui_kit::quiet(self.text.render(&Message::new(key))));
                return;
            }
            asked = self.styles_list(ui, list).or(asked.take());
            asked = self.chosen_style(ui, list).or(asked.take());
        });
        if let Some(asked) = asked {
            self.styles_asked(asked);
        }
    }

    /// The kind, and the buttons that add, copy and delete a style.
    fn styles_head(&self, ui: &mut egui::Ui, list: &[Row]) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let state = &self.frames.styles_ui;
        let row = list.iter().find(|row| row.name == state.chosen);
        // Why it can't be deleted is said on the button, which stays where it is.
        let (can_delete, delete) = match row {
            None => (false, say("ui.styles.delete")),
            Some(row) if row.built_in => (false, say("ui.styles.built_in")),
            Some(row) if row.users > 0 => {
                let users = row.users.to_string();
                let words = Message::with("ui.styles.in_use", vec![users]);
                (false, self.text.render(&words))
            }
            Some(_) => (true, say("ui.styles.delete")),
        };
        let buttons = [
            ("list.add", true, say("ui.styles.add")),
            ("copy", row.is_some(), say("ui.styles.copy")),
            ("layer.delete", can_delete, delete),
        ];
        let mut asked = None;
        let clicked = ui_kit::end_icons(ui, &buttons, |ui| {
            ui_kit::field_row(ui, &say("ui.styles.kind"), |ui| {
                let shown = KINDS.iter().find(|(kind, _)| *kind == state.kind);
                let shown = say(shown.map_or("", |(_, name)| *name));
                ui_kit::dropdown(ui, "style kind", shown, |ui| {
                    for (kind, name) in KINDS {
                        if ui_kit::choice(ui, kind == state.kind, say(name)).clicked() {
                            asked = Some(Asked::Kind(kind));
                        }
                    }
                });
            });
        });
        match clicked {
            Some(0) => Some(Asked::Add),
            Some(1) => Some(Asked::Copy),
            Some(_) => Some(Asked::Delete),
            None => asked,
        }
    }

    /// Every style of the kind: its name, its thickness or how many sizes, and how many use it.
    fn styles_list(&self, ui: &mut egui::Ui, list: &[Row]) -> Option<Asked> {
        let state = &self.frames.styles_ui;
        let styles = style_edit::styles_of(&self.doc).ok()?;
        let mut asked = None;
        ui_kit::with_row_gap(ui, 0.0, |ui| {
            for row in list {
                let holds = match styles.layers(state.kind, &row.name) {
                    Some(layers) => {
                        self.length_shown(layers.iter().map(|l| l.layer.thickness).sum())
                    }
                    None => self.sizes_counted(&styles, &row.name),
                };
                let used = self.used_words(row.users);
                let response = ui_kit::list_row(ui, false, row.name == state.chosen, |ui| {
                    ui_kit::row_cells(ui, &ui_kit::STYLE_LIST, |ui, cell| match cell {
                        0 => ui_kit::row_words(ui, row.name.as_str()),
                        1 => ui_kit::cell_end(ui, |ui| ui_kit::row_words(ui, holds.as_str())),
                        _ => ui_kit::cell_end(ui, |ui| {
                            ui_kit::row_words(ui, ui_kit::quiet(used.as_str()));
                        }),
                    });
                });
                if response.clicked() {
                    asked = Some(Asked::Choose(row.name.clone()));
                }
            }
        });
        asked
    }

    fn sizes_counted(&self, styles: &Styles, name: &str) -> String {
        let count = styles
            .sizes(self.frames.styles_ui.kind, name)
            .map_or(0, <[_]>::len);
        let words = match count {
            1 => Message::new("ui.styles.one_size"),
            count => Message::with("ui.styles.sizes", vec![count.to_string()]),
        };
        self.text.render(&words)
    }

    /// A thickness in metres as the model's unit writes it, without the unit.
    fn length_shown(&self, metres: f64) -> String {
        let shown = metres * 1000.0 / self.doc.state().unit.millimetres();
        let text = format!("{shown:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }

    /// A length typed in the model's unit, in metres.
    fn length_typed(&self, text: &str) -> Option<f64> {
        let unit = self.doc.state().unit;
        let value = curva_document::units::parse_length(text, unit)?;
        Some(value * unit.millimetres() / 1000.0)
    }

    fn styles_asked(&mut self, asked: Asked) {
        let (kind, chosen) = {
            let state = &self.frames.styles_ui;
            (state.kind, state.chosen.clone())
        };
        let mut done: Result<Option<String>, PanelError> = Ok(None);
        match asked {
            Asked::Kind(kind) => {
                self.frames.styles_ui = StylesUi {
                    kind,
                    ..StylesUi::default()
                };
            }
            Asked::Choose(name) => done = Ok(Some(name)),
            Asked::PickLayer(id) => self.frames.styles_ui.layer = Some(id),
            Asked::PickSize(name) => self.frames.styles_ui.size = Some(name),
            Asked::Add => self.undoable(|doc| done = style_edit::add(doc, kind).map(Some)),
            Asked::Copy => {
                self.undoable(|doc| done = style_edit::duplicate(doc, kind, &chosen).map(Some));
            }
            Asked::Delete => self.undoable(|doc| {
                done = style_edit::delete(doc, kind, &chosen).map(|()| None);
            }),
            Asked::Rename(to) => self.undoable(|doc| {
                done = style_edit::rename(doc, kind, &chosen, &to).map(|()| Some(to));
            }),
            Asked::Change(edit) => self.undoable(|doc| {
                let changed =
                    style_edit::change(doc, kind, &chosen, |styles| edit(styles, kind, &chosen));
                done = changed.map(|()| None);
            }),
        }
        match done {
            Ok(Some(name)) => {
                self.frames.styles_ui = StylesUi {
                    kind,
                    chosen: name,
                    ..StylesUi::default()
                };
            }
            Ok(None) => {}
            Err(problem) => {
                let why = vec![problem.to_string()];
                let words = Message::with("ui.styles.refused", why);
                self.processor.note(self.text.render(&words));
            }
        }
    }
}
