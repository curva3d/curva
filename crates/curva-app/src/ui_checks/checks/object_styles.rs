//! The Styles panel (plan step 7d): a wall's build-up is changed in its rows, and a column follows
//! the size of its style.

use super::*;
use curva_architecture::style::Kind;
use curva_architecture::style_edit;

const PANEL: layout::Piece = layout::Piece::ObjectStyles;

pub(super) fn object_styles() -> Vec<Step> {
    let mut steps = build_ups();
    steps.extend(sizes());
    steps.extend(by_command());
    steps
}

/// The command of one kind opens the panel on it.
fn by_command() -> Vec<Step> {
    vec![
        Step::Command("DoorStyles"),
        Step::Wait(SETTLE),
        Step::Check("S9 DoorStyles opens the panel on doors", |c, _, _| {
            let kind = c.frames.styles_ui.kind();
            let drawn = c.layout.panel_of(PANEL).is_some();
            verdict(drawn && kind == Kind::Door, format!("{kind:?}"))
        }),
        Step::Click(Spot::Noted("top", "search", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Type("Styles"),
        Step::Wait(SETTLE),
        Step::Picture("styles-commands.png"),
        Step::Escape,
        Step::Wait(SETTLE),
    ]
}

/// A wall's layers, and styles copied and deleted.
fn build_ups() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("a wall style, open", wall_style),
        Step::Wait(SETTLE),
        Step::Picture("styles-wall.png"),
        Step::Click(button("Add a layer"), false),
        Step::Wait(SETTLE),
        Step::Check("S1 the plus adds a layer", |c, _, _| layers(c, 3)),
        Step::Click(Spot::Noted("style layer", "2", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("S2a a click on any part of a layer picks it", |c, _, _| {
            let picked = c.frames.styles_ui.picked_layer();
            verdict(picked == Some(2), format!("{picked:?}"))
        }),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("style layer", "2", THICKNESS, 0.0), false),
        Step::Wait(SETTLE),
        Step::Type("80"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("S2 a thickness is typed in place", |c, _, _| {
            let layers = &c.doc.object_styles()[0].layers;
            let thick: Vec<f64> = layers.iter().map(|layer| layer.thickness).collect();
            verdict(
                thick.iter().any(|t| (t - 0.08).abs() < 1e-9),
                format!("{thick:?}"),
            )
        }),
        Step::Picture("styles-layers.png"),
        Step::Do("take it back", |c, _, _| {
            c.doc.undo();
            Ok("undone".to_owned())
        }),
        Step::Check("S3 one undo takes the thickness back", |c, _, _| {
            let layers = &c.doc.object_styles()[0].layers;
            let thick: Vec<f64> = layers.iter().map(|layer| layer.thickness).collect();
            verdict(
                thick.iter().all(|t| (t - 0.08).abs() > 1e-9),
                format!("{thick:?}"),
            )
        }),
        Step::Click(button("Copy the style"), false),
        Step::Wait(SETTLE),
        Step::Check("S4 the copy is made", |c, _, _| {
            let names: Vec<&str> = c.doc.object_styles().iter().map(|s| &*s.name).collect();
            verdict(names == ["Default", "Default (2)"], format!("{names:?}"))
        }),
        Step::Click(button("Delete the style"), false),
        Step::Wait(SETTLE),
        Step::Check("S5 and deleted", |c, _, _| {
            let count = c.doc.object_styles().len();
            verdict(count == 1, format!("{count} left"))
        }),
    ]
}

/// A column style's sizes, and the columns on them.
fn sizes() -> Vec<Step> {
    vec![
        Step::Do("the sizes of a column style", column_style),
        Step::Wait(SETTLE),
        Step::Click(button("Add a size"), false),
        Step::Wait(SETTLE),
        Step::Check("S6 the plus adds a size", |c, _, _| {
            let styles = c.doc.object_styles();
            let sizes = styles.last().map_or(0, |style| style.sizes.len());
            verdict(sizes == 2, format!("{sizes} sizes"))
        }),
        Step::Picture("styles-sizes.png"),
        Step::Do(
            "two columns on it, one with a width of its own",
            two_columns,
        ),
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("style size", "300 x 300", WIDTH, 0.0), false),
        Step::Wait(SETTLE),
        Step::Type("500"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check(
            "S7 a new width reaches a column, but not one typed on it",
            |c, _, run| {
                let widths: Vec<Option<f64>> = run.ids.iter().map(|id| width_of(c, *id)).collect();
                verdict(widths == [Some(0.5), Some(0.25)], format!("{widths:?}"))
            },
        ),
        Step::Picture("styles-used.png"),
    ]
}

/// How far right of a row's middle its thickness is.
const THICKNESS: f32 = 125.0;

/// How far right of a size's middle its width is.
const WIDTH: f32 = 6.0;

fn width_of(c: &Curva, id: u64) -> Option<f64> {
    c.doc.opo_object(id)?.values.get("width")?.as_f64()
}

/// Two columns drawn with the command and given the style, so that their bodies are really rebuilt.
fn two_columns(c: &mut Curva, _: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    for line in ["Column", "Style", "Default", "Size", "300 x 300", "0,0"] {
        c.processor.submit(&mut c.doc, line);
    }
    for line in ["Column", "Style", "Default", "Size", "300 x 300", "2000,0"] {
        c.processor.submit(&mut c.doc, line);
    }
    let objects = c.doc.state().objects.iter();
    let columns = objects.filter(|object| matches!(object.shape, Shape::Opo(_)));
    run.ids = columns.map(|object| object.id).collect();
    if let Some(last) = run.ids.last() {
        c.doc.edit_opo(*last, |column| {
            column.values.insert("width".into(), 0.25.into());
        });
    }
    let widths: Vec<Option<f64>> = run.ids.iter().map(|id| width_of(c, *id)).collect();
    verdict(widths == [Some(0.3), Some(0.25)], format!("{widths:?}"))
}

fn button(name: &'static str) -> Spot {
    Spot::Noted("list button", name, 0.0, 0.0)
}

fn wall_style(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let mut made = Ok(());
    c.undoable(|doc| {
        made = style_edit::add(doc, Kind::Wall)
            .and_then(|name| {
                style_edit::change(doc, Kind::Wall, &name, |styles| {
                    let new = style_edit::new_layer();
                    let id = styles.add_layer(Kind::Wall, &name, 1, new)?;
                    let wool = Some("mineral_wool".to_owned());
                    styles.set_material(Kind::Wall, &name, id, wool)
                })
            })
            .map(|_| ());
    });
    made.map_err(|problem| problem.to_string())?;
    c.edit_style(Kind::Wall, "Default");
    let drawn = c.layout.panel_of(PANEL);
    verdict(drawn.is_some(), format!("in {drawn:?}"))
}

fn column_style(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let mut made = Ok(String::new());
    c.undoable(|doc| made = style_edit::add(doc, Kind::Column));
    let name = made.map_err(|problem| problem.to_string())?;
    c.edit_style(Kind::Column, &name);
    Ok(name)
}

fn layers(c: &Curva, wanted: usize) -> Result<String, String> {
    let count = c.doc.object_styles()[0].layers.len();
    verdict(count == wanted, format!("{count} layers"))
}
