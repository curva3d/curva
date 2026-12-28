//! The Properties panel's checks: the view with nothing selected, several objects at once, and a
//! running command's settings.

use super::*;
use crate::ui_checks::{HOVER, spot_rect};

pub(super) fn properties() -> Vec<Step> {
    let mut steps = view_and_several();
    steps.extend(door_groups());
    steps.extend(command_settings());
    steps.extend(live_boolean());
    steps.extend(detail_size());
    steps
}

/// The middle of the value at the right end of the row called `name`.
fn field(name: &'static str) -> Spot {
    Spot::Noted("field", name, 150.0, 0.0)
}

fn view_and_several() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("give Properties the window's height", tall_properties),
        Step::Wait(SETTLE),
        Step::Picture("view.png"),
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command("5000,4000"),
        Step::Command(""),
        Step::Command("Line"),
        Step::Command("0,6000"),
        Step::Command("4000,6000"),
        Step::Command("ZoomExtents"),
        Step::Do("select everything", |c, _, _| {
            let ids: Vec<u64> = c.doc.state().objects.iter().map(|o| o.id).collect();
            c.doc.select(&ids);
            Ok(format!("{} selected", ids.len()))
        }),
        Step::Wait(SETTLE),
        Step::Picture("several-kinds.png"),
        Step::Click(Spot::Noted("kind", "2 walls", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("R1 clicking a kind leaves only that kind", |c, _, _| {
            let selected = c.doc.selection().len();
            verdict(selected == 2, format!("{selected} selected"))
        }),
        Step::Picture("two-walls.png"),
        Step::Click(field("Unconnected height"), false),
        Step::Wait(3),
        Step::Type("2500"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("R2 a height typed once is both walls'", |c, _, _| {
            let heights = heights(c);
            verdict(heights == [2.5, 2.5], format!("{heights:?} m"))
        }),
        Step::Command("undo"),
        Step::Check("R3 one undo takes it back from both", |c, _, _| {
            let heights = heights(c);
            let back = heights.len() == 2 && heights.iter().all(|h| *h != 2.5);
            verdict(back, format!("{heights:?} m"))
        }),
        Step::Wait(3),
        Step::Do("select one wall", |c, _, _| {
            let id = walls(c).first().map(|(id, _)| *id).ok_or("no wall")?;
            c.doc.select(&[id]);
            Ok(format!("{id}"))
        }),
        Step::Wait(SETTLE),
        Step::Picture("one-wall.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

/// A door in the first wall: its library settings in groups, all but Shape folded.
fn door_groups() -> Vec<Step> {
    vec![
        Step::Command("door"),
        Step::Command("2000,300"),
        Step::Wait(6),
        Step::Do("give Properties the window's height", tall_properties),
        Step::Do("select the door", |c, _, _| {
            let id = door(c).ok_or("no door")?.0;
            c.doc.select(&[id]);
            Ok(format!("{id}"))
        }),
        Step::Wait(SETTLE),
        Step::Picture("door.png"),
        Step::Do("scroll Properties to its groups that fold", scroll_down),
        Step::Wait(SETTLE),
        Step::Picture("door-groups.png"),
        Step::Click(Spot::Noted("field", "Drawing", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("door-drawing.png"),
        Step::Check("R8 a click on Drawing opens its settings", |_, ui, _| {
            let open = spot_rect(ui.ctx(), ("field", "Plan opening angle"));
            verdict(open.is_some(), format!("{open:?}"))
        }),
        Step::Escape,
        Step::Wait(3),
    ]
}

/// The door, with its own settings.
fn door(c: &Curva) -> Option<(u64, curva_document::opo::OpoObject)> {
    let mut all = walls(c).into_iter();
    all.find(|(_, opo)| opo.opo_type == curva_architecture::doors::DOOR_TYPE)
}

fn command_settings() -> Vec<Step> {
    vec![
        Step::Do("put the panels back, Layers in front", |c, _, _| {
            let standard = layout::Layout::default();
            let side = standard.panel_of(layout::Piece::Layers).ok_or("no side")?;
            c.layout = standard.with_active(side, 1);
            verdict(
                !c.layout.is_in_view(layout::Piece::Properties),
                "Properties behind".to_owned(),
            )
        }),
        Step::Wait(SETTLE),
        Step::Command("Fillet"),
        Step::Wait(SETTLE),
        Step::Picture("command-running.png"),
        Step::Check("R4 a command's settings come to the front", |c, _, _| {
            let front = c.layout.is_in_view(layout::Piece::Properties);
            verdict(front, format!("options {:?}", c.processor.options()))
        }),
        Step::Click(field("Radius"), false),
        Step::Wait(3),
        Step::Type("250"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("R5 a value typed there is the command's", |c, _, _| {
            let options = c.processor.options();
            let there = options.iter().any(|(_, label)| label == "Radius=250");
            verdict(there, format!("{options:?}"))
        }),
        Step::Picture("command-radius.png"),
        Step::Escape,
        Step::Wait(3),
        Step::Check("R6 Escape ends it and Layers is back", |c, _, _| {
            let back = c.layout.is_in_view(layout::Piece::Layers);
            let running = c.processor.running();
            verdict(
                back && running.is_none(),
                format!("{running:?}, back {back}"),
            )
        }),
        Step::Do("give Properties the window's height", tall_properties),
        Step::Command("Fillet"),
        Step::Wait(SETTLE),
        Step::Picture("command-whole.png"),
        Step::Click(Spot::Noted("foot", "first", 0.0, 0.0), false),
        Step::Wait(3),
        Step::Check("R7 Cancel under the settings ends it", |c, _, _| {
            let running = c.processor.running();
            verdict(running.is_none(), format!("{running:?}"))
        }),
    ]
}

/// Two boxes joined, which stay in the result: its buttons in Properties.
fn live_boolean() -> Vec<Step> {
    vec![
        Step::Do("join two boxes", |c, _, _| {
            for at in [0.0, 500.0] {
                let high = [at + 1000.0; 3];
                let cube = Body::cuboid([at; 3], high).map_err(debug_text)?;
                c.doc.add_body(cube);
            }
            let ids: Vec<u64> = c.doc.state().objects.iter().map(|o| o.id).collect();
            c.doc.select(&ids[ids.len() - 2..]);
            Ok("two boxes selected".to_owned())
        }),
        Step::Command("BooleanUnion"),
        Step::Wait(SETTLE),
        Step::Do("select the result", |c, _, _| {
            let id = live(c).ok_or("no live boolean")?;
            c.doc.select(&[id]);
            Ok(format!("{id}"))
        }),
        Step::Wait(SETTLE),
        Step::Picture("live-boolean.png"),
        Step::Click(Spot::Noted("foot named", "Break link", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("R9 Break link leaves a plain solid", |c, _, _| {
            verdict(live(c).is_none(), format!("live: {:?}", live(c)))
        }),
    ]
}

/// The object made of others that it still follows.
fn live(c: &Curva) -> Option<u64> {
    let mut objects = c.doc.state().objects.iter();
    objects.find(|o| o.live.is_some()).map(|o| o.id)
}

/// A detail on a sheet, made wider by typing.
fn detail_size() -> Vec<Step> {
    vec![
        Step::Do("open a sheet with a detail", |c, _, _| {
            let unit = curva_document::layouts::PaperUnit::Millimetres;
            let size = [420.0, 297.0];
            let sheet = c.doc.add_layout_sized("A3".to_owned(), size, unit);
            c.go_to_space(Some(sheet));
            Ok(format!("sheet {sheet}"))
        }),
        Step::Wait(SETTLE),
        Step::Command("Detail"),
        Step::Command("20,20"),
        Step::Command("220,120"),
        Step::Wait(SETTLE),
        Step::Do("select the detail", |c, _, _| {
            let frame = detail(c).ok_or("no detail")?.0;
            c.doc.select(&[frame]);
            Ok(format!("{frame}"))
        }),
        Step::Wait(SETTLE),
        Step::Picture("detail.png"),
        Step::Click(field("Width"), false),
        Step::Wait(3),
        Step::Type("300"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("R10 a detail is as wide as typed", |c, _, _| {
            let size = detail(c).map(|(_, size)| size);
            let wide = size.is_some_and(|[w, h]| (w - 300.0).abs() < 1e-6 && h > 99.0);
            verdict(wide, format!("{size:?} mm"))
        }),
    ]
}

/// The frame and the size of the detail on the first sheet.
fn detail(c: &Curva) -> Option<(u64, [f64; 2])> {
    let sheet = c.doc.layouts().first()?.id;
    let (detail, [low, high]) = c.doc.details_on(sheet).into_iter().next()?;
    Some((detail.frame, [high[0] - low[0], high[1] - low[1]]))
}

/// Properties in a place of its own, tall enough for every row.
fn tall_properties(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let place = layout::Dock::Floating { x: 440.0, y: 60.0 };
    let size = egui::vec2(340.0, 520.0);
    let piece = layout::Piece::Properties;
    c.layout = c.layout.pulled(piece, place, size);
    Ok("floating".to_owned())
}

/// Turns the wheel over Properties until its folded groups are in view.
fn scroll_down(_: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    scroll_to(ui, run, ("field", "Drawing"))
}

/// Turns the wheel over Properties until what was noted at `spot` is in view.
pub(super) fn scroll_to(
    ui: &egui::Ui,
    run: &mut UiChecks,
    spot: (&'static str, &'static str),
) -> Result<String, String> {
    let wanted = spot_rect(ui.ctx(), spot).ok_or("nothing there")?;
    let down = wanted.center().y - 400.0;
    let over = egui::pos2(wanted.center().x, 400.0);
    run.timed.push((0, egui::Event::PointerMoved(over)));
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -down),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    };
    run.timed.push((HOVER, wheel));
    Ok(format!("{down} points"))
}

/// Every wall and door, with its own settings.
fn walls(c: &Curva) -> Vec<(u64, curva_document::opo::OpoObject)> {
    let objects = c.doc.state().objects.iter();
    objects
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) => Some((object.id, opo.clone())),
            _ => None,
        })
        .collect()
}

/// The walls' heights in metres; 0 for one that keeps its type's.
fn heights(c: &Curva) -> Vec<f64> {
    let height = |opo: &curva_document::opo::OpoObject| {
        let kept = opo.values.get("unconnected_height");
        kept.and_then(serde_json::Value::as_f64).unwrap_or(0.0)
    };
    walls(c).iter().map(|(_, opo)| height(opo)).collect()
}
