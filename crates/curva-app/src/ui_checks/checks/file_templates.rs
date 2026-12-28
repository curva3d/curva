//! File templates: one saved without its objects, chosen from the list `New` shows, set as the one new
//! files start with, and a damaged one said while the file starts empty.

use super::*;
use curva_document::file_templates::{self, ARCHITECTURE_MILLIMETRES};

const ROW: Spot = Spot::Noted("file template", "Office", 0.0, 0.0);

const NEW_KEYS: Step = Step::Do("press Ctrl+N", |_, _, run| {
    run.chord(egui::Key::N, egui::Modifiers::COMMAND);
    Ok("Ctrl+N".to_owned())
});

pub(super) fn file_template_steps() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("a layer of one's own", |c, _, _| {
            c.doc.add_layer("Office".to_owned());
            Ok("Office".to_owned())
        }),
        Step::Command("Line"),
        Step::Command("0,0"),
        Step::Command("1000,0"),
        Step::Command("SaveAsTemplate"),
        Step::Wait(SETTLE),
        Step::Type("Office"),
        Step::Wait(3),
        Step::Picture("save.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("T1 saved without its objects", |_, _, _| {
            let folder = file_templates::folder().ok_or("no folder")?;
            let held = file_templates::start("Office", Some(&folder)).map_err(|e| e.0)?;
            let held = held.ok_or("empty")?;
            let layer = held.state().layer_named("Office").is_some();
            let objects = held.state().objects.len();
            verdict(layer && objects == 0, format!("objects {objects}"))
        }),
        Step::Command("New"),
        Step::Command("No"),
        Step::Wait(SETTLE),
        Step::Click(ROW, false),
        Step::Wait(SETTLE),
        Step::Picture("new.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("T2 New starts from the one chosen", |c, _, _| {
            let layer = c.doc.state().layer_named("Office").is_some();
            let last = c.settings.last_file_template.clone();
            let clean = c.doc.state().objects.is_empty() && !c.doc.unsaved_changes();
            verdict(layer && clean && last == "Office", format!("last {last}"))
        }),
        Step::Do("new files start with Curva's own", |c, _, _| {
            ARCHITECTURE_MILLIMETRES.clone_into(&mut c.settings.file_template);
            Ok(ARCHITECTURE_MILLIMETRES.to_owned())
        }),
        NEW_KEYS,
        Step::Wait(SETTLE),
        Step::Check("T3 Ctrl+N takes the default at once", |c, _, _| {
            let sheets = c.doc.layouts().len();
            let asks = c.processor.is_running();
            verdict(
                sheets == 2 && !asks,
                format!("sheets {sheets}, asks {asks}"),
            )
        }),
        Step::Do("the default is damaged", |c, _, _| {
            let folder = file_templates::folder().ok_or("no folder")?;
            std::fs::write(folder.join("Office.curva"), "none").map_err(|e| e.to_string())?;
            "Office".clone_into(&mut c.settings.file_template);
            Ok("Office".to_owned())
        }),
        NEW_KEYS,
        Step::Wait(SETTLE),
        Step::Picture("damaged.png"),
        Step::Check(
            "T4 a damaged default is said, and the file is empty",
            |c, _, _| {
                let told = c
                    .processor
                    .log()
                    .iter()
                    .any(|line| line.contains("Office cannot"));
                let empty = c.doc.layouts().is_empty() && !c.processor.is_running();
                verdict(told && empty, format!("told {told}, empty {empty}"))
            },
        ),
    ]
}
