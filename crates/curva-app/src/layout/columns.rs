//! The Layers table's columns: how wide each is and which are shown (owner, 22 December 2026:
//! every option, scrolling sideways, as Rhino 8 has them).

use crate::ui_kit::{LAYER_COLUMN_LEAST, LAYER_COLUMN_WIDTH};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A column of the Layers table, in the order they stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Column {
    /// The layer's name, which stays in place while the others scroll under it.
    Name,
    /// Whether it shows in the detail entered; only there then.
    InDetail,
    /// Whether it is on.
    On,
    /// Whether it is locked.
    Lock,
    /// Its colour.
    Colour,
    /// Its linetype.
    Linetype,
    /// The colour it prints in.
    PrintColour,
    /// Its print width.
    PrintWidth,
    /// Its section style.
    SectionStyle,
    /// Whether details made from now on show it.
    InNewDetails,
}

impl Column {
    /// Every column but the name, in the order they stand.
    pub const AFTER_NAME: [Self; 9] = [
        Self::InDetail,
        Self::On,
        Self::Lock,
        Self::Colour,
        Self::Linetype,
        Self::PrintColour,
        Self::PrintWidth,
        Self::SectionStyle,
        Self::InNewDetails,
    ];

    /// The key of its heading.
    pub fn heading(self) -> &'static str {
        match self {
            Self::Name => "ui.layer.name",
            Self::InDetail => "ui.layer.in_detail",
            Self::On => "ui.layer.on",
            Self::Lock => "ui.layer.lock",
            Self::Colour => "ui.layer.colour",
            Self::Linetype => "ui.layer.linetype",
            Self::PrintColour => "ui.layer.print_colour",
            Self::InNewDetails => "ui.layer.new_detail_on",
            Self::PrintWidth => "ui.layer.print_width",
            Self::SectionStyle => "ui.layer.section_style",
        }
    }

    /// What it is called in a check.
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::InDetail => "In detail",
            Self::On => "On",
            Self::Lock => "Lock",
            Self::Colour => "Colour",
            Self::Linetype => "Linetype",
            Self::PrintColour => "Print colour",
            Self::PrintWidth => "Print width",
            Self::SectionStyle => "Section style",
            Self::InNewDetails => "New detail on",
        }
    }

    /// The narrowest it can be made.
    pub fn least(self) -> f32 {
        LAYER_COLUMN_LEAST[self as usize]
    }
}

/// How wide each column is, where it is not the standard width, and the ones hidden.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Columns {
    widths: BTreeMap<Column, f32>,
    hidden: BTreeSet<Column>,
}

impl Columns {
    /// How wide `column` is, in points.
    pub fn width(&self, column: Column) -> f32 {
        let set = self.widths.get(&column).copied();
        set.unwrap_or(LAYER_COLUMN_WIDTH[column as usize])
            .max(column.least())
    }

    /// Makes `column` `width` wide, never under its least.
    pub fn set_width(&mut self, column: Column, width: f32) {
        self.widths.insert(column, width.max(column.least()));
    }

    /// Whether `column` is shown.
    pub fn shows(&self, column: Column) -> bool {
        !self.hidden.contains(&column)
    }

    /// Shows or hides `column`. The name always shows.
    pub fn show(&mut self, column: Column, shown: bool) {
        if shown {
            self.hidden.remove(&column);
        } else if column != Column::Name {
            self.hidden.insert(column);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_keeps_its_width_and_whether_it_shows() {
        let mut columns = Columns::default();
        assert_eq!(columns.width(Column::Name), LAYER_COLUMN_WIDTH[0]);
        columns.set_width(Column::Linetype, 5.0);
        assert_eq!(columns.width(Column::Linetype), Column::Linetype.least());
        columns.show(Column::Lock, false);
        columns.show(Column::Name, false);
        assert!(!columns.shows(Column::Lock) && columns.shows(Column::Name));
        let text = serde_json::to_string(&columns).unwrap();
        assert_eq!(serde_json::from_str::<Columns>(&text).unwrap(), columns);
    }
}
