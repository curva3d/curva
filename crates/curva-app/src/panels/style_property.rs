//! The Style row of the Properties panel: the style the selected walls, slabs, doors or windows
//! take. Changing it changes every selected object at once, in one undo step.

use crate::*;
use curva_architecture::style::{give_style, new_style_from_object, shared_kind, style_names};

/// One choice in the Style row's list.
#[derive(Clone, PartialEq)]
enum Pick {
    /// No style, or the style of this name.
    Style(Option<String>),
    /// A new style made from the one selected object.
    New,
}

/// A name for a new style that no style of the kind has yet.
fn free_name(taken: &[String], base: &str) -> String {
    let mut name = base.to_owned();
    let mut n = 2;
    while taken.contains(&name) {
        name = format!("{base} ({n})");
        n += 1;
    }
    name
}

impl Curva {
    /// The Style row: shown when the selected objects all take one kind of style.
    pub(crate) fn style_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let Some(kind) = shared_kind(&self.doc, selection) else {
            return;
        };
        let names = style_names(&self.doc, kind);
        let taken: Vec<Option<String>> = selection
            .iter()
            .filter_map(|&id| self.doc.opo_object(id))
            .map(|object| object.style.as_ref().map(|s| s.name.clone()))
            .collect();
        let mixed = taken.iter().any(|t| t != &taken[0]);
        let shown = if mixed {
            self.text.render(&Message::new("ui.style.mixed"))
        } else {
            taken[0]
                .clone()
                .unwrap_or_else(|| self.text.render(&Message::new("ui.style.none")))
        };
        let current = if mixed { None } else { taken[0].clone() };
        let none = self.text.render(&Message::new("ui.style.none"));
        let new_label = self.text.render(&Message::new("ui.style.new"));
        let single = selection.len() == 1;
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.style.row")));
            let id = ui.scope_id().with("object style");
            let picked = ui_kit::dropdown_sized(ui, id, shown, 120.0, |ui| {
                let mut picked = None;
                if ui_kit::choice(ui, !mixed && current.is_none(), none.clone()).clicked() {
                    picked = Some(Pick::Style(None));
                }
                for name in &names {
                    let chosen = current.as_deref() == Some(name.as_str());
                    if ui_kit::choice(ui, chosen, name.clone()).clicked() {
                        picked = Some(Pick::Style(Some(name.clone())));
                    }
                }
                if single && ui_kit::choice(ui, false, new_label.clone()).clicked() {
                    picked = Some(Pick::New);
                }
                picked
            })
            .inner
            .flatten();
            match picked {
                Some(Pick::Style(name)) => {
                    self.undoable(|doc| {
                        give_style(doc, selection, name.as_deref());
                    });
                }
                Some(Pick::New) => self.make_style_from(selection[0], kind, &names),
                None => {}
            }
        });
    }

    /// Makes a style from the object `id` and gives it to that object alone, or says why it cannot.
    fn make_style_from(&mut self, id: u64, kind: &str, names: &[String]) {
        let name = free_name(
            names,
            &format!(
                "{} {kind}",
                self.text.render(&Message::new("ui.style.new_name"))
            ),
        );
        let mut made = false;
        self.undoable(|doc| made = new_style_from_object(doc, id, &name));
        if !made {
            let line = self.text.render(&Message::new("ui.style.no_numbers"));
            self.notices.push(Notice::new(line, NoticeAction::None));
        }
    }
}
