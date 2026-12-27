//! The Layers panel's checks: several layers at once, renaming, sorting, and columns that scroll
//! sideways under the names.

use super::*;
use crate::layout::Column;

/// From one row to the next. The cell noted last is the last row's, Slabs.
const STEP_UP: f32 = 30.0;

/// The name of the row called `name`, clear of its arrow and circle.
fn row(name: &'static str) -> Spot {
    Spot::Noted("layer", name, -60.0, 0.0)
}

pub(super) fn layers() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Do("make three layers", |c, _, _| {
            for name in ["Walls", "Doors", "Slabs"] {
                c.doc.add_layer(name.to_owned());
            }
            // Alone, so that nothing lies over it in the check's small window.
            c.layout = c.layout.without(layout::Piece::Properties);
            c.layout = c.layout.pulled(
                layout::Piece::Layers,
                layout::Dock::Floating { x: 440.0, y: 60.0 },
                egui::vec2(340.0, 380.0),
            );
            Ok("made".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("layers.png"),
        Step::Click(row("Walls"), false),
        Step::Wait(3),
        Step::Do("pick Doors too, as Ctrl does", |c, _, _| {
            let doors = named(c, "Doors")?;
            let keys = egui::Modifiers::COMMAND;
            c.pick_layer(doors, &[], keys);
            Ok("picked".to_owned())
        }),
        Step::Wait(3),
        Step::Click(Spot::Noted("layer cell", "On", 0.0, -STEP_UP), false),
        Step::Wait(3),
        Step::Check("Y1 a change in one goes to every one picked", |c, _, _| {
            let on = ["Walls", "Doors", "Slabs"].map(|name| shown(c, name));
            verdict(
                on == [false, false, true],
                format!("Walls, Doors, Slabs on: {on:?}"),
            )
        }),
        Step::Picture("two-picked.png"),
    ];
    steps.extend(sideways_and_names());
    steps
}

fn sideways_and_names() -> Vec<Step> {
    vec![
        Step::Drag(
            Spot::Noted("table", "sideways", 0.0, 0.0),
            Spot::Noted("table", "sideways", 160.0, 0.0),
            egui::PointerButton::Primary,
        ),
        Step::Wait(3),
        Step::Picture("scrolled.png"),
        Step::Check(
            "Y2 the last column comes into sight, the names stay",
            |c, ui, _| {
                let last = rect(ui, "layer cell", "New detail on")?;
                let panel = c.drawn_of(layout::Piece::Layers).ok_or("no panel")?;
                let name = rect(ui, "layer", "Slabs")?;
                let there = last.max.x <= panel.max.x && name.min.x >= panel.min.x;
                verdict(there, format!("column {last:.0?} in panel {panel:.0?}"))
            },
        ),
        Step::Do("sort by name, downwards", |c, _, _| {
            c.frames.layers_ui.sort = Some((Column::Name, true));
            Ok("sorted".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("Y3 sorted by name, downwards", |_, ui, _| {
            let names = ["Walls", "Slabs", "Doors", "Default"];
            let tops = names.map(|name| rect(ui, "layer", name).map_or(0.0, |r| r.min.y));
            verdict(tops.is_sorted() && tops[0] > 0.0, format!("{tops:?}"))
        }),
        Step::Do("open the name of Slabs", |c, _, _| {
            let slabs = named(c, "Slabs")?;
            c.frames.layers_ui.renaming = Some((slabs, String::new()));
            Ok("open".to_owned())
        }),
        Step::Wait(3),
        Step::Type("Floors"),
        Step::Enter,
        Step::Wait(3),
        Step::Check("Y4 typed over and kept", |c, _, _| {
            let names: Vec<&str> = c.doc.layers().iter().map(|l| l.name.as_str()).collect();
            let kept = names.contains(&"Floors") && !names.contains(&"Slabs");
            verdict(kept, format!("{names:?}"))
        }),
        Step::Do("name a layer state", |c, _, _| {
            c.frames.layers_ui.naming_state = Some(String::new());
            Ok("open".to_owned())
        }),
        Step::Wait(3),
        Step::Type("Plan"),
        Step::Enter,
        Step::Wait(3),
        Step::Check(
            "Y5 the layers are kept under a name and come back",
            |c, _, _| {
                let walls = named(c, "Walls")?;
                let on = shown(c, "Walls");
                c.doc.set_layer_visible(walls, !on);
                let found = c.doc.restore_layer_state("Plan");
                verdict(found && shown(c, "Walls") == on, format!("kept {found}"))
            },
        ),
    ]
}

/// Where something noted was last drawn.
fn rect(ui: &egui::Ui, kind: &str, name: &str) -> Result<egui::Rect, String> {
    ui_checks::spot_rect(ui.ctx(), (kind, name)).ok_or_else(|| format!("no {name}"))
}

fn named(c: &Curva, name: &str) -> Result<u64, String> {
    let layer = c.doc.state().layer_named(name);
    layer.ok_or_else(|| format!("no layer {name}"))
}

fn shown(c: &Curva, name: &str) -> bool {
    named(c, name).is_ok_and(|id| c.doc.state().layer_shown(id))
}
