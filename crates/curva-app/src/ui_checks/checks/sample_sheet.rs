//! The sample sheet: one small two-level house drawn by script, printed to a PDF at 1:100 and 1:50 on
//! A3 sheets, with PNG pictures of each page at 200 dpi and the model saved as `.3dm`. It runs with
//! `scripts/sample-sheet.sh`, so it can be run again. Not on main yet: stairs, columns, beams, room
//! areas (Space), section lines, hatches and a title block; those are left out and named in the notes.

use super::*;
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_viewport::print::{LayoutDrawing, PrintColour, layout_drawing_styled, page_png};

/// The pictures are written at this resolution.
const DPI: f64 = 200.0;

pub(super) fn sample_sheet() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a ground floor and a first floor", add_levels),
        // The ground floor: four walls round an 8 m by 6 m house, each from the last one's end.
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("8000,0"),
        Step::Command("8000,6000"),
        Step::Command("0,6000"),
        Step::Command("0,0"),
        Step::Escape,
        Step::Wait(8),
        Step::Command("door"),
        Step::Command("1500,0"),
        Step::Wait(6),
        Step::Command("door"),
        Step::Command("6500,6000"),
        Step::Wait(6),
        Step::Command("window"),
        Step::Command("8000,3000"),
        Step::Wait(6),
        Step::Command("window"),
        Step::Command("0,3000"),
        Step::Wait(6),
        Step::Command("slab"),
        Step::Command("0,0"),
        Step::Command("8000,0"),
        Step::Command("8000,6000"),
        Step::Command("0,6000"),
        Step::Command(""),
        Step::Command(""),
        Step::Wait(8),
        Step::Command("dim"),
        Step::Command("0,-800"),
        Step::Command("8000,-800"),
        Step::Command("4000,-900"),
        Step::Wait(6),
        Step::Command("dim"),
        Step::Command("-800,0"),
        Step::Command("-800,6000"),
        Step::Command("-900,3000"),
        Step::Wait(6),
        // The first floor: the same outline, drawn on its own level.
        Step::Do("make the first floor current", first_floor_current),
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("8000,0"),
        Step::Command("8000,6000"),
        Step::Command("0,6000"),
        Step::Command("0,0"),
        Step::Escape,
        Step::Wait(8),
        Step::Do("add the A3 sheets at 1:100 and 1:50", add_sheets),
        Step::Do(
            "print the sheets to a PDF and write the pictures",
            write_outputs,
        ),
        Step::Check(
            "S1 the sample sheet's PDF and pictures were written",
            written,
        ),
    ]
}

fn add_levels(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let ground = c
        .doc
        .add_level("Ground floor", 0.0)
        .ok_or("no ground floor")?;
    let first = c
        .doc
        .add_level("First floor", 3000.0)
        .ok_or("no first floor")?;
    run.ids = vec![ground, first];
    c.doc.set_current_level(ground);
    verdict(true, format!("levels {ground} and {first}"))
}

fn first_floor_current(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let first = *run.ids.get(1).ok_or("the levels were not added")?;
    verdict(
        c.doc.set_current_level(first),
        "first floor current".to_owned(),
    )
}

/// Two A3 landscape sheets, one per scale, each with a plan of the house.
fn add_sheets(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let paper = curva_document::layouts::paper_size("A3").ok_or("no A3 paper")?;
    let frame_corners = vec![
        [20.0, 20.0, 0.0],
        [400.0, 20.0, 0.0],
        [400.0, 277.0, 0.0],
        [20.0, 277.0, 0.0],
    ];
    let mut sheets = Vec::new();
    for (name, scale) in [("Plan 1-100", 0.01), ("Plan 1-50", 0.02)] {
        let sheet = c.doc.add_layout(name.to_owned(), paper, true);
        c.doc.set_space(Some(sheet));
        let frame = c
            .doc
            .add(Curve::polyline(frame_corners.clone(), true).map_err(debug_text)?);
        c.doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [4000.0, 3000.0, 0.0],
                distance: 8000.0,
                scale: Some(scale),
                display: "Display".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        c.doc.set_space(None);
        sheets.push(sheet);
    }
    run.ids.extend(sheets.iter().copied());
    verdict(sheets.len() == 2, format!("{} sheets", sheets.len()))
}

fn write_outputs(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheets: Vec<u64> = run.ids.iter().skip(2).copied().collect();
    let pdf = run.folder.join("sample-sheet.pdf");
    c.print(&curva_commands::PrintJob {
        changed_only: false,
        layouts: sheets.clone(),
        colour: curva_commands::JobColour::Colour,
        output: Default::default(),
        to: curva_commands::PrintTo::Pdf(pdf.display().to_string()),
    });
    c.print(&curva_commands::PrintJob {
        changed_only: false,
        layouts: sheets.clone(),
        colour: curva_commands::JobColour::Grey,
        output: Default::default(),
        to: curva_commands::PrintTo::Pdf(
            run.folder
                .join("sample-sheet-grey.pdf")
                .display()
                .to_string(),
        ),
    });
    let a1 = curva_document::layouts::paper_size("A1").ok_or("no A1 paper")?;
    c.print(&curva_commands::PrintJob {
        changed_only: false,
        layouts: sheets.clone(),
        colour: curva_commands::JobColour::Colour,
        output: curva_commands::PrintOutput {
            paper: Some(a1),
            scale_widths: true,
        },
        to: curva_commands::PrintTo::Pdf(
            run.folder.join("sample-sheet-a1.pdf").display().to_string(),
        ),
    });
    let style = crate::styles::style_of(&c.doc, &c.panes[0]);
    for (number, sheet) in sheets.iter().enumerate() {
        let drawing: LayoutDrawing = layout_drawing_styled(
            &c.doc,
            *sheet,
            &FieldContext::now(c.doc.path()),
            PrintColour::Display,
            Some(&*style),
        )
        .ok_or("a sheet has no page")?;
        if number == 0 {
            let mut text = String::new();
            for mark in &drawing.page.marks {
                if let curva_document::drawing::Mark::Line {
                    points,
                    closed,
                    width,
                    ..
                } = mark
                {
                    text.push_str(&format!("{closed} {width:.3} {points:?}\n"));
                }
            }
            std::fs::write(run.folder.join("marks-1-100.txt"), text).map_err(debug_text)?;
        }
        let bytes = page_png(&drawing.page, DPI)?;
        std::fs::write(
            run.folder.join(format!("sample-sheet-{}.png", number + 1)),
            bytes,
        )
        .map_err(debug_text)?;
    }
    write_listing(c, run)?;
    curva_formats::write_3dm(&c.doc, &run.folder.join("sample-sheet.3dm"))?;
    verdict(true, format!("{} pictures", sheets.len()))
}

/// Writes each object's id and what hosts it, to read the wall and door links from a file.
fn write_listing(c: &Curva, run: &UiChecks) -> Result<(), String> {
    let mut listing = String::new();
    for object in &c.doc.state().objects {
        let host = match &object.shape {
            curva_document::Shape::Opo(opo) => format!(
                "opo {:?} host={:?}",
                opo.opo_type,
                opo.host.as_ref().map(|h| h.wall)
            ),
            other => format!("{:?}", std::mem::discriminant(other)),
        };
        listing.push_str(&format!("{} {}\n", object.id, host));
    }
    std::fs::write(run.folder.join("objects.txt"), listing).map_err(debug_text)
}

fn written(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let names = [
        "sample-sheet.pdf",
        "sample-sheet-grey.pdf",
        "sample-sheet-a1.pdf",
        "sample-sheet-1.png",
        "sample-sheet-2.png",
        "sample-sheet.3dm",
    ];
    let missing: Vec<&str> = names
        .into_iter()
        .filter(|name| !run.folder.join(name).exists())
        .collect();
    verdict(missing.is_empty(), format!("missing: {missing:?}"))
}
