//! The text drawn on the callout and interior marks, worked out from the views and the sheets they are on,
//! so it cannot go stale. A callout's reference is its view's name, drawn above its box, and under it the
//! number of the sheet its view is on. An interior mark's sheet number goes under each side's letter, for
//! the view of that side (the group's views are in the sides' order). Nothing is shown for a view that is
//! on no numbered sheet. The text is kept in the state (`mark_labels`), so the screen and the paper draw
//! the same marks.

use crate::annotation::{Annotation, Text, TextAlign};
use crate::callout::{PLAN_FRAME, from_plane, mark_box};
use crate::{Document, Shape, State};
use curva_kernel::Curve;
use std::collections::BTreeMap;

/// The height of the text drawn on a mark, in model millimetres.
const LABEL_HEIGHT: f64 = 150.0;
/// How far below a label its sheet number sits, in label heights.
const BELOW: f64 = 1.6;
/// The start of an interior mark's group name; a callout's is "Detail N".
const INTERIOR_PREFIX: &str = "Interior ";

/// The lines of a mark's text, from the state's `mark_labels`. Every mark draws its text this way, on the
/// screen and on paper alike.
#[must_use]
pub fn label_lines(labels: &[Text], state: &State, space: Option<u64>) -> Vec<Curve> {
    labels
        .iter()
        .flat_map(|text| {
            crate::shape::annotation_drawing(&Annotation::Text(text.clone()), state, space).lines
        })
        .collect()
}

impl Document {
    /// The number of the first numbered sheet, in order, that shows one of `views`.
    #[must_use]
    pub fn sheet_number_showing(&self, views: &[u64]) -> Option<String> {
        self.state().layouts.iter().find_map(|layout| {
            let shows = layout.details.iter().any(|detail| {
                self.state()
                    .detail_views
                    .get(&detail.frame)
                    .is_some_and(|view| views.contains(view))
            });
            if shows {
                layout.number().filter(|n| !n.is_empty()).map(str::to_owned)
            } else {
                None
            }
        })
    }

    /// Works every mark's text out again from its views and sheets, and keeps it in the state. Called after
    /// each change, undo, redo, sheet number edit and file open, as the section numbers are.
    pub(crate) fn refresh_mark_labels(&mut self) {
        let mut labels: BTreeMap<u64, Vec<Text>> = BTreeMap::new();
        let style = self.current_annotation_style();
        let marks: Vec<(u64, Vec<u64>)> = self
            .state()
            .group_views
            .iter()
            .map(|(group, views)| (*group, views.clone()))
            .collect();
        for (group, views) in marks {
            // The owner is the group's first curve: the one the marks' text is drawn with.
            let Some(owner) = self
                .state()
                .objects
                .iter()
                .filter(|o| o.group == Some(group) && matches!(o.shape, Shape::Curve(_)))
                .map(|o| o.id)
                .min()
            else {
                continue;
            };
            let letters: Vec<Text> = self
                .state()
                .objects
                .iter()
                .filter(|o| o.group == Some(group))
                .filter_map(|o| match &o.shape {
                    Shape::Annotation(Annotation::Text(text)) => Some(text.clone()),
                    _ => None,
                })
                .collect();
            let name = self
                .state()
                .group_names
                .get(&group)
                .cloned()
                .unwrap_or_default();
            let mut found = Vec::new();
            if name.starts_with(INTERIOR_PREFIX) {
                // The letters, in order, are the sides, and the views are in the same order.
                let mut sides = letters;
                sides.sort_by(|a, b| a.content.cmp(&b.content));
                for (side, view) in sides.iter().zip(&views) {
                    if let Some(number) = self.sheet_number_showing(&[*view]) {
                        let down: [f64; 3] = std::array::from_fn(|i| {
                            -side.y[i] * LABEL_HEIGHT * BELOW
                        });
                        found.push(Text {
                            content: number,
                            origin: std::array::from_fn(|i| side.origin[i] + down[i]),
                            x: side.x,
                            y: side.y,
                            height: side.height,
                            font: None,
                            align: TextAlign::Centre,
                            style: side.style,
                        });
                    }
                }
            } else {
                let Some(&view) = views.first() else {
                    continue;
                };
                let Some(saved) = self.view_by_id(view) else {
                    continue;
                };
                let frame = saved.axes.map_or(PLAN_FRAME, |a| [a[1], a[2]]);
                let (right, up) = (frame[0], frame[1]);
                let Some((low, high)) = mark_box(self, group, frame) else {
                    continue;
                };
                found.push(Text {
                    content: saved.name.clone(),
                    origin: from_plane([low[0], high[1] + LABEL_HEIGHT * 0.5], right, up),
                    x: right,
                    y: up,
                    height: LABEL_HEIGHT,
                    font: None,
                    align: TextAlign::Left,
                    style,
                });
                if let Some(number) = self.sheet_number_showing(&[view]) {
                    found.push(Text {
                        content: number,
                        origin: from_plane([low[0], low[1] - LABEL_HEIGHT * BELOW], right, up),
                        x: right,
                        y: up,
                        height: LABEL_HEIGHT,
                        font: None,
                        align: TextAlign::Left,
                        style,
                    });
                }
            }
            if !found.is_empty() {
                labels.insert(owner, found);
            }
        }
        self.state.mark_labels = labels;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::callout::draw_mark;
    use crate::layout_folders::NUMBER;
    use crate::layouts::{Detail, paper_size};
    use crate::SavedView;

    fn view(name: &str) -> SavedView {
        SavedView {
            id: 0,
            crop: None,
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
            section_cut: None,
        }
    }

    fn detail(frame: u64) -> Detail {
        Detail {
            crop: None,
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(0.02),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }
    }

    /// A callout on a view called "Detail 1", and a sheet (numbered `number`) that places the view.
    fn callout_on_sheet(doc: &mut Document, number: Option<&str>) -> (u64, u64, u64) {
        doc.save_view(view("Detail 1"));
        let view_id = doc.saved_view("Detail 1").expect("the view").id;
        let group = draw_mark(doc, PLAN_FRAME, [0.0, 0.0], [400.0, 200.0], 1);
        doc.set_group_view(group, view_id);
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        if let Some(number) = number {
            assert!(doc.set_layout_text(sheet, NUMBER, number));
        }
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [0.0, 0.0, 0.0],
                    [400.0, 0.0, 0.0],
                    [400.0, 300.0, 0.0],
                    [0.0, 300.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_detail(sheet, detail(frame));
        assert!(doc.link_detail_to_view(frame, Some(view_id)));
        doc.refresh_section_numbers();
        (group, view_id, sheet)
    }

    /// The texts of the first mark, in order.
    fn texts(doc: &Document) -> Vec<String> {
        doc.state()
            .mark_labels
            .values()
            .next()
            .map(|labels| labels.iter().map(|t| t.content.clone()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn a_callout_shows_its_view_name_and_the_number_of_its_sheet_below() {
        let mut doc = Document::default();
        callout_on_sheet(&mut doc, Some("A-101"));
        assert_eq!(texts(&doc), ["Detail 1", "A-101"]);
    }

    #[test]
    fn an_unplaced_callout_shows_its_name_and_no_number() {
        let mut doc = Document::default();
        callout_on_sheet(&mut doc, None);
        assert_eq!(texts(&doc), ["Detail 1"]);
    }

    #[test]
    fn renumbering_the_sheet_changes_the_number_and_undo_brings_it_back() {
        let mut doc = Document::default();
        let (_, _, sheet) = callout_on_sheet(&mut doc, Some("A-101"));
        let before = doc.state().clone();
        assert!(doc.set_layout_text(sheet, NUMBER, "B-2"));
        doc.record_change(before);
        assert_eq!(texts(&doc), ["Detail 1", "B-2"]);
        assert!(doc.undo());
        assert_eq!(texts(&doc), ["Detail 1", "A-101"]);
    }

    #[test]
    fn renaming_the_view_renames_the_reference() {
        let mut doc = Document::default();
        let (_, view_id, _) = callout_on_sheet(&mut doc, Some("A-101"));
        assert!(doc.rename_view_by_id(view_id, "Detail 7"));
        doc.refresh_section_numbers();
        assert_eq!(texts(&doc), ["Detail 7", "A-101"]);
    }

    #[test]
    fn an_interior_mark_shows_each_sides_own_sheet_number_under_its_letter() {
        let mut doc = Document::default();
        let style = doc.current_annotation_style();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).expect("a line"));
        let mut ids = vec![line];
        let mut letters = Vec::new();
        for (i, letter) in ["A", "B", "C", "D"].iter().enumerate() {
            let origin = [1000.0 * i as f64, 500.0, 0.0];
            letters.push(origin);
            ids.push(doc.add_annotation(Annotation::Text(Text {
                content: (*letter).to_owned(),
                origin,
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: LABEL_HEIGHT,
                font: None,
                align: TextAlign::Centre,
                style,
            })));
        }
        let group = doc.group(&ids);
        doc.name_group(group, "Interior 1");
        for (i, letter) in ["A", "B", "C", "D"].iter().enumerate() {
            doc.save_view(view(&format!("Interior 1 {letter}")));
            let view_id = doc.saved_view(&format!("Interior 1 {letter}")).expect("view").id;
            doc.add_group_view(group, view_id);
            let sheet = doc.add_layout(format!("S{i}"), paper_size("A3").unwrap(), true);
            assert!(doc.set_layout_text(sheet, NUMBER, &format!("S-{}", i + 1)));
            let frame = doc.add(
                Curve::polyline(vec![[0.0; 3], [400.0, 0.0, 0.0], [400.0, 300.0, 0.0]], false)
                    .unwrap(),
            );
            doc.add_detail(sheet, detail(frame));
            assert!(doc.link_detail_to_view(frame, Some(view_id)));
        }
        doc.refresh_section_numbers();
        let labels = doc.state().mark_labels.values().next().expect("labels");
        let numbers: Vec<&Text> = labels.iter().collect();
        assert_eq!(
            numbers.iter().map(|t| t.content.as_str()).collect::<Vec<_>>(),
            ["S-1", "S-2", "S-3", "S-4"]
        );
        for (label, letter) in numbers.iter().zip(letters) {
            assert!(label.origin[1] < letter[1], "each number sits under its letter");
            assert!((label.origin[0] - letter[0]).abs() < 1e-6);
        }
    }

    #[test]
    fn a_mark_drawn_before_this_change_keeps_working_without_numbers() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).expect("a line"));
        let group = doc.group(&[line]);
        doc.name_group(group, "Detail 2");
        doc.refresh_section_numbers();
        assert!(doc.state().mark_labels.is_empty());
    }
}
