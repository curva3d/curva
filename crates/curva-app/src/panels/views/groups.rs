//! The folders of the Views panel: the user's and the standard ones, or one for each kind or level
//! when the views are listed by those.

use super::Kind;
use crate::*;
use curva_document::Grouping;
use curva_document::view_rows::ViewRow;
use curva_document::viewpoints::Viewpoint;

/// What the views can be listed by, with the words for it.
pub(super) const GROUPINGS: [(&str, Grouping); 3] = [
    ("ui.views.by_folder", Grouping::Folder),
    ("ui.views.by_kind", Grouping::Kind),
    ("ui.views.by_level", Grouping::Level),
];

/// A folder as the list shows it.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Folder {
    /// The standard one of a kind.
    Standard(Kind),
    /// One of the user's.
    Own(String),
    /// A level's, by its id, or the one for views on no level.
    Level(Option<u64>),
}

impl Folder {
    /// What it is told apart by while folded shut.
    pub(super) fn key(&self) -> String {
        match self {
            Self::Standard(kind) => kind.name_key().to_owned(),
            Self::Own(name) => format!("own {name}"),
            Self::Level(level) => format!("level {level:?}"),
        }
    }
}

impl Curva {
    /// Every folder there can be, in the list's order.
    pub(super) fn shown_folders(&self) -> Vec<Folder> {
        let kinds = Kind::ALL.map(Folder::Standard).into_iter();
        match self.frames.views_ui.grouping {
            Grouping::Folder => {
                let own = self.doc.view_folders().into_iter().map(Folder::Own);
                kinds.chain(own).collect()
            }
            Grouping::Kind => kinds.collect(),
            Grouping::Level => {
                let levels = self.doc.state().levels.highest_first();
                let levels = levels.into_iter().map(|level| Some(level.id));
                levels
                    .chain(std::iter::once(None))
                    .map(Folder::Level)
                    .collect()
            }
        }
    }

    /// Whether `row` is listed in `folder`.
    pub(super) fn is_listed_in(&self, row: &ViewRow, folder: &Folder) -> bool {
        match folder {
            Folder::Standard(kind) => {
                let free = row.folder.is_none() || self.frames.views_ui.grouping == Grouping::Kind;
                free && Kind::of(&row.kind) == *kind
            }
            Folder::Own(name) => {
                let held = row.folder.as_deref();
                held.is_some_and(|held| held.eq_ignore_ascii_case(name))
            }
            Folder::Level(level) => self.level_of_view(&row.name) == *level,
        }
    }

    /// The level a view's plan is cut on, while the model has it.
    fn level_of_view(&self, name: &str) -> Option<u64> {
        let view = self.doc.saved_view(name)?.id;
        let clone = self.doc.clone_of_view(view).map(|(_, level)| level);
        let level = clone.or_else(|| match self.doc.viewpoint_of(view) {
            Some(Viewpoint::Level(level)) => Some(*level),
            _ => None,
        })?;
        self.doc.state().levels.get(level).map(|level| level.id)
    }

    /// The words of a level's folder.
    pub(super) fn level_heading(&self, level: Option<u64>) -> String {
        let level = level.and_then(|level| self.doc.state().levels.get(level));
        level.map_or_else(
            || self.text.render(&Message::new("ui.views.no_level")),
            |level| level.name.clone(),
        )
    }
}
