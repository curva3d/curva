//! Editing text in place (spec `annotation.md` §2): double-clicking a note, a leader's note or a
//! dimension's typed text opens its words in a small editor beside it, as Rhino does. Ctrl+Enter or clicking away keeps the change, as one
//! undo step; Escape leaves the note as it was.

use crate::*;
use curva_document::annotation::Annotation;

/// A note being edited.
pub(crate) struct EditingText {
    /// The note.
    id: u64,
    /// Its words as they are being typed.
    words: String,
    /// Where the editor opens, on screen.
    at: egui::Pos2,
    /// Whether the editor has been given the keyboard yet.
    focused: bool,
}

/// The note being edited, if any.
#[derive(Default)]
pub(crate) struct TextEditing {
    pub(crate) open: Option<EditingText>,
}

impl Curva {
    /// Opens the editor when a note is double-clicked; returns whether one was.
    pub(crate) fn text_double_click(
        &mut self,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if !response.double_clicked() || self.processor.is_running() {
            return false;
        }
        let Some(at) = response.interact_pointer_pos() else {
            return false;
        };
        let local = at - response.rect.min;
        let screen = [f64::from(local.x), f64::from(local.y)];
        let camera = self.panes[pane].camera;
        let Some(id) = self.outlines.pick(&camera, screen, size, PICK_REACH) else {
            return false;
        };
        let Some(Shape::Annotation(annotation)) = self
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| o.shape.clone())
        else {
            return false;
        };
        let words = match &annotation {
            Annotation::Text(text) => text.content.clone(),
            Annotation::Leader(leader) => leader.content.clone(),
            Annotation::Dimension(dimension) => dimension.text.clone().unwrap_or_default(),
            _ => return false,
        };
        self.text_editing.open = Some(EditingText {
            id,
            words,
            at,
            focused: false,
        });
        true
    }

    /// The editor, while a note is being edited.
    pub(crate) fn text_editor(&mut self, ctx: &egui::Context) {
        let Some(editing) = self.text_editing.open.as_mut() else {
            return;
        };
        let mut keep = false;
        let mut cancel = false;
        egui::Area::new(egui::Id::NULL.with("text editor"))
            .fixed_pos(editing.at + ui_kit::BESIDE_POINTER)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui_kit::lit_panel_frame().show(ui, |ui| {
                    let edit = ui.add(
                        egui::TextEdit::multiline(&mut editing.words)
                            .desired_rows(3)
                            .desired_width(ui_kit::TEXT_BOX),
                    );
                    if !editing.focused {
                        edit.request_focus();
                        editing.focused = true;
                    }
                    let (enter, escape) = ui.input(|input| {
                        (
                            input.modifiers.command && input.key_pressed(egui::Key::Enter),
                            input.key_pressed(egui::Key::Escape),
                        )
                    });
                    keep = enter || edit.lost_focus() && !escape;
                    cancel = escape;
                    ui.label(ui_kit::caption(
                        self.text.render(&Message::new("ui.text.editing")),
                    ));
                });
            });
        if cancel {
            self.text_editing.open = None;
        } else if keep {
            let Some(editing) = self.text_editing.open.take() else {
                return;
            };
            let current = self
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == editing.id)
                .map(|o| o.shape.clone());
            if let Some(Shape::Annotation(annotation)) = current
                && let Some(changed) = reworded(&annotation, &editing.words)
            {
                self.undoable(|doc| {
                    doc.replace_shape(editing.id, Shape::Annotation(changed));
                });
            }
        }
    }
}

/// The annotation with its words set to `words`, or `None` when nothing changes or the words are
/// refused. A note or leader keeps its words unless they are blank; a dimension's typed text is
/// cleared when blank, so it shows its measured value again.
pub(crate) fn reworded(annotation: &Annotation, words: &str) -> Option<Annotation> {
    match annotation {
        Annotation::Text(text) => {
            if words.trim().is_empty() || text.content == words {
                return None;
            }
            Some(Annotation::Text(curva_document::annotation::Text {
                content: words.to_owned(),
                ..text.clone()
            }))
        }
        Annotation::Leader(leader) => {
            if words.trim().is_empty() || leader.content == words {
                return None;
            }
            Some(Annotation::Leader(curva_document::annotation::Leader {
                content: words.to_owned(),
                ..leader.clone()
            }))
        }
        Annotation::Dimension(dimension) => {
            let typed = (!words.trim().is_empty()).then(|| words.to_owned());
            if dimension.text == typed {
                return None;
            }
            Some(Annotation::Dimension(
                curva_document::annotation::Dimension {
                    text: typed,
                    text_offset: None,
                    ..dimension.clone()
                },
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::reworded;
    use curva_document::annotation::{Annotation, Dimension, DimensionKind, Leader, Text};

    fn note(content: &str) -> Annotation {
        Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: content.to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: Default::default(),
            style: 0,
        })
    }

    fn dimension(text: Option<&str>) -> Annotation {
        Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0; 3],
            second: [10.0, 0.0, 0.0],
            line: [5.0, 4.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: text.map(str::to_owned),
            text_offset: None,
        })
    }

    #[test]
    fn a_note_takes_new_words_and_refuses_blank_ones() {
        assert!(matches!(
            reworded(&note("old"), "new"),
            Some(Annotation::Text(t)) if t.content == "new"
        ));
        assert!(reworded(&note("old"), "   ").is_none());
        assert!(reworded(&note("old"), "old").is_none());
    }

    #[test]
    fn a_leader_takes_new_words_and_keeps_its_points() {
        let leader = Annotation::Leader(Leader {
            points: vec![[0.0; 3], [5.0, 5.0, 0.0]],
            content: "old".to_owned(),
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            landing: false,
            style: 0,
        });
        match reworded(&leader, "new") {
            Some(Annotation::Leader(l)) => {
                assert_eq!(l.content, "new");
                assert_eq!(l.points.len(), 2);
            }
            _ => panic!("the leader should take the new words"),
        }
    }

    #[test]
    fn a_dimension_typed_text_is_set_and_blank_clears_it() {
        assert!(matches!(
            reworded(&dimension(None), "about 10"),
            Some(Annotation::Dimension(d)) if d.text.as_deref() == Some("about 10")
        ));
        assert!(matches!(
            reworded(&dimension(Some("about 10")), "  "),
            Some(Annotation::Dimension(d)) if d.text.is_none()
        ));
        assert!(reworded(&dimension(None), "").is_none());
    }
}
