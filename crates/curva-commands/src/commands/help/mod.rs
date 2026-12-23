//! The commands that say what this copy of Curva is.

mod about;

/// This folder's commands, as the command list holds them; `commands/order.rs` keeps their place in it.
pub(crate) static COMMANDS: &[crate::commands::CommandDef] =
    &[recipe!("CurvaLiteAbout", [], false, about::CurvaLiteAbout)];
