//! Which frame the gumball follows: the construction plane (the default), an object's own frame,
//! or the world, as Rhino's gumball alignment. The document remembers it under one key, so it
//! holds from one command to the next.

use crate::Document;

/// The key the document remembers the alignment under.
const KEY: &str = "gumball.alignment";

/// The frame the gumball's handles, box and typed values follow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GumballAlignment {
    /// The construction plane of the viewport the gumball is in.
    #[default]
    CPlane,
    /// The frame of the one object picked, or of a picked face.
    Object,
    /// The world's axes.
    World,
}

impl GumballAlignment {
    /// The word for it, as typed and shown.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::CPlane => "CPlane",
            Self::Object => "Object",
            Self::World => "World",
        }
    }

    /// The alignment a word names, ignoring case.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        [Self::CPlane, Self::Object, Self::World]
            .into_iter()
            .find(|alignment| alignment.word().eq_ignore_ascii_case(word))
    }

    /// The alignment the document remembers: CPlane until another is set.
    #[must_use]
    pub fn read(doc: &Document) -> Self {
        match doc.remembered(KEY) {
            Some(code) if code == 1.0 => Self::Object,
            Some(code) if code == 2.0 => Self::World,
            _ => Self::CPlane,
        }
    }

    /// Remembers this alignment in the document.
    pub fn remember(self, doc: &mut Document) {
        let code = match self {
            Self::CPlane => 0.0,
            Self::Object => 1.0,
            Self::World => 2.0,
        };
        doc.remember(KEY, code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cplane_is_the_default_and_a_choice_is_remembered() {
        let mut doc = Document::default();
        assert_eq!(GumballAlignment::read(&doc), GumballAlignment::CPlane);
        GumballAlignment::World.remember(&mut doc);
        assert_eq!(GumballAlignment::read(&doc), GumballAlignment::World);
        GumballAlignment::Object.remember(&mut doc);
        assert_eq!(GumballAlignment::read(&doc), GumballAlignment::Object);
    }

    #[test]
    fn words_name_the_three_alignments_in_any_case() {
        assert_eq!(
            GumballAlignment::named("cplane"),
            Some(GumballAlignment::CPlane)
        );
        assert_eq!(
            GumballAlignment::named("WORLD"),
            Some(GumballAlignment::World)
        );
        assert_eq!(GumballAlignment::named("Plane"), None);
    }
}
