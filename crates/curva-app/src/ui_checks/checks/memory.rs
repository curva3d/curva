//! What Properties says about an object that remembers how it was made (plan step 7b): a loft's
//! curves are listed and a click on one selects it, and the curve says what is made from it.

use super::*;
use curva_document::Recipe;

pub(super) fn memory() -> Vec<Step> {
    vec![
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
    ]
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
