//! Reset (spec `views-and-styles.md` §3): a part of a style goes back to the settings of the style
//! it was copied from. A part is one layer of §2.1, so a layer can be reset without the others.

use super::ViewStyle;

/// A layer of a style that Reset can return to its copied-from settings (spec §2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Behind the model.
    Background,
    /// The light on faces.
    Lighting,
    /// Shadows cast by the view's sun.
    Shadows,
    /// Ambient occlusion.
    Occlusion,
    /// Outlines of curved shapes.
    Outlines,
    /// Lines hidden behind surfaces.
    HiddenLines,
    /// The whole picture's finish.
    Finish,
    /// Ordinary curves and points.
    Curves,
    /// Cut lines and fills in plans and sections.
    Drawings,
}

impl Part {
    /// Every part, in the order the panel lists them.
    pub const ALL: [Part; 9] = [
        Part::Background,
        Part::Lighting,
        Part::Shadows,
        Part::Occlusion,
        Part::Outlines,
        Part::HiddenLines,
        Part::Finish,
        Part::Curves,
        Part::Drawings,
    ];
}

impl ViewStyle {
    /// Copies one part of `source` into this style, leaving every other part as it is.
    pub fn reset_part(&mut self, source: &ViewStyle, part: Part) {
        match part {
            Part::Background => self.background = source.background,
            Part::Lighting => self.lighting = source.lighting,
            Part::Shadows => self.shadows = source.shadows,
            Part::Occlusion => self.occlusion = source.occlusion,
            Part::Outlines => self.outlines = source.outlines,
            Part::HiddenLines => self.hidden_lines = source.hidden_lines,
            Part::Finish => self.finish = source.finish,
            Part::Curves => self.curves = source.curves,
            Part::Drawings => self.drawings = source.drawings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    #[test]
    fn reset_copies_only_the_part_from_its_source() {
        let source = ViewStyle::shaded();
        let mut style = source.clone();
        style.finish.grain = 0.9;
        style.shadows.shown = !source.shadows.shown;
        style.reset_part(&source, Part::Finish);
        assert_eq!(style.finish, source.finish);
        assert_ne!(style.shadows, source.shadows);
    }

    #[test]
    fn a_model_style_resets_a_part_to_the_built_in_it_was_copied_from() {
        let mut doc = Document::default();
        let mut copy = ViewStyle::shaded();
        copy.name = "Mine".to_owned();
        copy.copied_from = Some("Shaded".to_owned());
        copy.finish.grain = 0.9;
        doc.save_style(copy).unwrap();
        doc.reset_style_part("Mine", Part::Finish).unwrap();
        assert_eq!(
            doc.model_style("Mine").unwrap().finish,
            ViewStyle::shaded().finish
        );
    }

    #[test]
    fn a_style_with_no_source_cannot_reset() {
        let mut doc = Document::default();
        let mut loose = ViewStyle::shaded();
        loose.name = "Loose".to_owned();
        doc.save_style(loose).unwrap();
        assert!(doc.reset_style_part("Loose", Part::Finish).is_err());
    }

    #[test]
    fn a_file_without_the_copied_from_line_opens_with_none() {
        let text: String = ViewStyle::shaded()
            .to_text()
            .lines()
            .filter(|line| !line.starts_with("copied from"))
            .collect::<Vec<_>>()
            .join("\n");
        let read = ViewStyle::from_text(&text);
        assert!(read.problems.is_empty());
        assert_eq!(read.style.copied_from, None);
    }

    #[test]
    fn copied_from_round_trips_through_the_style_text() {
        let mut style = ViewStyle::shaded();
        style.name = "Mine".to_owned();
        style.copied_from = Some("Shaded".to_owned());
        assert_eq!(
            ViewStyle::from_text(&style.to_text()).style.copied_from,
            Some("Shaded".to_owned())
        );
    }
}
