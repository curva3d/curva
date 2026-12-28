//! The Views panel's check (plan `ui-frame.md` §7e): what a new model lists, a view saved from the
//! plus, named, opened and deleted from the list, and folders that views are dragged into.

use super::*;
use crate::ui_checks::spot_rect;

const LEFT: egui::PointerButton = egui::PointerButton::Primary;
const PLUS: Spot = Spot::Noted("plus", "list", 0.0, 0.0);

fn view(name: &'static str) -> Spot {
    Spot::Noted("view", name, 0.0, 0.0)
}

fn folder(name: &'static str) -> Spot {
    Spot::Noted("folder", name, 0.0, 0.0)
}

fn item(name: &'static str) -> Spot {
    Spot::Noted("menu", name, 0.0, 0.0)
}

pub(super) fn views() -> Vec<Step> {
    let mut steps = saving();
    steps.extend(opening());
    steps.extend(folders());
    steps.extend(copying());
    steps
}

/// A click, then time for what it opens.
fn click(spot: Spot) -> [Step; 2] {
    [Step::Click(spot, false), Step::Wait(SETTLE)]
}

/// The list before anything is saved, then a view from the plus, named as it is typed.
fn saving() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Command("Box"),
        Step::Command("0,0"),
        Step::Command("4000,3000"),
        Step::Command("2000"),
        Step::Command("Views"),
        Step::Wait(SETTLE),
        Step::Picture("nothing-saved.png"),
        Step::Check("V1 a new model lists its own views", |_, ui, _| {
            let shown = ["3D", "Plans"].map(|name| spot_rect(ui.ctx(), ("folder", name)));
            verdict(shown.iter().all(Option::is_some), format!("{shown:?}"))
        }),
    ];
    steps.extend(click(PLUS));
    steps.push(Step::Picture("plus.png"));
    steps.extend(click(item("Save this view")));
    steps.extend([
        Step::Type("Street"),
        Step::Wait(SETTLE),
        Step::Picture("naming.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("V2 the view is saved under the name typed", |c, _, _| {
            let named = c.panes[c.active].named.as_deref() == Some("Street");
            let held = c.doc.saved_view("Street").is_some() && c.doc.views().len() == 1;
            verdict(held && named, format!("held {held}, on screen {named}"))
        }),
    ]);
    steps
}

/// A plan saved too, then each opened from its row.
fn opening() -> Vec<Step> {
    let mut steps = vec![
        Step::Do("a plan at 1:50", |c, _, _| {
            c.open_view(crate::open_views::Wanted::View(StandardView::Top));
            c.save_view_as("Ground".to_owned());
            let id = c.doc.saved_view("Ground").ok_or("no view")?.id;
            c.doc.set_view_scale(id, Some(1.0 / 50.0));
            Ok("saved".to_owned())
        }),
        Step::Wait(SETTLE),
    ];
    steps.extend(click(view("Ground")));
    steps.push(Step::Picture("plan-open.png"));
    steps.push(Step::Check("V3 a click opens the view", |c, _, _| {
        let pane = &c.panes[c.active];
        let right = pane.named.as_deref() == Some("Ground") && pane.view == StandardView::Top;
        verdict(right, format!("{:?} {:?}", pane.named, pane.view))
    }));
    steps.extend(click(view("Street")));
    steps.push(Step::Check(
        "V4 the other goes back to its own tab",
        |c, _, _| {
            let pane = &c.panes[c.active];
            let right = pane.named.as_deref() == Some("Street");
            verdict(right, format!("{:?}", pane.named))
        },
    ));
    steps
}

/// A folder made and named, and a view dragged into it.
fn folders() -> Vec<Step> {
    let mut steps = click(PLUS).to_vec();
    steps.extend(click(item("New folder")));
    steps.extend([
        Step::Type("Competition"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Drag(view("Ground"), folder("Competition"), LEFT),
        Step::Wait(SETTLE),
        Step::Picture("folders.png"),
        Step::Check("V5 a view dragged onto a folder is in it", |c, _, _| {
            let listed = c.doc.saved_view("Ground").ok_or("no view")?.listed_folder();
            verdict(listed == "Competition", listed)
        }),
        Step::RightClick(folder("Competition")),
        Step::Wait(SETTLE),
        Step::Picture("folder-menu.png"),
    ]);
    steps.extend(click(item("Delete folder")));
    steps.push(Step::Check("V6 its views outlive a folder", |c, _, _| {
        let listed = c.doc.saved_view("Ground").ok_or("no view")?.listed_folder();
        verdict(listed == "Plan", listed)
    }));
    steps
}

/// A view duplicated and deleted from its menu.
fn copying() -> Vec<Step> {
    let mut steps = vec![
        Step::RightClick(view("Ground")),
        Step::Wait(SETTLE),
        Step::Picture("view-menu.png"),
    ];
    steps.extend(click(item("Duplicate")));
    steps.extend([
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("V7 a copy keeps the scale", |c, _, _| {
            let copy = c.doc.saved_view("Ground 2").ok_or("no copy")?;
            verdict(copy.scale == Some(1.0 / 50.0), format!("{:?}", copy.scale))
        }),
        Step::RightClick(view("Street")),
        Step::Wait(SETTLE),
    ]);
    steps.extend(click(item("Delete view")));
    steps.extend([
        Step::Picture("deleted.png"),
        Step::Check("V8 deleted, its tab stays as it was", |c, _, _| {
            let gone = c.doc.saved_view("Street").is_none();
            let named = c.panes[c.active].named.clone();
            verdict(gone && named.is_none(), format!("gone {gone}, {named:?}"))
        }),
        Step::Command("Undo"),
        Step::Wait(SETTLE),
        Step::Check("V9 Undo brings it back", |c, _, _| {
            let back = c.doc.saved_view("Street").is_some();
            verdict(back, format!("back {back}"))
        }),
    ]);
    steps
}
