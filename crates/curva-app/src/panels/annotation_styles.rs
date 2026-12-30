//! The Annotation Styles panel (spec `annotation.md` §1; Rhino's Document Properties >
//! Annotation Styles, `docs/commands/rhino-annotation-styles.md`): every style with which one is
//! current, its name, font and text height, and buttons to copy it or delete it if unused.

use crate::*;

/// What a row asks for, done after the list is drawn.
enum StyleAction {
    Current(u64),
    Copy(u64),
    Delete(u64),
    Change(curva_document::annotation::AnnotationStyle),
}

type Style = curva_document::annotation::AnnotationStyle;

impl Curva {
    /// The Annotation Styles panel's contents.
    pub(crate) fn annotation_styles_panel(&mut self, ui: &mut egui::Ui) {
        let styles = self.doc.annotation_styles();
        let current = self.doc.current_annotation_style();
        let in_use = self.styles_in_use();
        let mut action = None;
        for style in &styles {
            let used = in_use.contains(&style.id);
            let deletable = !used && styles.len() > 1;
            let chosen = self.style_card(ui, style, style.id == current, used, deletable);
            action = chosen.or(action);
            ui.add_space(ui_kit::CHIP_GAP);
        }
        if let Some(action) = action {
            self.style_action(action, &styles);
        }
    }

    /// The styles some text, dimension or leader uses; dots and hatches have none.
    fn styles_in_use(&self) -> std::collections::BTreeSet<u64> {
        self.doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(
                    curva_document::annotation::Annotation::Dot(_)
                    | curva_document::annotation::Annotation::Hatch(_),
                ) => None,
                Shape::Annotation(annotation) => Some(annotation.style()),
                _ => None,
            })
            .collect()
    }

    /// One style: whether it is current, its name, and marks to copy it or delete it (only when
    /// no object uses it and it is not the last); then its text height and its font. Returns what
    /// was asked for.
    fn style_card(
        &self,
        ui: &mut egui::Ui,
        style: &Style,
        current: bool,
        used: bool,
        deletable: bool,
    ) -> Option<StyleAction> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut action = None;
        let key = ui.make_persistent_id(("annotation style", style.id));
        let ring = say("ui.annotationstyles.current");
        let row = ui_kit::named_row(ui, key, Some((current, &ring)), &style.name, |ui| {
            let word = say("ui.annotationstyles.delete");
            let delete = ui_kit::icon_switch(ui, deletable, true, "delete", &word);
            let why = if used {
                say("ui.annotationstyles.in_use")
            } else {
                word
            };
            if ui_kit::described(delete, || why.into()).clicked() {
                action = Some(StyleAction::Delete(style.id));
            }
            let word = say("ui.annotationstyles.copy");
            let copy = ui_kit::icon_switch(ui, true, true, "copy", &word);
            if ui_kit::described(copy, || word.into()).clicked() {
                action = Some(StyleAction::Copy(style.id));
            }
        });
        if let Some(ring) = row.ring
            && ui_kit::described(ring, || self.about("ui.annotationstyles.current")).clicked()
        {
            action = Some(StyleAction::Current(style.id));
        }
        if let Some(name) = row.renamed {
            action = Some(StyleAction::Change(Style {
                name,
                ..style.clone()
            }));
        }
        let mut height = style.text_height;
        let unit = if style.imperial { " in" } else { " mm" };
        let typed = ui_kit::field_row(ui, &say("ui.annotationstyles.height"), |ui| {
            let number = egui::DragValue::new(&mut height)
                .range(1e-4..=1e4)
                .speed(0.05)
                .suffix(unit);
            ui.push_id(key, |ui| ui.add(number)).inner
        });
        if typed.changed() {
            action = Some(StyleAction::Change(Style {
                text_height: height,
                ..style.clone()
            }));
        }
        self.style_font(ui, style, key).or(action)
    }

    /// A style's font, changed when the field is left with a different name in it. Left empty,
    /// it is Curva's own.
    fn style_font(&self, ui: &mut egui::Ui, style: &Style, key: egui::Id) -> Option<StyleAction> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let own = say("ui.annotationstyles.own_font");
        let shown = style.font.as_deref().unwrap_or(&own);
        let typed = ui_kit::field_row(ui, &say("ui.annotationstyles.font"), |ui| {
            ui_kit::typed_value(ui, key.with("font"), shown)
        })?;
        let font = (!typed.is_empty() && typed != own).then_some(typed);
        (font != style.font).then(|| {
            StyleAction::Change(Style {
                font,
                ..style.clone()
            })
        })
    }

    /// Carries out what a style's row asked for, as one undo step.
    fn style_action(&mut self, action: StyleAction, styles: &[Style]) {
        match action {
            StyleAction::Current(id) => {
                self.undoable(|doc| doc.set_current_annotation_style(id));
            }
            StyleAction::Copy(id) => {
                let base = self.doc.annotation_style(id).name;
                let mut n = 2;
                while styles.iter().any(|s| s.name == format!("{base} {n}")) {
                    n += 1;
                }
                let name = format!("{base} {n}");
                self.undoable(|doc| {
                    doc.copy_annotation_style(id, name);
                });
            }
            StyleAction::Delete(id) => {
                self.undoable(|doc| {
                    doc.delete_annotation_style(id);
                });
            }
            StyleAction::Change(changed) => {
                let id = changed.id;
                self.undoable(|doc| doc.change_annotation_style(id, |s| *s = changed));
            }
        }
    }
}
