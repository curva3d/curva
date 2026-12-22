//! Layouts made from others: a copy beside one, one from the clipboard or from a template; and the
//! question before one is deleted.

use super::{Asked, Row};
use crate::*;

impl Curva {
    /// A copy of a layout beside it, with its title block and annotation, and with copies of its
    /// views when `views`.
    pub(super) fn duplicate_layout(&mut self, id: u64, views: bool) {
        let layouts = self.doc.layouts();
        let Some(index) = layouts.iter().position(|layout| layout.id == id) else {
            return;
        };
        let title = sheets::layout_title(&self.text, &layouts[index], index);
        let name = Message::with("ui.layouts.copy_of", vec![title]);
        let name = self.text.render(&name);
        let mut copy = None;
        self.undoable(|doc| {
            copy = if views {
                doc.duplicate_sheet_with_views(id, name)
            } else {
                doc.duplicate_sheet(id, name)
            };
        });
        if let Some(copy) = copy {
            self.rename_row(Row::Layout(copy));
        }
    }

    /// In the plus menu: a new layout from each template, and the one on the clipboard.
    pub(super) fn templates_and_paste(&self, ui: &mut egui::Ui) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let templates = self.doc.templates();
        let mut asked = None;
        ui.separator();
        if !templates.is_empty() {
            ui_kit::menu_more(ui, say("ui.layout.from_template"), |ui| {
                for template in templates {
                    if ui_kit::menu_item(ui, true, template.name.clone(), None).clicked() {
                        asked = Some(Asked::FromTemplate(template.id));
                        ui.close();
                    }
                }
            });
        }
        let held = self.frames.layouts_ui.clip.is_some();
        if ui_kit::menu_item(ui, held, say("ui.layouts.paste"), None).clicked() {
            asked = Some(Asked::Paste);
        }
        asked
    }

    pub(super) fn paste_layout(&mut self) {
        let Some(clip) = self.frames.layouts_ui.clip.clone() else {
            return;
        };
        let mut made = None;
        self.undoable(|doc| made = doc.paste_layout(&clip));
        if let Some(made) = made {
            self.rename_row(Row::Layout(made));
        }
    }

    /// A new layout from a template, named after it, with a number when the name is taken.
    pub(super) fn new_from_template(&mut self, template: u64) {
        let Some(base) = self.doc.layout(template).map(|t| t.name.clone()) else {
            return;
        };
        let taken = |name: &String| self.doc.layouts().iter().any(|l| l.name == *name);
        let name = (1..)
            .map(|number| format!("{base} {number}"))
            .find(|name| !taken(name))
            .unwrap_or_default();
        let mut made = None;
        self.undoable(|doc| made = doc.new_layout_from_template(template, name));
        if let Some(made) = made {
            self.open_view(open_views::Wanted::Sheet(made));
        }
    }

    /// Asked before a layout is deleted, naming the views on it, which stay.
    pub(crate) fn delete_layout_question(&mut self, ctx: &egui::Context) {
        let Some(id) = self.frames.layouts_ui.deleting else {
            return;
        };
        let details = self.doc.details_on(id);
        let views = details
            .iter()
            .filter_map(|(detail, _)| self.doc.detail_view(detail.frame));
        let views: Vec<String> = views.map(|view| view.name.clone()).collect();
        let name = self.sheet_number(id);
        let why = if views.is_empty() {
            Message::with("ui.layouts.delete_ask", vec![name])
        } else {
            Message::with("ui.layouts.delete_views", vec![name, views.join(", ")])
        };
        let why = self.text.render(&why);
        match self.delete_question(ctx, "ui.layouts.delete_title", why) {
            Some(true) => {
                self.frames.layouts_ui.deleting = None;
                if self.open_layout() == Some(id) {
                    self.go_to_space(None);
                }
                self.undoable(|doc| doc.delete_layout(id));
            }
            Some(false) => self.frames.layouts_ui.deleting = None,
            None => {}
        }
    }
}
