//! What Properties says about an object that remembers how it was made (plan step 7b): a loft's
//! curves are listed and a click on one selects it, and the curve says what is made from it.

use super::*;
use curva_document::Recipe;

/// The lists stand under an object's own settings.
const SCROLL: Step = Step::Do("scroll Properties to the lists", |_, ui, run| {
    properties::scroll_to(ui, run, ("ui.properties.made_from", "0"))
});

pub(super) fn memory() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Do("a loft through three lines", loft),
        Step::Click(Spot::Tab(layout::Piece::Properties), false),
        Step::Wait(SETTLE),
        Step::Picture("made-from.png"),
        Step::Click(linked("ui.properties.made_from", "0"), false),
        Step::Wait(SETTLE),
        Step::Check(
            "M1 a click on a curve it is made from selects it",
            |c, _, run| {
                let chosen = c.doc.selection();
                verdict(chosen == run.ids[..1], format!("{chosen:?}"))
            },
        ),
        Step::Picture("used-by.png"),
        Step::Click(linked("ui.properties.used_by", "0"), false),
        Step::Wait(SETTLE),
        Step::Check(
            "M2 a click on what it is used by selects that",
            |c, _, run| {
                let chosen = c.doc.selection();
                verdict(chosen == run.ids[3..], format!("{chosen:?}"))
            },
        ),
    ];
    steps.extend(building());
    steps
}

/// A wall on a level with a corner, a window and a dimension: what it is made from and used by.
fn building() -> Vec<Step> {
    vec![
        Step::Do("walls on a level, with a window", walls),
        Step::Wait(SETTLE),
        SCROLL,
        Step::Wait(SETTLE),
        Step::Picture("wall.png"),
        Step::Click(linked("ui.properties.used_by", "0"), false),
        Step::Wait(SETTLE),
        SCROLL,
        Step::Wait(SETTLE),
        Step::Picture("window.png"),
        Step::Check("M3 a wall's window is one click away", |c, _, run| {
            let chosen = c.doc.selection();
            verdict(chosen == run.ids[2..], format!("{chosen:?}"))
        }),
        Step::Click(linked("ui.properties.made_from", "0"), false),
        Step::Wait(SETTLE),
        Step::Check("M4 and so is the window's wall", |c, _, run| {
            let chosen = c.doc.selection();
            verdict(chosen == run.ids[..1], format!("{chosen:?}"))
        }),
        SCROLL,
        Step::Wait(SETTLE),
        Step::Click(linked("ui.properties.made_from", "3"), false),
        Step::Wait(SETTLE),
        Step::Check("M5 a wall's corner leads to the wall there", |c, _, run| {
            let chosen = c.doc.selection();
            verdict(chosen == run.ids[1..2], format!("{chosen:?}"))
        }),
    ]
}

fn walls(c: &mut Curva, _: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    use curva_architecture::{walls::WALL_TYPE, windows::WINDOW_TYPE};
    use curva_document::opo::{Host, OpoObject, PATH};
    let ground = c.doc.add_level("Ground floor", 0.0).ok_or("no level")?;
    c.doc.add_level("Level 1", 3000.0).ok_or("no level")?;
    let mut wall = |path: [[f64; 3]; 2]| {
        let id = c
            .doc
            .add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, path.to_vec()));
        c.doc.put_on_level(id, Some(ground));
        c.doc.edit_opo(id, |opo| {
            if let Some(level) = &mut opo.level {
                level.reaches_above = true;
            }
        });
        id
    };
    let long = wall([[0.0, 6000.0, 0.0], [9000.0, 6000.0, 0.0]]);
    let corner = wall([[9000.0, 6000.0, 0.0], [9000.0, 9000.0, 0.0]]);
    let window = OpoObject::new(WINDOW_TYPE).hosted(Host::new(long, 4000.0));
    run.ids = vec![long, corner, c.doc.add_opo(window)];
    c.doc.select(&run.ids[..1]);
    Ok(format!("{:?}", run.ids))
}

fn linked(list: &'static str, row: &'static str) -> Spot {
    Spot::Noted(list, row, 0.0, 0.0)
}

fn loft(c: &mut Curva, _: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    for command in [
        ["Line", "0,0,0", "4000,0,0"],
        ["Line", "0,1000,2000", "4000,1000,2000"],
        ["Line", "0,0,4000", "4000,0,4000"],
    ] {
        for typed in command {
            c.processor.submit(&mut c.doc, typed);
        }
    }
    let lines: Vec<u64> = c.doc.state().objects.iter().map(|o| o.id).collect();
    c.doc.select(&lines);
    c.processor.submit(&mut c.doc, "Loft");
    if c.processor.is_running() {
        c.processor.submit(&mut c.doc, "");
    }
    let made = c.doc.state().objects.iter().map(|o| o.id);
    run.ids = made.collect();
    let last = *run.ids.last().ok_or("nothing made")?;
    c.doc.select(&[last]);
    let maker = c
        .doc
        .recipe_of(last)
        .map(|recipe: Recipe| recipe.maker().to_owned());
    verdict(
        run.ids.len() == 4,
        format!("{:?}, made by {maker:?}", run.ids),
    )
}
