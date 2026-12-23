//! The `CurvaLiteAbout` command: shows the version of this copy of Curva.

use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};

/// `CurvaLiteAbout`: says which version of Curva this is.
#[derive(Default)]
pub struct CurvaLiteAbout;

impl Recipe for CurvaLiteAbout {
    const NAME: &'static str = "CurvaLiteAbout";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        Vec::new()
    }

    fn make(&self, _cx: &Context<'_>) -> Result<Made, Message> {
        Ok(Made {
            message: Some(Message::with(
                "done.about",
                vec![env!("CARGO_PKG_VERSION").to_owned()],
            )),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;

    #[test]
    fn about_says_the_version() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "curvaliteabout");
        assert!(
            processor
                .log()
                .iter()
                .any(|line| line.contains(env!("CARGO_PKG_VERSION"))),
            "{:?}",
            processor.log()
        );
    }
}
