//! The menu of an object: opened by holding the right button still, chosen from by a click or by
//! sliding with the button held, and never in the way of a quick right click, which is Enter.

use super::*;
use egui::{Modifiers, PointerButton};

/// The most frames a menu may take to open: it opens after `ui_kit::MENU_AFTER` of wall time, and
/// a fast machine draws many frames in that time. Not a count of frames to wait out: the wait ends
/// the frame the menu is open.
const OPENS_WITHIN: u32 = 900;

/// Waits until the menu is open, for the steps after a right-button press held still.
const OPENS: Step = Step::WaitUntil("the object menu opens", menu_open, OPENS_WITHIN);

fn menu_open(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    verdict(open(c), format!("open {}", open(c)))
}

pub(super) fn object_menu() -> Vec<Step> {
    let mut steps = chosen_from();
    steps.extend(out_of_the_way());
    steps.extend(of_a_wall());
    steps
}

/// Where no object is.
const EMPTY: Spot = Spot::Screen(0.35, 0.3);

/// Opened over an object and over nothing, and chosen from both ways.
fn chosen_from() -> Vec<Step> {
    let item = |name| Spot::Noted("object menu", name, 0.0, 0.0);
    let right = PointerButton::Secondary;
    let on_box = Spot::Model(VIEW, [2.0, 1.5, 2.0]);
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Box"),
        Step::Command("0,0"),
        Step::Command("4,3"),
        Step::Command("2"),
        Step::Command("ZoomExtents"),
        Step::Command("SelNone"),
        Step::Wait(SETTLE),
        Step::Press(on_box, right, Modifiers::NONE),
        OPENS,
        Step::Check(
            "M1 holding still over an object selects it and opens its menu",
            |c, _, _| {
                let chosen = c.doc.selection().len();
                verdict(
                    open(c) && chosen == 1,
                    format!("open {}, {chosen} selected", open(c)),
                )
            },
        ),
        Step::Release(right, Modifiers::NONE),
        Step::Wait(4),
        Step::Picture("object.png"),
        Step::Check(
            "M2 letting go leaves it open and is not Enter",
            |c, _, _| {
                verdict(
                    open(c) && !c.processor.is_running(),
                    format!("open {}", open(c)),
                )
            },
        ),
        Step::Click(item("Hide"), false),
        Step::Wait(4),
        Step::Check("M3 Hide hides the object and closes the menu", |c, _, _| {
            let hidden = c.doc.state().objects.iter().filter(|o| o.hidden).count();
            verdict(
                hidden == 1 && !open(c),
                format!("{hidden} hidden, open {}", open(c)),
            )
        }),
        Step::Press(EMPTY, right, Modifiers::NONE),
        OPENS,
        Step::Picture("view.png"),
        Step::Move(item("Show")),
        Step::Release(right, Modifiers::NONE),
        Step::Wait(4),
        Step::Check(
            "M4 sliding onto Show and letting go shows it again",
            |c, _, _| {
                let hidden = c.doc.state().objects.iter().filter(|o| o.hidden).count();
                verdict(
                    hidden == 0 && !open(c),
                    format!("{hidden} hidden, open {}", open(c)),
                )
            },
        ),
    ]
}

/// A drag still turns the view, Escape closes the menu, and a quick click is Enter.
fn out_of_the_way() -> Vec<Step> {
    let right = PointerButton::Secondary;
    vec![
        Step::Do("note the camera", |c, _, run| {
            run.numbers = c.panes[c.active].camera.forward().to_vec();
            Ok("noted".to_owned())
        }),
        Step::Drag(EMPTY, Spot::Screen(0.5, 0.5), right),
        Step::Wait(4),
        Step::Check(
            "M5 a right drag still turns the view, with no menu",
            |c, _, run| {
                let now = c.panes[c.active].camera.forward().to_vec();
                verdict(now != run.numbers && !open(c), format!("open {}", open(c)))
            },
        ),
        Step::Press(EMPTY, right, Modifiers::NONE),
        OPENS,
        Step::Release(right, Modifiers::NONE),
        Step::Escape,
        Step::Wait(3),
        Step::Check("M6 Escape closes it", |c, _, _| {
            verdict(!open(c), format!("open {}", open(c)))
        }),
        Step::Command("Line"),
        Step::Command("0,0"),
        Step::Command("1,0"),
        Step::RightClick(EMPTY),
        Step::Wait(4),
        Step::Check(
            "M7 a quick right click is Enter, and runs the last command again",
            |c, _, _| {
                verdict(
                    c.processor.running() == Some("Line") && !open(c),
                    format!("running {:?}", c.processor.running()),
                )
            },
        ),
        Step::Escape,
        Step::Wait(3),
    ]
}

/// A wall's menu has what only walls can do.
fn of_a_wall() -> Vec<Step> {
    let right = PointerButton::Secondary;
    vec![
        Step::Command("Wall"),
        Step::Command("10,0"),
        Step::Command("6000,0"),
        Step::Command(""),
        Step::Escape,
        Step::Command("SelNone"),
        Step::Command("ZoomExtents"),
        Step::Wait(SETTLE),
        Step::Press(
            Spot::Model(VIEW, [3000.0, 0.0, 1500.0]),
            right,
            Modifiers::NONE,
        ),
        OPENS,
        Step::Release(right, Modifiers::NONE),
        Step::Wait(4),
        Step::Picture("wall.png"),
        Step::Check("M8 a wall's menu can flip and split it", |c, _, _| {
            let has = |name| c.menu_offers(name);
            verdict(has("Flip") && has("WallSplit"), format!("open {}", open(c)))
        }),
        Step::Escape,
        Step::Wait(3),
    ]
}

fn open(c: &Curva) -> bool {
    c.mouse.object_menu.is_some()
}
