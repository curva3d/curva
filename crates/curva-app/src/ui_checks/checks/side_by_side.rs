//! The checks of views that share the window: two side by side, four, and the dividers dragged.

use super::*;
use crate::arrangement::{Shown, Split};
use crate::open_views::Wanted;
use crate::ui_checks::{HOVER, pointer_button};

/// Two views, their divider and names, then four with the point where the dividers cross.
pub(super) fn side_by_side() -> Vec<Step> {
    let divider = |name| Spot::Noted("dividers", name, 0.0, 0.0);
    let off = |name, dx, dy| Spot::Noted("dividers", name, dx, dy);
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Box"),
        Step::Command("0,0"),
        Step::Command("4,3"),
        Step::Command("2"),
        Step::Do("open two views", |c, _, _| {
            c.open_view(Wanted::Two);
            Ok(c.tabs_line())
        }),
        Step::Wait(SETTLE),
        Step::Picture("two.png"),
        Step::Check("S1 two views, the plan first", |c, _, _| {
            verdict(
                c.tabs_line() == "Perspective, Top + Perspective*",
                format!("{}, {:?}", c.tabs_line(), c.shown),
            )
        }),
        Step::Drag(
            divider("upright"),
            off("upright", -70.0, 0.0),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check("S2 the divider follows the pointer", |c, _, _| {
            let selected = c.doc.selection().len();
            verdict(
                c.split.across < 0.45 && c.split.down == 0.5 && selected == 0,
                format!("{:?}, {selected} selected", c.split),
            )
        }),
        Step::Picture("dragged.png"),
        Step::Do("double-click the divider", double_click),
        Step::Wait(HOVER + 4),
        Step::Wait(SETTLE),
        Step::Check("S3 a double-click goes back to halves", halves),
        Step::Click(Spot::Noted("view head", "0", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("head.png"),
        Step::Escape,
        Step::Do("open four views", |c, _, _| {
            c.open_view(Wanted::Four);
            Ok(c.tabs_line())
        }),
        Step::Wait(SETTLE),
        Step::Picture("four.png"),
        Step::Drag(
            divider("cross"),
            off("cross", -60.0, 30.0),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check("S4 the middle moves both", |c, _, _| {
            verdict(
                c.split.across < 0.45 && c.split.down > 0.55 && c.shown == Shown::Four,
                format!("{:?}", c.split),
            )
        }),
        Step::Picture("four-dragged.png"),
        Step::Do("open the plan on its own", |c, _, run| {
            c.panes[0].camera.zoom(0.5);
            let looks = c.panes[0].camera;
            run.numbers = vec![looks.distance];
            c.open_alone(0);
            Ok(c.tabs_line())
        }),
        Step::Wait(SETTLE),
        Step::Check("S5 it looks as it did", |c, _, run| {
            let now = c.panes[c.active].camera.distance;
            verdict(
                run.numbers == [now] && c.shown == Shown::One(0),
                format!("{now}, {}", c.tabs_line()),
            )
        }),
    ]
}

/// Two clicks on the divider, soon enough after each other.
fn double_click(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let spot = Spot::Noted("dividers", "upright", 0.0, 0.0);
    let at = c.resolve(ui.ctx(), spot).ok_or("no divider")?;
    // Two frames can take longer than a double-click may, on a machine without a graphics card.
    ui.ctx()
        .options_mut(|options| options.input_options.max_double_click_delay = 5.0);
    run.timed.push((0, egui::Event::PointerMoved(at)));
    for (frame, pressed) in [true, false, true, false].into_iter().enumerate() {
        let event = pointer_button(at, egui::PointerButton::Primary, pressed);
        run.timed.push((HOVER + frame as u32 / 2, event));
    }
    Ok(format!("{at:?}"))
}

fn halves(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    verdict(c.split == Split::HALVES, format!("{:?}", c.split))
}
