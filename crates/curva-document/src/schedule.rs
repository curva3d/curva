//! Schedules: a table that lists one kind of object, one row each, with the columns chosen for it:
//! its name, its number, its level, its sizes, its area and a count. A schedule's text is laid out
//! as a summary's is, one line a row and tabs between the cells, so the screen, sheet, print and
//! file export draw it the same way. The kind's object types are kept with the table, so a
//! refresh needs nothing from the commands.
//!
//! Cut down for the tables branch: doors, windows, walls and slabs only. Styles, members, roofs
//! and spaces are not here; spaces come back once they are on main.

use crate::annotation::{Annotation, Column, TextAlign};
use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::quantities::walls::wall_figures;
use crate::{Document, Shape};
use curva_kernel::{Point, font_bytes};
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

mod edit;
mod layout;
mod listing;
mod object_numbers;
mod quantities;
mod refresh;
mod settings;

use quantities::*;
pub use quantities::{layer_takeoff, openings_m2};

pub use crate::schedule_fields::*;
pub use layout::*;
pub use listing::*;
pub use object_numbers::*;
pub use refresh::*;
pub use settings::*;

/// The user text key an object keeps its number under: a typed number, blank until one is given.
/// A schedule's Number option gives numbers to the listed objects that have none; it never changes
/// a number that is there.
pub const NUMBER_KEY: &str = ".curva.va.number";
/// The user text key a schedule keeps the level it lists under, by name; empty for every level.
pub const LEVEL_FILTER_KEY: &str = ".curva.va.table.level";
/// The user text key a schedule keeps the column its rows are sorted by under, `""` for none.
pub const SORT_KEY: &str = ".curva.va.table.sort";
/// Set to `1` when the table's rows are sorted from the largest down.
pub const SORT_DESC_KEY: &str = ".curva.va.table.sort.descending";
/// The widths a table's columns were given by hand, in the model's unit, comma separated; a blank
/// one is worked out from the words.
pub const WIDTHS_KEY: &str = ".curva.va.table.widths";
/// The alignments a table's columns were given by hand, `L`, `C` or `R` each, comma separated.
pub const ALIGNS_KEY: &str = ".curva.va.table.aligns";

/// The second column a table's rows are sorted by.
pub const THEN_KEY: &str = ".curva.va.table.sort2";
/// The rows a table lists only where a column is a value, as `column=value`.
pub const ONLY_KEY: &str = ".curva.va.table.only";
/// The headings a table gives its columns by hand, one `key=heading` line each.
pub const TITLES_KEY: &str = ".curva.va.table.titles";
/// How many rows a table leaves out from the top of its schedule; empty or 0 for none.
pub const FROM_KEY: &str = ".curva.va.table.from";
/// The reasons a table cell cannot be typed into, as locale keys.
/// The cell is worked out from the model, so it cannot be typed into.
pub const CELL_WORKED_OUT: &str = "ui.table.cell.worked_out";
/// The cell joins several objects, so it cannot be typed into.
pub const CELL_JOINED: &str = "ui.table.cell.joined";

/// How many rows a table shows on its sheet, from its first row; empty or 0 for all of them.
pub const PAGE_ROWS_KEY: &str = ".curva.va.table.rows";
/// The table this one carries on from, on another sheet: its id. The rows it shows start after the
/// last row that table shows.
pub const CONTINUES_KEY: &str = ".curva.va.table.continues";
/// The columns a table has hidden, each as `place@key`: the place it had in its list, so that showing
/// it puts it back there.
pub const HIDDEN_KEY: &str = ".curva.va.table.hidden";
/// The user text key a table is marked with: a text that keeps a schedule's view of the model.
pub const TABLE_KEY: &str = ".curva.va.table";
/// The user text key a table keeps its kind under: `Label=type` pairs, `;` apart.
pub const KINDS_KEY: &str = ".curva.va.table.kinds";
/// Whether a table has its heading row: `1` for on. A table without the key has none.
pub const HEADING_KEY: &str = ".curva.va.table.heading";
/// Whether a table has its totals line: `0` for off. A table without the key has one.
pub const TOTALS_KEY: &str = ".curva.va.table.totals";
/// Whether a table groups its objects of one size into one row: `1` for on.
pub const GROUP_KEY: &str = ".curva.va.table.group";

#[cfg(test)]
mod tests;
