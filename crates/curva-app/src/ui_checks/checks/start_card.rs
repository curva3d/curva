//! The card on an empty model: it comes, a click on it is not one on the model, a file that is gone
//! leaves it, drawing puts it away and undoing does not bring it back.

use super::*;

fn button(name: &'static str) -> Spot {
    Spot::Noted("start", name, 0.0, 0.0)
}

fn shows(c: &Curva) -> bool {
    c.start.seen > 0.5
}

pub(super) fn start_card() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Do("a file that is there, and one that is gone", |c, _, _| {
            c.start.in_checks = true;
            let there = c.doc.save(&here("pavilion.curva"));
            there.map_err(debug_text)?;
            c.note_recent_file();
            c.doc.set_path(Some(here("gone.curva")));
            c.note_recent_file();
            let empty = curva_document::Document::default();
            c.doc.replace_with(empty);
            Ok("two recent files".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("card.png"),
        Step::Check("E1 an empty model has the card", |c, _, _| {
            verdict(shows(c), "in sight".to_owned())
        }),
        Step::Click(button("gone.curva"), false),
        Step::Wait(SETTLE),
        Step::Picture("gone.png"),
        Step::Check("E2 a file that is gone leaves the list", |c, _, _| {
            let file = recent::file().ok_or("no folder")?;
            let left = recent::RecentFiles::load(&file).files().len();
            let quiet = c.doc.selection().is_empty() && !c.processor.is_running();
            verdict(
                left == 1 && quiet && shows(c),
                format!("{left} left, nothing run {quiet}"),
            )
        }),
    ];
    steps.extend(drawing_and_opening());
    steps
}

/// A file beside the checks' own.
fn here(name: &str) -> std::path::PathBuf {
    recovery::app_folder().unwrap_or_default().join(name)
}

fn drawing_and_opening() -> Vec<Step> {
    vec![
        Step::Command("Line"),
        Step::Wait(SETTLE),
        Step::Check("E3 a command puts the card away", |c, _, _| {
            verdict(!shows(c), "out of sight".to_owned())
        }),
        Step::Command("0,0"),
        Step::Command("1000,0"),
        Step::Wait(SETTLE),
        Step::Command("Undo"),
        Step::Wait(SETTLE),
        Step::Check("E4 undoing does not bring it back", |c, _, _| {
            let empty = c.doc.state().objects.is_empty();
            verdict(empty && !shows(c), format!("empty {empty}"))
        }),
        Step::Do("a new file", |c, _, _| {
            c.doc.replace_with(curva_document::Document::default());
            Ok("new".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Click(button("pavilion.curva"), false),
        Step::Wait(SETTLE),
        Step::Check("E5 a click opens a recent file", |c, _, _| {
            let path = c.doc.path().and_then(|path| path.file_name());
            let opened = path.is_some_and(|name| name == "pavilion.curva");
            verdict(opened && !shows(c), format!("{path:?}"))
        }),
        Step::Do("a new file again", |c, _, _| {
            c.doc.replace_with(curva_document::Document::default());
            Ok("new".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Click(button("first"), false),
        Step::Wait(SETTLE),
        Step::Check("E6 Add ground floor adds it", |c, _, _| {
            let some = !c.doc.state().levels.is_empty();
            verdict(some && !shows(c), format!("a level {some}"))
        }),
    ]
}
