//! The panels' contents and their frames.

pub(crate) mod annotation_styles;
pub(crate) mod blocks;
pub(crate) mod frames;
mod layer_states;
pub(crate) mod layer_table;
pub(crate) mod layer_tools;
pub(crate) mod layers;
pub(crate) mod layouts;
pub(crate) mod levels;
pub(crate) mod list;
pub(crate) mod measure;
#[allow(dead_code)] // The profile picker is not shown in a panel yet; its tests use it.
pub(crate) mod member_profile;
pub(crate) mod mesh;
pub(crate) mod new_sheet;
pub(crate) mod notes;
pub(crate) mod opening_sizes;
pub(crate) mod opo_properties;
pub(crate) mod print;
pub(crate) mod print_preview;
pub(crate) mod properties;
pub(crate) mod resize;
pub(crate) mod setting_units;
mod side_strips;
pub(crate) mod title_row;
pub(crate) mod view_picker;
