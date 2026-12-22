//! The Styles panel (plan step 7d): a wall's build-up is changed in its rows, and a column follows
//! the size of its style.

use super::*;
use curva_architecture::style::Kind;
use curva_architecture::style_edit;

const PANEL: layout::Piece = layout::Piece::ObjectStyles;

pub(super) fn object_styles() -> Vec<Step> {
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
    ]
}

/// How far right of a row's middle its thickness is.
const THICKNESS: f32 = 125.0;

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
