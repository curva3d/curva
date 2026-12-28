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
    steps.extend(placing());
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

/// Views placed on layouts: from the menu, dragged through the Layouts tab onto a row, and
/// dragged onto the open layout; then a view locked and the list by level.
fn placing() -> Vec<Step> {
    let mut steps = vec![
        Step::Do("two layouts and two levels", |c, _, _| {
            let paper = || curva_document::layouts::paper_size("A1").ok_or("no A1");
            for (name, number) in [("Ground floor plan", "A-101"), ("Section A-A", "A-102")] {
                let id = c.doc.add_layout(name.to_owned(), paper()?, true);
                c.doc
                    .set_layout_text(id, curva_document::layout_folders::NUMBER, number);
            }
            let ground = c.doc.add_level("Ground floor", 0.0);
            c.doc.add_level("Level 1", 3000.0);
            let mut plan = c.doc.saved_view("Ground").ok_or("no view")?.clone();
            plan.level = ground;
            c.doc.save_view(plan);
            Ok(format!("{ground:?}"))
        }),
        Step::Wait(SETTLE),
        Step::RightClick(view("Ground")),
        Step::Wait(SETTLE),
        Step::Hover(item("Place on layout")),
        Step::Wait(SETTLE),
        Step::Picture("place-menu.png"),
    ];
    steps.extend(click(item("A-101  Ground floor plan")));
    steps.extend([
        Step::Picture("placed.png"),
        Step::Check("V10 it is on the layout chosen", |c, _, _| {
            placed_on(c, "Ground", &["A-101"])
        }),
        Step::Press(view("Street"), LEFT, egui::Modifiers::NONE),
        Step::Move(Spot::Tab(layout::Piece::Layouts)),
        Step::Wait(SETTLE),
        Step::Picture("over-the-tab.png"),
        Step::Move(Spot::Noted("layout", "1", 0.0, 0.0)),
        Step::Wait(SETTLE),
        Step::Picture("over-a-row.png"),
        Step::Release(LEFT, egui::Modifiers::NONE),
        Step::Wait(SETTLE),
        Step::Picture("layouts.png"),
        Step::Check("V11 held over the tab, then let go on a row", |c, _, _| {
            placed_on(c, "Street", &["A-102"])
        }),
        Step::Click(Spot::Noted("placed", "Street", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("detail-chosen.png"),
        Step::Check("V12 its row opens the layout with it chosen", |c, _, _| {
            let sheet = c.doc.layouts()[1].clone();
            let chosen = c.doc.selection() == vec![sheet.details[0].frame];
            let open = c.open_layout() == Some(sheet.id);
            verdict(chosen && open, format!("chosen {chosen}, open {open}"))
        }),
        Step::Click(Spot::Tab(layout::Piece::Views), false),
        Step::Wait(SETTLE),
        Step::Drag(view("Ground 2"), Spot::Screen(0.5, 0.5), LEFT),
        Step::Wait(SETTLE),
        Step::Picture("dropped-on-sheet.png"),
        Step::Check("V13 let go on the open layout, it is there", |c, _, _| {
            placed_on(c, "Ground 2", &["A-102"])
        }),
        Step::RightClick(view("Ground")),
        Step::Wait(SETTLE),
    ]);
    steps.extend(click(item("Locked")));
    steps.extend(click(PLUS));
    steps.push(Step::Picture("plus-all.png"));
    steps.extend(click(item("List by level")));
    steps.extend([
        Step::Picture("by-level.png"),
        Step::Check("V14 locked, and listed under its level", |c, ui, _| {
            let locked = c.doc.view_locked("Ground");
            let level = spot_rect(ui.ctx(), ("folder", "Ground floor")).is_some();
            verdict(locked && level, format!("locked {locked}, level {level}"))
        }),
    ]);
    steps
}

fn placed_on(c: &Curva, view: &str, wanted: &[&str]) -> Result<String, String> {
    let id = c.doc.saved_view(view).ok_or("no view")?.id;
    let on = c.doc.view_placement(id).into_iter();
    let on: Vec<String> = on.map(|(_, number)| number).collect();
    let said = c.processor.log().last().cloned();
    verdict(on == wanted, format!("{on:?}, said {said:?}"))
}
