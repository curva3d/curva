//! The Views and Layouts panel's checks (spec `ui-frame.md`, step 7e): saving a view and a viewpoint
//! from the plus, a clone folder, dragging a view onto the Layouts tab, a layout's row and the open
//! sheet, and one view on two layouts. `list-rows` has the lists' menus: listing by level, a
//! layout copied, pasted and made from a template, and the questions before one is deleted. A view shown from the list becomes the active one, as the
//! rest of Curva is told.

use super::*;
use crate::ui_checks::spot_rect;

const LEFT: egui::PointerButton = egui::PointerButton::Primary;

fn view(name: &'static str) -> Spot {
    Spot::Noted("view", name, 0.0, 0.0)
}

fn item(name: &'static str) -> Spot {
    Spot::Noted("menu", name, 0.0, 0.0)
}

pub(super) fn views() -> Vec<Step> {
    let mut steps = saving();
    steps.extend(cloning());
    steps.extend(placing());
    steps.extend(on_the_open_sheet());
    steps
}

/// The menus of the two lists, on two levels with a view each, one of them on a sheet.
pub(super) fn list_rows() -> Vec<Step> {
    let plus = Spot::Noted("plus", "list", 0.0, 0.0);
    let sheet = Spot::Noted("layout", "Plans", 0.0, 0.0);
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Do("two levels, their views, a sheet and a template", two_plans),
        Step::Command("views"),
        Step::Wait(SETTLE),
        Step::Picture("by-folder.png"),
        Step::Do("list by level", |c, _, _| {
            c.list_views_by(curva_document::Grouping::Level);
            Ok("by level".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("by-level.png"),
        Step::Check("R1 listed by level, the highest first", |_, ui, _| {
            let top = |name| spot_rect(ui.ctx(), ("view", name)).map(|rect| rect.min.y);
            let (upper, ground) = (top("Upper"), top("Ground"));
            let right = upper.is_some() && upper < ground;
            verdict(right, format!("Upper at {upper:?}, Ground at {ground:?}"))
        }),
        Step::RightClick(view("Ground")),
        Step::Wait(SETTLE),
        Step::Click(item("Delete view"), false),
        Step::Wait(SETTLE),
        Step::Picture("delete-view.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("R2 Return keeps a view that is on a layout", |c, _, _| {
            let kept = c.doc.saved_view("Ground").is_some();
            verdict(kept, format!("kept {kept}"))
        }),
        Step::Command("layouts"),
        Step::Wait(SETTLE),
        Step::RightClick(sheet),
        Step::Wait(SETTLE),
        Step::Picture("layout-menu.png"),
        Step::Click(item("Copy to clipboard"), false),
        Step::Wait(SETTLE),
        Step::Click(plus, false),
        Step::Wait(SETTLE),
        Step::Click(item("Paste"), false),
        Step::Wait(SETTLE),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("R3 a copied layout is pasted with its view", |c, _, _| {
            let ground = c.doc.saved_view("Ground").ok_or("no view")?.id;
            let on = c.doc.sheets_using_view(ground).len();
            verdict(on == 2, format!("Ground is on {on} layouts"))
        }),
    ];
    steps.extend(deleting(sheet));
    steps
}

/// The layout deleted from its menu: Escape leaves it, Delete takes it and leaves its view.
fn deleting(sheet: Spot) -> Vec<Step> {
    let ask = [
        Step::RightClick(sheet),
        Step::Wait(SETTLE),
        Step::Click(item("Delete"), false),
        Step::Wait(SETTLE),
    ];
    let mut steps = ask.to_vec();
    steps.extend([
        Step::Picture("delete-layout.png"),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Check("R4 Escape keeps the layout", |c, _, _| {
            let layouts = c.doc.layouts().len();
            verdict(layouts == 3, format!("{layouts} layouts"))
        }),
    ]);
    steps.extend(ask);
    steps.extend([
        Step::Click(
            Spot::Noted("ui.layouts.delete_title", "first", 0.0, 0.0),
            false,
        ),
        Step::Wait(SETTLE),
        Step::Check("R5 Delete takes it, and its view stays", |c, _, _| {
            let layouts = c.doc.layouts().len();
            let view = c.doc.saved_view("Ground").is_some();
            let right = layouts == 2 && view;
            verdict(right, format!("{layouts} layouts, the view {view}"))
        }),
    ]);
    steps
}

fn two_plans(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    use curva_document::viewpoints::Viewpoint;
    c.open_view(crate::open_views::Wanted::View(StandardView::Top));
    for (name, height) in [("Ground", 0.0), ("Upper", 3000.0)] {
        let level = c.doc.add_level(name, height).ok_or("no level")?;
        c.save_view_as(name.to_owned());
        let view = c.doc.saved_view(name).ok_or("no view")?.id;
        c.doc.set_viewpoint(view, Some(Viewpoint::Level(level)));
    }
    let paper = curva_document::layouts::PaperUnit::Millimetres;
    let sheet = c
        .doc
        .add_layout_sized("Plans".to_owned(), [420.0, 297.0], paper);
    c.place_view_on_row(sheet, "Ground");
    let template = c
        .doc
        .add_layout_sized("A3 title".to_owned(), [420.0, 297.0], paper);
    c.doc.set_template(template, true);
    Ok(format!("{} layouts", c.doc.layouts().len()))
}

/// The list before anything is saved, then a view and a viewpoint from the plus.
fn saving() -> Vec<Step> {
    let plus = Spot::Noted("plus", "list", 0.0, 0.0);
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Box"),
        Step::Command("0,0"),
        Step::Command("4000,3000"),
        Step::Command("2000"),
        Step::Command("ZoomExtents"),
        Step::Wait(SETTLE),
        Step::Check(
            "V0 the panel stands at the left from the start",
            |c, ui, _| {
                let rect = c.drawn_of(layout::Piece::Views).ok_or("no Views")?;
                let mark = spot_rect(ui.ctx(), ("folder", "3D")).is_some();
                verdict(
                    rect.min.x < 20.0 && mark,
                    format!("{rect:?}, 3D listed {mark}"),
                )
            },
        ),
        Step::Picture("nothing-saved.png"),
        Step::Do("save two views", save_two_views),
        Step::Command("views"),
        Step::Wait(SETTLE),
        Step::Check("V1 the Views command opens the panel", views_open),
        Step::Do("show the second view from its row", show_second_view),
        Step::Wait(SETTLE),
        Step::Check(
            "V2 showing a view from the list makes it the active view",
            second_view_active,
        ),
        Step::Click(view("Plan A"), false),
        Step::Wait(SETTLE),
        Step::Check("V3 a click opens a view in a tab of its own", |c, _, _| {
            let tabs = c.tabs_line();
            let right = tabs.contains("Plan A*") && tabs.contains("Plan B");
            verdict(right, tabs)
        }),
        Step::Do("turn the view", |c, _, _| {
            c.panes[c.active].camera.orbit(120.0, 40.0);
            Ok("turned".to_owned())
        }),
        Step::Click(plus, false),
        Step::Wait(SETTLE),
        Step::Picture("plus.png"),
        Step::Click(item("Save viewpoint in Plan A"), false),
        Step::Wait(SETTLE),
        Step::Type("Courtyard"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check(
            "V4 a viewpoint is saved and named as it is made",
            |c, ui, _| {
                let id = c.doc.saved_view("Plan A").ok_or("no Plan A")?.id;
                let points = c.doc.view_positions(id);
                let names: Vec<&str> = points.iter().map(|p| p.name.as_str()).collect();
                let row = spot_rect(ui.ctx(), ("viewpoint", "Courtyard")).is_some();
                verdict(
                    names == ["Courtyard"] && row,
                    format!("{names:?}, row {row}"),
                )
            },
        ),
        Step::Do("turn it again", |c, _, run| {
            run.numbers = c.panes[c.active].camera.forward().to_vec();
            c.panes[c.active].camera.orbit(-200.0, 10.0);
            Ok("turned".to_owned())
        }),
        Step::Click(Spot::Noted("viewpoint", "Courtyard", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("V5 a click on a viewpoint looks from there", |c, _, run| {
            let now = c.panes[c.active].camera.forward().to_vec();
            verdict(now == run.numbers, format!("{now:?}"))
        }),
    ]
}

/// A clone folder from its dialog.
fn cloning() -> Vec<Step> {
    vec![
        Step::Do("two levels and a plan", |c, _, _| {
            c.doc.add_level("Ground floor", 0.0);
            c.doc.add_level("Level 1", 3000.0);
            c.open_view(crate::open_views::Wanted::View(StandardView::Top));
            c.save_view_as("Plan".to_owned());
            Ok(format!(
                "{} levels",
                c.doc.state().levels.highest_first().len()
            ))
        }),
        Step::Click(Spot::Noted("plus", "list", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Click(item("New clone folder…"), false),
        Step::Wait(SETTLE),
        Step::Picture("clone-folder.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check(
            "V6 a clone folder makes a view for each level",
            |c, _, _| {
                let views = c.doc.views_in_folder(Some("Floor plans"));
                let names: Vec<&str> = views.iter().map(|v| v.name.as_str()).collect();
                let right = names == ["Floor plans, Ground floor", "Floor plans, Level 1"];
                verdict(right, format!("{names:?}"))
            },
        ),
        Step::Do("one more level", |c, _, _| {
            c.doc.add_level("Roof", 6000.0);
            Ok("Roof".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("V7 a new level gets its view by itself", |c, _, _| {
            let count = c.doc.views_in_folder(Some("Floor plans")).len();
            verdict(count == 3, format!("{count} views"))
        }),
        Step::Picture("views.png"),
    ]
}

/// Views dragged onto sheets.
fn placing() -> Vec<Step> {
    let ground = view("Floor plans, Ground floor");
    vec![
        Step::Do("two sheets", |c, _, _| {
            let paper = curva_document::layouts::PaperUnit::Millimetres;
            for name in ["A-101", "A-102"] {
                c.doc
                    .add_layout_sized(name.to_owned(), [420.0, 297.0], paper);
            }
            Ok("A-101 and A-102".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Hold(ground),
        Step::Hover(Spot::Tab(layout::Piece::Layouts)),
        Step::Wait(SETTLE),
        Step::Check(
            "V8 held over the Layouts tab, the panel turns to it",
            |c, ui, _| {
                let row = spot_rect(ui.ctx(), ("layout", "A-101")).is_some();
                let place = c.layout.panel_of(layout::Piece::Layouts);
                let place = place.and_then(|panel| c.layout.place(panel));
                let on = place.is_some_and(|place| place.showing() == layout::Piece::Layouts);
                verdict(on && row, format!("on {on}, row {row}"))
            },
        ),
        Step::Hover(Spot::Noted("layout", "A-101", 0.0, 0.0)),
        Step::Picture("dragging.png"),
        Step::LetGo,
        Step::Wait(SETTLE),
        Step::Check(
            "V9 let go on a layout, it is on it at its scale",
            |c, _, _| {
                let view = c
                    .doc
                    .saved_view("Floor plans, Ground floor")
                    .ok_or("no view")?;
                let sheets = c.doc.sheets_using_view(view.id);
                let layout = *sheets.first().ok_or("on no sheet")?;
                let details = c.doc.details_on(layout);
                let scale = details.first().and_then(|(detail, _)| detail.scale);
                let name = c.sheet_number(layout);
                verdict(
                    name == "A-101" && scale == Some(0.01),
                    format!("{name}, {scale:?}"),
                )
            },
        ),
        Step::Click(Spot::Noted("layout", "A-102", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("V10 a click opens a layout", |c, _, _| {
            let open = c.open_layout().map(|id| c.sheet_number(id));
            verdict(open.as_deref() == Some("A-102"), format!("{open:?}"))
        }),
    ]
}

/// A view that is on a sheet already dropped on the open one too, that sheet in Properties, and the
/// sheet deleted.
fn on_the_open_sheet() -> Vec<Step> {
    let ground = view("Floor plans, Ground floor");
    vec![
        Step::Click(Spot::Tab(layout::Piece::Views), false),
        Step::Wait(SETTLE),
        Step::Drag(ground, Spot::Screen(0.45, 0.45), LEFT),
        Step::Wait(SETTLE),
        Step::Check("V11 a view can be on two sheets", |c, _, _| {
            let view = c
                .doc
                .saved_view("Floor plans, Ground floor")
                .ok_or("no view")?;
            let sheets = c.doc.sheets_using_view(view.id);
            let names: Vec<String> = sheets.iter().map(|id| c.sheet_number(*id)).collect();
            verdict(names == ["A-101", "A-102"], format!("{names:?}"))
        }),
        Step::Picture("two-sheets.png"),
        Step::Do("a perspective on it too", |c, _, _| {
            let layout = c.open_layout().ok_or("no sheet")?;
            c.place_view_on_row(layout, "Plan A");
            c.open_piece(layout::Piece::Layouts);
            Ok("placed".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Click(Spot::Tab(layout::Piece::Properties), false),
        Step::Wait(SETTLE),
        Step::Picture("layouts.png"),
        Step::Click(Spot::Noted("field", "Name", 100.0, 0.0), false),
        Step::Wait(4),
        Step::Type(" ground floor"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check(
            "V12 the open sheet's name is typed in Properties",
            |c, _, _| {
                let layout = c.open_layout().and_then(|id| c.doc.layout(id));
                let name = layout.ok_or("no sheet")?.name.clone();
                verdict(name.contains("ground floor"), name)
            },
        ),
        Step::Do("delete the sheet", |c, _, run| {
            run.count = c.doc.views().len();
            let layout = c.open_layout().ok_or("no sheet")?;
            c.go_to_space(None);
            c.undoable(|doc| doc.delete_layout(layout));
            Ok(format!("{} views before", run.count))
        }),
        Step::Wait(SETTLE),
        Step::Check("V13 deleting a sheet keeps its views", |c, _, run| {
            let now = c.doc.views().len();
            verdict(now == run.count, format!("{now} views"))
        }),
    ]
}

fn save_two_views(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.save_view_as("Plan A".to_owned());
    c.save_view_as("Plan B".to_owned());
    Ok("saved Plan A and Plan B".to_owned())
}

fn views_open(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let placed = c.layout.panel_of(layout::Piece::Views).is_some();
    verdict(placed, format!("Views panel placed: {placed}"))
}

fn show_second_view(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.show_view_row("Plan B");
    Ok("showed Plan B".to_owned())
}

fn second_view_active(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let named = c.panes[c.active].named.clone();
    let id = c.doc.saved_view("Plan B").map(|saved| saved.id);
    let active = c.doc.active_view();
    verdict(
        named.as_deref() == Some("Plan B") && id.is_some() && active == id,
        format!("pane shows {named:?}; active view {active:?}; Plan B is {id:?}"),
    )
}
