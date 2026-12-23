//! `WallStyles` and its like, one for each kind of object that takes a style: each opens the Styles
//! panel on its own kind (spec `docs/specs/styles-panel.md`).

use crate::{Answer, Command, Step, ViewRequest};
use curva_architecture::style::Kind;
use curva_document::Document;

/// A command that opens the Styles panel on one kind.
macro_rules! opens_styles {
    ($($command:ident: $kind:ident),*) => {$(
        /// The running command.
        #[derive(Default)]
        pub struct $command;

        impl Command for $command {
            fn step(&mut self, _doc: &mut Document, _answer: Option<Answer>) -> Step {
                Step::View(ViewRequest::ShowObjectStyles(Kind::$kind))
            }
        }
    )*};
}

opens_styles!(
    WallStyles: Wall,
    SlabStyles: Slab,
    ColumnStyles: Column,
    BeamStyles: Beam,
    DoorStyles: Door,
    WindowStyles: Window
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::run;

    #[test]
    fn each_command_opens_the_styles_of_its_kind() {
        for (name, kind) in [
            ("WallStyles", Kind::Wall),
            ("SlabStyles", Kind::Slab),
            ("ColumnStyles", Kind::Column),
            ("BeamStyles", Kind::Beam),
            ("DoorStyles", Kind::Door),
            ("WindowStyles", Kind::Window),
        ] {
            let mut doc = Document::default();
            let mut processor = run(&mut doc, &[name]);
            let wanted = Some(ViewRequest::ShowObjectStyles(kind));
            assert_eq!(processor.take_view_request(), wanted, "{name}");
            assert!(!processor.is_running());
        }
    }
}
