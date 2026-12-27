//! `SectionReverse`: turns the side that each picked section line looks to, as its Properties switch
//! does. All the picked lines turn in one undo step.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef};

/// `SectionReverse`: turns the side that each picked section line looks to.
#[derive(Default)]
pub struct SectionReverse;

impl Recipe for SectionReverse {
    const NAME: &'static str = "SectionReverse";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.sectionreverse.lines")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let chosen = objects(cx, 0).to_vec();
        Ok(Made {
            message: Some(Message::with(
                "done.sectionreverse",
                vec![chosen.len().to_string()],
            )),
            edits: vec![Edit::FlipSections(chosen)],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;

    #[test]
    fn reversing_a_section_line_turns_its_side_and_again_turns_it_back() {
        let mut doc = Document::default();
        let mut line = Processor::default();
        line.submit(&mut doc, "SectionLine");
        // A section line made with a click to the left: it looks to the left, so it is flipped.
        for text in ["0,0", "5000,0", "", "0,-2000"] {
            line.submit(&mut doc, text);
        }
        let id = doc.state().section_lines[0].object;
        assert!(doc.state().section_lines[0].flip);
        let mut reverse = Processor::default();
        reverse.submit(&mut doc, "SectionReverse");
        doc.select(&[id]);
        reverse.submit(&mut doc, "");
        assert!(!doc.state().section_lines[0].flip, "the side turned");
        assert!(doc.undo(), "one undo step");
        assert!(doc.state().section_lines[0].flip, "and undo turns it back");
    }
}
