//! The object menu check: a long press on a wall opens its menu, and Hide in the menu hides the wall.

use super::*;
use curva_architecture::walls::WALL_TYPE;

/// Frames the secondary button is held still: over half a second at 60 frames a second.
const HOLD: u32 = 45;

/// A wall made by typed points, a long press on it, then Hide picked in the menu it opens.
pub(super) fn object_menu_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Hold(Spot::Model(VIEW, [2500.0, 0.0, 1000.0]), HOLD),
        Step::Wait(6),
        Step::Check(
            "a long press opens the menu on the wall",
            menu_is_open_on_wall,
        ),
        Step::Picture("object-menu-open.png"),
        Step::Click(Spot::MenuItem("ui.object_menu.hide"), false),
        Step::Wait(6),
        Step::Check("Hide in the menu hides the wall", wall_is_hidden),
        Step::Picture("object-menu-hidden.png"),
    ]
}

pub(super) fn menu_is_open_on_wall(
    c: &mut Curva,
    ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let open = crate::object_menu::open_object(ui.ctx());
    let selected = c.doc.selection();
    let wall_selected = selected.iter().any(|&id| {
        c.doc
            .opo_object(id)
            .is_some_and(|o| o.opo_type == WALL_TYPE)
    });
    verdict(
        open.is_some() && open == selected.first().copied() && wall_selected,
        format!("menu open on {open:?}; selection {selected:?}"),
    )
}

pub(super) fn wall_is_hidden(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let hidden = c.doc.state().objects.iter().any(|o| {
        o.hidden
            && c.doc
                .opo_object(o.id)
                .is_some_and(|x| x.opo_type == WALL_TYPE)
    });
    verdict(hidden, format!("a wall is hidden: {hidden}"))
}
