//! Documentation commands, the display stream's folder: VisualARQ's section lines, views, tags,
//! spaces and tables (spec `docs/specs/visualarq-documentation.md`).

pub(crate) mod section_line;

pub(crate) use section_line::SectionLine;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their place
/// in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] =
    &[recipe!("SectionLine", [], true, SectionLine)];
