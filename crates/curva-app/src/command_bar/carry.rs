//! Commands dragged onto the bar, along it and off it. From the sheet onto a group a command is
//! added there; from the bar it moves to where it is let go or, let go away from the bar, comes off
//! it (`docs/specs/ui-frame.md`, step 4). Escape while dragging leaves the bar as it was.

use super::BarGroup;
use crate::*;

/// A command being dragged.
#[derive(Clone, Copy)]
pub(super) struct Carried {
    pub(super) command: &'static str,
    /// The group of the bar it is dragged from; none when it comes from the sheet.
    pub(super) from: Option<BarGroup>,
}

/// A group as it stands on the bar now.
pub(super) struct Standing {
    pub(super) group: BarGroup,
    pub(super) place: super::fit::GroupPlace,
    /// Whether some of its commands are behind its dots, for want of room.
    pub(super) cut: bool,
}

/// Where a command let go on the bar would go.
#[derive(Clone, Copy)]
struct Landing {
    group: BarGroup,
    /// Before this command of the group; past its last one, at its end.
    before: usize,
    /// Where the mark between two buttons stands.
    mark: f32,
}

/// Where a command let go at `x` goes: into the nearest group, before the first button whose
/// middle is past `x`.
fn landing(standing: &[Standing], carried: Carried, x: f32) -> Option<Landing> {
    let away = |span: egui::Rangef| (span.min - x).max(x - span.max).max(0.0);
    let nearest = standing
        .iter()
        .min_by(|a, b| away(a.place.span).total_cmp(&away(b.place.span)))?;
    let buttons = &nearest.place.buttons;
    let mut before = buttons
        .iter()
        .position(|button| x < button.center().x)
        .unwrap_or(buttons.len());
    // At the end of a group that is cut short a new command would go behind the dots, unseen.
    let own = carried
        .from
        .is_some_and(|from| from.name() == nearest.group.name());
    if nearest.cut && !own {
        before = before.min(buttons.len().saturating_sub(1));
    }
    let gap = ui_kit::TIGHT_GAP / 2.0;
    let mark = match (buttons.get(before), buttons.last()) {
        (Some(button), _) => button.min.x - gap,
        (None, Some(last)) => last.max.x + gap,
        (None, None) => nearest.place.span.min - gap,
    };
    Some(Landing {
        group: nearest.group,
        before,
        mark,
    })
}

impl Curva {
    /// Shows the command being dragged under the pointer and, over the bar, a mark where it would
    /// go; puts it there when it is let go.
    pub(super) fn carry_command(&mut self, ui: &egui::Ui, bar: egui::Rect, standing: &[Standing]) {
        let ctx = ui.ctx();
        let Some(carried) = egui::DragAndDrop::payload::<Carried>(ctx) else {
            return;
        };
        // Escape while carrying leaves the bar as it was: the command is let go where it stands.
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            egui::DragAndDrop::clear_payload(ctx);
            return;
        }
        let Some(at) = ctx.pointer_interact_pos() else {
            return;
        };
        let landing = bar
            .contains(at)
            .then(|| landing(standing, *carried, at.x))
            .flatten();
        if let (Some(landing), Some(first)) = (landing, standing.first()) {
            ui_kit::landing_mark(ui, landing.mark, first.place.top);
        }
        ui_kit::carried_command(ctx, at, carried.command, landing.is_some());
        if !ctx.input(|input| input.pointer.primary_released()) {
            return;
        }
        egui::DragAndDrop::clear_payload(ctx);
        let choices = &mut self.settings.bar;
        match (landing, carried.from) {
            (Some(landing), from) => {
                if let Some(from) = from.filter(|from| from.name() != landing.group.name()) {
                    choices.remove(from, carried.command);
                }
                choices.insert(landing.group, carried.command, landing.before);
            }
            (None, Some(from)) => choices.remove(from, carried.command),
            (None, None) => return,
        }
        self.save_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::super::{TAB_GROUPS, fit};
    use super::*;

    fn standing(cut: bool) -> Vec<Standing> {
        let tabs = TAB_GROUPS[0].tabs;
        [(0.0, 0), (300.0, 1)]
            .map(|(left, tab)| Standing {
                group: BarGroup::Tab(&tabs[tab]),
                place: fit::place((left, 0.0, 40.0), &[50.0; 3], true, true),
                cut,
            })
            .into()
    }

    const NEW: Carried = Carried {
        command: "Helix",
        from: None,
    };

    #[test]
    fn a_command_lands_before_the_button_it_is_let_go_on() {
        let standing = standing(false);
        let at = |x| landing(&standing, NEW, x).unwrap();
        assert_eq!(at(1.0).before, 0);
        assert_eq!(at(30.0).before, 1, "past the first one's middle");
        assert_eq!(at(200.0).before, 3, "at the end");
        assert_eq!(at(200.0).group.name(), TAB_GROUPS[0].tabs[0].name);
        assert_eq!(at(290.0).group.name(), TAB_GROUPS[0].tabs[1].name);
        assert_eq!(at(290.0).before, 0, "the nearest group takes it");
        assert!(at(1.0).mark < at(30.0).mark);
    }

    #[test]
    fn a_new_command_is_never_put_behind_the_dots() {
        let standing = standing(true);
        assert_eq!(landing(&standing, NEW, 200.0).unwrap().before, 2);
        let own = Carried {
            from: Some(standing[0].group),
            ..NEW
        };
        assert_eq!(landing(&standing, own, 200.0).unwrap().before, 3);
        assert!(landing(&[], NEW, 0.0).is_none());
    }
}
