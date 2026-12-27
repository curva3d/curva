//! VisualARQ's documentation commands: section lines, and the plan, section, tag and schedule
//! objects built from them (spec `docs/specs/visualarq-documentation.md`).

pub(crate) mod section_draw;
pub(crate) mod section_line;

pub(crate) use section_draw::SectionDraw;
pub(crate) use section_line::SectionLine;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
    recipe!("SectionLine", [], true, SectionLine),
    recipe!("SectionDraw", [], true, SectionDraw),
];

/// The buttons of the Sections group.
pub(crate) const TAB: &[&str] = &["SectionLine", "SectionDraw"];
