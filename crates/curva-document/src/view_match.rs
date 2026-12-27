//! Matching view settings (`MatchViewSettings`): makes other views look as one view does, so the
//! other floors of a plan can look like the first one. Each part is on or off, and the choice is
//! kept for the next match. Sheets' details that show a matched view follow it.

use crate::Document;
use crate::viewpoints::Viewpoint;

/// Which settings a match copies. Crop is not among them yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchOptions {
    /// The paper length per model length.
    pub scale: bool,
    /// The layers the view hides.
    pub layers: bool,
    /// The display mode a detail draws it in.
    pub display: bool,
    /// The cut height and the top and bottom offsets of a level's plan.
    pub cut: bool,
    /// The style it draws with.
    pub plan_style: bool,
}

impl Default for MatchOptions {
    fn default() -> Self {
        Self {
            scale: true,
            layers: true,
            display: true,
            cut: true,
            plan_style: true,
        }
    }
}

/// What a match did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchReport {
    /// The views that now match the source (the targets that exist).
    pub matched: usize,
    /// Whether the cut was skipped for a target that is not a level's plan (or a source that is not).
    pub cut_skipped: bool,
}

impl Document {
    /// Copies the chosen settings of `source` to each of `targets`, and to the details on sheets that
    /// show them. `None` when there is no source view.
    pub fn match_view_settings(
        &mut self,
        source: u64,
        targets: &[u64],
        options: MatchOptions,
    ) -> Option<MatchReport> {
        let from = self.view_by_id(source)?.clone();
        let source_level = match self.viewpoint_of(source) {
            Some(Viewpoint::Level(id)) => Some(*id),
            _ => None,
        };
        let cut_of = |doc: &Document, id: u64| {
            doc.state
                .levels
                .get(id)
                .map(|level| (level.cut_height, level.top_offset, level.bottom_offset))
        };
        let mut report = MatchReport {
            matched: 0,
            cut_skipped: false,
        };
        for &target in targets {
            if target == source {
                continue;
            }
            let Some(mut view) = self.view_by_id(target).cloned() else {
                continue;
            };
            report.matched += 1;
            if options.scale && from.scale.is_some() {
                view.scale = from.scale;
            }
            if options.layers {
                view.hidden_layers = from.hidden_layers.clone();
            }
            if options.display {
                view.display = from.display.clone();
            }
            if options.plan_style {
                view.style = from.style.clone();
            }
            self.put_view(view.clone());
            if options.cut {
                let target_level = match self.viewpoint_of(target) {
                    Some(Viewpoint::Level(id)) => Some(*id),
                    _ => None,
                };
                match (source_level.and_then(|id| cut_of(self, id)), target_level) {
                    (Some((height, top, bottom)), Some(level)) => {
                        self.state.levels.set_level_cut(level, height, top, bottom);
                    }
                    _ => report.cut_skipped = true,
                }
            }
            // A detail on a sheet that shows this view takes the new settings, as it does when placed.
            let frames: Vec<u64> = self
                .state
                .detail_views
                .iter()
                .filter(|(_, view_id)| **view_id == target)
                .map(|(frame, _)| *frame)
                .collect();
            for frame in frames {
                let scale = from.scale;
                let display = from.display.clone();
                let hidden = from.hidden_layers.clone();
                self.change_detail(frame, |detail| {
                    if options.scale && scale.is_some() {
                        detail.scale = scale;
                    }
                    if options.display {
                        detail.display = display.clone().unwrap_or_else(|| detail.display.clone());
                    }
                    if options.layers {
                        detail.hidden_layers = hidden.clone().unwrap_or_default();
                    }
                });
            }
        }
        self.match_options = options;
        Some(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::paper_size;
    use crate::{SavedView, Shape};
    use curva_kernel::Curve;

    fn view(doc: &mut Document, name: &str, scale: f64) -> u64 {
        doc.save_view(SavedView {
            id: 0,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: Some(scale),
            look: None,
            display: None,
            section_cut: None,
        });
        doc.saved_view(name).unwrap().id
    }

    fn source(doc: &mut Document) -> u64 {
        let v = view(doc, "Ground floor", 0.02);
        let id = doc.view_by_id(v).unwrap().id;
        doc.save_view(SavedView {
            id,
            name: "Ground floor".to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: true,
            lens: None,
            style: Some("Plan".to_owned()),
            hidden_layers: Some(vec![7]),
            sun: None,
            locked: false,
            folder: None,
            scale: Some(0.02),
            look: None,
            display: Some("Wireframe".to_owned()),
            section_cut: None,
        });
        id
    }

    fn only(scale: bool, layers: bool, display: bool, cut: bool, plan_style: bool) -> MatchOptions {
        MatchOptions {
            scale,
            layers,
            display,
            cut,
            plan_style,
        }
    }

    #[test]
    fn each_option_alone_copies_only_its_setting() {
        for (index, options) in [
            only(true, false, false, false, false),
            only(false, true, false, false, false),
            only(false, false, true, false, false),
            only(false, false, false, false, true),
        ]
        .into_iter()
        .enumerate()
        {
            let mut doc = Document::default();
            let src = source(&mut doc);
            let dst = view(&mut doc, "First floor", 0.05);
            let report = doc.match_view_settings(src, &[dst], options).unwrap();
            assert_eq!(report.matched, 1);
            let got = doc.view_by_id(dst).unwrap().clone();
            let scale_ok = got.scale == Some(0.02);
            let layers_ok = got.hidden_layers == Some(vec![7]);
            let display_ok = got.display.as_deref() == Some("Wireframe");
            let style_ok = got.style.as_deref() == Some("Plan");
            match index {
                0 => assert!(scale_ok && !layers_ok && !display_ok && !style_ok),
                1 => assert!(!scale_ok && layers_ok && !display_ok && !style_ok),
                2 => assert!(!scale_ok && !layers_ok && display_ok && !style_ok),
                _ => assert!(!scale_ok && !layers_ok && !display_ok && style_ok),
            }
        }
    }

    #[test]
    fn a_detail_on_a_sheet_showing_the_target_follows_the_match() {
        let mut doc = Document::default();
        let src = source(&mut doc);
        let dst = view(&mut doc, "First floor", 0.05);
        let sheet = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let frame = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap(),
        ));
        doc.set_space(None);
        doc.place_view_on_layout(dst, sheet, frame).unwrap();
        doc.match_view_settings(src, &[dst], MatchOptions::default())
            .unwrap();
        let detail = &doc.layout(sheet).unwrap().details[0];
        assert_eq!(detail.scale, Some(0.02));
        assert_eq!(detail.display, "Wireframe");
    }

    #[test]
    fn a_plan_matched_to_a_section_skips_the_cut_and_says_so() {
        let mut doc = Document::default();
        let src = source(&mut doc);
        let dst = view(&mut doc, "Section S1", 0.02);
        let line = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap(),
        ));
        doc.set_viewpoint(dst, Some(Viewpoint::Section(line)));
        let report = doc
            .match_view_settings(src, &[dst], MatchOptions::default())
            .unwrap();
        assert!(report.cut_skipped);
    }

    #[test]
    fn a_plan_matched_to_a_plan_copies_the_level_cut() {
        let mut doc = Document::default();
        let src = source(&mut doc);
        let lower = doc.add_level("Ground", 0.0).expect("a level");
        let upper = doc.add_level("First", 3000.0).expect("a level");
        assert!(doc.state.levels.set_level_cut(lower, 1000.0, -200.0, -40.0));
        let dst = view(&mut doc, "First plan", 0.02);
        doc.set_viewpoint(src, Some(Viewpoint::Level(lower)));
        doc.set_viewpoint(dst, Some(Viewpoint::Level(upper)));
        let report = doc
            .match_view_settings(src, &[dst], MatchOptions::default())
            .unwrap();
        assert!(!report.cut_skipped);
        let level = doc.state().levels.get(upper).unwrap();
        assert_eq!(
            (level.cut_height, level.top_offset, level.bottom_offset),
            (1000.0, -200.0, -40.0)
        );
    }
}
