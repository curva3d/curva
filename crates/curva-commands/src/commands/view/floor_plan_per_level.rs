//! `FloorPlanPerLevel`: makes a plan view for each level, copied from a Top view the user names,
//! each looking down at its level's cut plane. The levels are typed separated by commas; Enter
//! takes every level. One undo step takes them all back.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct FloorPlanPerLevel {
    /// The Top view the plans are copied from, once it is named.
    base: Option<u64>,
}

impl Command for FloorPlanPerLevel {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        // Enter on the levels step takes every level, as an empty list does.
        let answer = match answer {
            Some(Answer::Empty) => Some(Answer::Path(String::new())),
            other => other,
        };
        match (self.base, answer) {
            (None, None) => Step::Ask(Request::new("prompt.floorplan.base", Kind::Path)),
            (None, Some(Answer::Path(name))) => {
                let name = name.trim().to_owned();
                match doc.saved_view(&name) {
                    Some(view) if view.kind == "Top" => {
                        self.base = Some(view.id);
                        Step::Ask(Request {
                            allow_empty: true,
                            ..Request::new("prompt.floorplan.levels", Kind::Path)
                        })
                    }
                    Some(_) => Step::Failed(Message::with("error.floorplan_base", vec![name])),
                    None => Step::Failed(Message::with("error.no_view", vec![name])),
                }
            }
            (Some(base), Some(Answer::Path(typed))) => {
                let ids = match level_ids(doc, &typed) {
                    Ok(ids) => ids,
                    Err(message) => return Step::Failed(message),
                };
                match doc.add_plan_views(base, &ids) {
                    Some(views) => Step::Done(Some(Message::with(
                        "done.floorplan",
                        vec![views.len().to_string()],
                    ))),
                    None => unexpected(),
                }
            }
            _ => unexpected(),
        }
    }
}

/// The ids of the levels named in `typed`, separated by commas; every level if none is named. The
/// failure is the message for a model with no levels, or for the first name that is no level.
pub(super) fn level_ids(doc: &Document, typed: &str) -> Result<Vec<u64>, Message> {
    let levels = &doc.state().levels;
    if levels.list().is_empty() {
        return Err(Message::new("error.floorplan_no_levels"));
    }
    let names: Vec<&str> = typed
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        return Ok(levels.list().iter().map(|level| level.id).collect());
    }
    names
        .into_iter()
        .map(|name| match levels.named(name) {
            Some(level) => Ok(level.id),
            None => Err(Message::with(
                "error.floorplan_no_level",
                vec![name.to_owned()],
            )),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, SavedView};

    fn top(name: &str) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [1.0, 2.0, 0.0],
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
            folder: None,
            scale: None,
            section_cut: None,
            depends_on: None,
        }
    }

    #[test]
    fn each_level_gets_a_plan_at_its_cut_plane_and_one_undo_takes_them_back() {
        let mut doc = Document::default();
        doc.add_level("Ground", 0.0).expect("a level");
        doc.add_level("First", 3000.0).expect("a level");
        doc.save_view(top("Top"));
        run(&mut doc, &["FloorPlanPerLevel", "Top", ""]);
        assert_eq!(doc.views().len(), 3);
        let cut = |name: &str| {
            doc.state()
                .levels
                .named(name)
                .expect("the level")
                .cut_height
        };
        let (ground, first) = (cut("Ground"), cut("First"));
        assert_eq!(
            doc.saved_view("Plan, Ground").expect("a plan").target,
            [1.0, 2.0, ground]
        );
        assert_eq!(
            doc.saved_view("Plan, First").expect("a plan").target,
            [1.0, 2.0, 3000.0 + first]
        );
        assert!(doc.undo());
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn only_the_levels_named_are_planned_and_an_unknown_name_changes_nothing() {
        let mut doc = Document::default();
        doc.add_level("Ground", 0.0).expect("a level");
        doc.add_level("First", 3000.0).expect("a level");
        doc.add_level("Roof", 6000.0).expect("a level");
        doc.save_view(top("Top"));
        run(&mut doc, &["FloorPlanPerLevel", "Top", "first, Roof"]);
        assert_eq!(doc.views().len(), 3);
        assert!(doc.saved_view("Plan, Ground").is_none());
        let processor = run(&mut doc, &["FloorPlanPerLevel", "Top", "Cellar"]);
        assert!(processor.log().last().unwrap().contains("Cellar"));
        assert_eq!(doc.views().len(), 3);
    }

    #[test]
    fn a_view_that_is_not_a_top_view_is_refused() {
        let mut doc = Document::default();
        doc.add_level("Ground", 0.0).expect("a level");
        let mut front = top("Front");
        front.kind = "Front".to_owned();
        doc.save_view(front);
        let processor = run(&mut doc, &["FloorPlanPerLevel", "Front", ""]);
        assert!(processor.log().last().unwrap().contains("Front"));
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn a_model_without_levels_makes_no_plans() {
        let mut doc = Document::default();
        doc.save_view(top("Top"));
        run(&mut doc, &["FloorPlanPerLevel", "Top", ""]);
        assert_eq!(doc.views().len(), 1);
    }
}
