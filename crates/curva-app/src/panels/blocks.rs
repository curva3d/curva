//! The Blocks panel, and reading linked blocks again.

use crate::*;

impl Curva {
    /// The Blocks panel (spec `docs/specs/blocks.md` §3): each definition with its instance
    /// count and, if linked, its file; buttons to insert, select, update, embed and delete.
    pub(crate) fn blocks_panel(&mut self, ui: &mut egui::Ui) {
        let definitions: Vec<_> = self.doc.listed_definitions().cloned().collect();
        if definitions.is_empty() {
            ui.label(self.text.render(&Message::new("ui.blocks.none")));
            return;
        }
        for definition in &definitions {
            self.block_card(ui, definition);
            ui.add_space(ui_kit::CHIP_GAP);
        }
    }

    /// One block: its name and how many are placed, its file if it is linked, and its buttons.
    fn block_card(&mut self, ui: &mut egui::Ui, definition: &curva_document::BlockDefinition) {
        let id = definition.id;
        let count = self.doc.instances_of(id).len();
        let placed = Message::with("ui.blocks.count", vec![count.to_string()]);
        let placed = self.text.render(&placed);
        let key = ui.make_persistent_id(("block", id));
        let row = ui_kit::named_row(ui, key, None, &definition.name, |ui| {
            ui.label(placed);
        });
        if let Some(name) = row.renamed {
            self.undoable(|doc| doc.rename_definition(id, name));
        }
        if let Some(path) = &definition.linked {
            let name = self.text.render(&Message::new("ui.blocks.linked"));
            ui_kit::fact_row(ui, &name, path);
        }
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            let mut button = |key: &'static str, enabled: bool| {
                let word = self.text.render(&Message::new(key));
                if ui.add_enabled(enabled, egui::Button::new(word)).clicked() {
                    chosen = Some(key);
                }
            };
            button("ui.blocks.insert", true);
            button("ui.blocks.select", true);
            if definition.linked.is_some() {
                button("ui.blocks.update", true);
                button("ui.blocks.embed", true);
            }
            button("ui.blocks.delete", count == 0);
        });
        let command = match chosen {
            Some("ui.blocks.insert") => "insert",
            Some("ui.blocks.select") => "selblockinstancenamed",
            Some("ui.blocks.update") => return self.reload_linked(true),
            Some("ui.blocks.embed") => return self.undoable(|doc| doc.embed_definition(id)),
            Some("ui.blocks.delete") => {
                return self.undoable(|doc| {
                    doc.delete_definition(id);
                });
            }
            _ => return,
        };
        self.run_from_button(command);
        self.processor.submit(&mut self.doc, &definition.name);
    }

    /// Reads linked block definitions again from their files: those whose file changed since it
    /// was last read, or all with `force`.
    pub(crate) fn reload_linked(&mut self, force: bool) {
        let linked: Vec<(u64, String)> = self
            .doc
            .definitions()
            .iter()
            .filter_map(|d| d.linked.clone().map(|path| (d.id, path)))
            .collect();
        for (id, path) in linked {
            let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let seen = self.linked_seen.get(&path).copied();
            if !force && modified.is_some() && seen == modified {
                continue;
            }
            match Document::open(std::path::Path::new(&path)) {
                Ok(opened) => {
                    self.doc.set_definition_objects(
                        id,
                        opened
                            .state()
                            .objects
                            .iter()
                            .map(|o| curva_document::Object::clone(o))
                            .collect(),
                    );
                    if let Some(when) = modified {
                        self.linked_seen.insert(path.clone(), when);
                    }
                }
                Err(error) => self.processor.note(format!("{path}: {}", error.0)),
            }
        }
    }
}
