//! The print checks: what a sheet's details print, and the PDF `Print` writes (#1186).

use super::*;
use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
use curva_document::drawing::Mark;
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_viewport::print::{PrintColour, layout_page};

// ---- Check: clipped and shaded details in print ----

/// A 1000 mm box with a line under it and two above, on three sheets: a Wireframe detail, a Shaded
/// one, and a Shaded one a clipping plane cuts across the middle of the box. The three are printed
/// to one PDF, which a person can open beside the screen.
pub(super) fn print_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add the box, the lines and three sheets", add_print_sheets),
        Step::Check(
            "Pr1 a wireframe detail prints the line under the box",
            wireframe_shows_all,
        ),
        Step::Check(
            "Pr2 a shaded detail leaves out the line the box hides",
            shaded_hides,
        ),
        Step::Check(
            "Pr3 a clipped detail prints only the kept side and fills the cut",
            clipped_keeps,
        ),
        Step::Check("Pr4 the three sheets print to a PDF", print_to_pdf),
    ]
}

/// The box, the line under it, the line above the side the plane cuts away, and the line above
/// the side it keeps: their ids go in `run.ids`, then the three sheets'.
fn add_print_sheets(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let cube = Body::cuboid([0.0; 3], [1000.0; 3]).map_err(debug_text)?;
    let block = c.doc.add_body(cube);
    let mut ids = vec![block];
    for (from, to) in [
        ([100.0, 500.0, -500.0], [900.0, 500.0, -500.0]),
        ([200.0, 500.0, 1200.0], [200.0, 600.0, 1200.0]),
        ([800.0, 500.0, 1200.0], [800.0, 600.0, 1200.0]),
    ] {
        ids.push(c.doc.add(Curve::line(from, to).map_err(debug_text)?));
    }
    let paper = curva_document::layouts::paper_size("A4").ok_or("no A4 paper")?;
    let mut frames = Vec::new();
    for (name, display) in [
        ("Wireframe", "Wireframe"),
        ("Shaded", "Shaded"),
        ("Clipped", "Shaded"),
    ] {
        let sheet = c.doc.add_layout(name.to_owned(), paper, true);
        c.doc.set_space(Some(sheet));
        let corners = vec![
            [50.0, 50.0, 0.0],
            [150.0, 50.0, 0.0],
            [150.0, 150.0, 0.0],
            [50.0, 150.0, 0.0],
        ];
        let frame = c
            .doc
            .add(Curve::polyline(corners, true).map_err(debug_text)?);
        c.doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [500.0, 500.0, 0.0],
                distance: 4000.0,
                scale: Some(0.05),
                display: display.to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        c.doc.set_space(None);
        ids.push(sheet);
        frames.push(frame);
    }
    // A plane across the box at x = 500, cutting the third detail and keeping the side towards +X.
    let across = vec![
        [500.0, -100.0, -600.0],
        [500.0, 1100.0, -600.0],
        [500.0, 1100.0, 1400.0],
        [500.0, -100.0, 1400.0],
    ];
    let plane = c
        .doc
        .add(Curve::polyline(across, true).map_err(debug_text)?);
    c.doc.add_clipping_plane(ClippingPlane {
        frame: plane,
        flipped: false,
        views: vec![ClipView::Detail(frames[2])],
        section: SectionFill::Solid([1.0, 0.0, 0.0]),
        hatch: None,
    });
    if c.doc
        .plane_cut_of(plane)
        .is_some_and(|cut| cut.keep[0] < 0.0)
    {
        c.doc
            .change_clipping_plane(plane, |clip| clip.flipped = true);
    }
    run.ids = ids;
    Ok("box, three lines, three sheets and a clipping plane added".to_owned())
}

/// The marks sheet `number` (0 to 2) prints.
fn marks_of_sheet(c: &Curva, run: &UiChecks, number: usize) -> Result<Vec<Mark>, String> {
    let sheet = *run.ids.get(4 + number).ok_or("the sheets were not added")?;
    let fields = FieldContext::default();
    layout_page(&c.doc, sheet, &fields, PrintColour::Display)
        .map(|page| page.marks)
        .ok_or_else(|| "the sheet has no page".to_owned())
}

/// Which of the box and the three lines print as lines, in that order.
fn printed_of(marks: &[Mark], ids: &[u64]) -> [bool; 4] {
    std::array::from_fn(|i| {
        marks
            .iter()
            .any(|mark| matches!(mark, Mark::Line { source, .. } if *source == ids.get(i).copied()))
    })
}

fn wireframe_shows_all(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let found = printed_of(&marks_of_sheet(c, run, 0)?, &run.ids);
    verdict(
        found == [true; 4],
        format!("box, line under, line cut side, line kept side printed: {found:?}"),
    )
}

fn shaded_hides(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let found = printed_of(&marks_of_sheet(c, run, 1)?, &run.ids);
    verdict(
        found == [true, false, true, true],
        format!("box, line under, line cut side, line kept side printed: {found:?}"),
    )
}

fn clipped_keeps(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let marks = marks_of_sheet(c, run, 2)?;
    let found = printed_of(&marks, &run.ids);
    let filled = marks.iter().any(
        |mark| matches!(mark, Mark::Fill { source, .. } if *source == run.ids.first().copied()),
    );
    verdict(
        found == [true, false, false, true] && filled,
        format!(
            "box, line under, line cut side, line kept side printed: {found:?}; cut face filled {filled}"
        ),
    )
}

fn print_to_pdf(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let path = run.folder.join("print-details.pdf");
    let layouts = run
        .ids
        .get(4..)
        .ok_or("the sheets were not added")?
        .to_vec();
    c.print(&curva_commands::PrintJob {
        layouts,
        black: false,
        to: curva_commands::PrintTo::Pdf(path.display().to_string()),
    });
    let pdf = std::fs::read(&path).map_err(debug_text)?;
    verdict(
        pdf.starts_with(b"%PDF") && pdf.len() > 1000,
        format!("print-details.pdf, {} bytes", pdf.len()),
    )
}
