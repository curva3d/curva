//! VisualARQ's documentation commands: section lines, and the plan, section, tag and schedule
//! objects built from them (spec `docs/specs/visualarq-documentation.md`).

pub(crate) mod section_draw;

pub(crate) use section_draw::SectionDraw;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their
/// place in it. `SectionLine` is the annotate folder's command, which draws the line and its
/// record; the Sections button names it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] =
    &[recipe!("SectionDraw", [], true, SectionDraw)];

/// The buttons of the Sections group.
pub(crate) const TAB: &[&str] = &["SectionLine", "SectionDraw"];
