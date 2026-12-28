//! `DependentView`: makes a dependent view of a saved view, a crop of it that follows it (spec
//! `layouts-and-views-panels.md` §5.6). The dependent takes its camera, style, scale and layers from
//! the view, keeps its own crop, and is listed in the view's folder. One undo step.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct DependentView {
    /// The view the new one will depend on, once it is chosen.
    view: Option<String>,
}

impl Command for DependentView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        // Enter on the name step takes the default name, as a typed empty name does.
        let answer = match answer {
            Some(Answer::Empty) => Some(Answer::Path(String::new())),
            other => other,
        };
        match (self.view.take(), answer) {
            (None, None) => Step::Ask(Request::new("prompt.dependentview.view", Kind::Path)),
            (None, Some(Answer::Path(name))) => match doc.saved_view(name.trim()) {
                // One level only: a dependent view cannot be the view another depends on.
                Some(view) if view.depends_on.is_some() => Step::Failed(Message::with(
                    "error.view_is_dependent",
                    vec![view.name.clone()],
                )),
                Some(view) => {
                    self.view = Some(view.name.clone());
                    Step::Ask(Request {
                        allow_empty: true,
                        ..Request::new("prompt.dependentview.name", Kind::Path)
                    })
                }
                None => Step::Failed(Message::with("error.no_view", vec![name.trim().to_owned()])),
            },
            (Some(parent), Some(Answer::Path(new))) => {
                let found = doc
                    .saved_view(&parent)
                    .map(|view| (view.id, view.depends_on));
                let Some((parent_id, parent_depends)) = found else {
                    return Step::Failed(Message::with("error.no_view", vec![parent]));
                };
                if parent_depends.is_some() {
                    return Step::Failed(Message::with("error.view_is_dependent", vec![parent]));
                }
                // Enter takes the next free name after `<parent> dependent`.
                let new = match new.trim() {
                    "" => doc.unused_view_name(&format!("{parent} dependent")),
                    typed => typed.to_owned(),
                };
                if doc.saved_view(&new).is_some() {
                    return Step::Failed(Message::with("error.view_name_taken", vec![new]));
                }
                match doc.add_dependent_view(parent_id, &new) {
                    Some(_) => {
                        Step::Done(Some(Message::with("done.dependentview", vec![parent, new])))
                    }
                    None => Step::Failed(Message::with("error.no_view", vec![parent])),
                }
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, SavedView, ViewCrop};

    fn view(name: &str) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: Some("Plans".to_owned()),
            scale: Some(0.02),
            section_cut: None,
            depends_on: None,
        }
    }

    #[test]
    fn a_dependent_view_follows_its_parent_scale_and_keeps_its_own_crop() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let parent = doc.saved_view("Plan").unwrap().id;
        run(&mut doc, &["DependentView", "Plan", ""]);
        let dependent = doc.saved_view("Plan dependent").unwrap().clone();
        assert_eq!(dependent.depends_on, Some(parent));
        assert_eq!(dependent.folder.as_deref(), Some("Plans"));
        let crop = ViewCrop {
            min: [0.0, 0.0],
            max: [5.0, 5.0],
        };
        assert!(doc.set_view_crop_by_id(dependent.id, Some(crop)));
        assert!(doc.set_view_scale(parent, Some(0.01)));
        let shown = doc.effective_view(dependent.id).unwrap();
        assert_eq!(shown.scale, Some(0.01));
        assert_eq!(shown.crop, Some(crop));
        assert_eq!(shown.name, "Plan dependent");
    }

    #[test]
    fn making_a_dependent_is_one_undo_step_and_undo_takes_it_away() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        run(&mut doc, &["DependentView", "Plan", "Crop"]);
        assert!(doc.saved_view("Crop").is_some());
        assert!(doc.undo());
        assert!(doc.saved_view("Crop").is_none());
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn a_dependent_of_a_dependent_is_refused() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        run(&mut doc, &["DependentView", "Plan", "Crop"]);
        run(&mut doc, &["DependentView", "Crop", "Crop again"]);
        assert!(doc.saved_view("Crop again").is_none());
        assert_eq!(doc.views().len(), 2);
    }

    #[test]
    fn a_locked_parent_can_have_a_dependent_and_the_dependent_is_not_locked() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        assert!(doc.set_view_locked("Plan", true));
        run(&mut doc, &["DependentView", "Plan", "Crop"]);
        let dependent = doc.saved_view("Crop").unwrap();
        assert!(!dependent.locked);
        assert!(dependent.depends_on.is_some());
    }
}
