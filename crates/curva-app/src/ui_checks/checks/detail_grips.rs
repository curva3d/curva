//! The eight grips of a selected detail frame: a corner drag shrinks the frame from the far
//! corner, a side drag widens it, the drawing keeps its scale, and one undo returns the side.

use super::*;

const VALUES: usize = 9;

pub(super) fn detail_grips() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a rectangle and save Plan A", add_and_save),
        Step::Do("make a sheet with Plan A as a detail", make_sheet),
        Step::Do("open the sheet", open_sheet),
        Step::Wait(SETTLE * 2),
        Step::Do("make the detail a 1:50 top view", scaled_top),
        Step::Wait(SETTLE),
        Step::Click(Spot::Screen(0.2115, 0.386), false),
        Step::Wait(SETTLE),
        Step::Do("record the frame as it is", record),
        Step::Drag(
            Spot::Screen(0.359, 0.492),
            Spot::Screen(0.327, 0.466),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Do("record after the corner drag", record),
        Step::Drag(
            Spot::Screen(0.327, 0.375),
            Spot::Screen(0.3505, 0.375),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Do("record after the side drag", record),
        Step::Command("Undo"),
        Step::Wait(SETTLE),
        Step::Do("record after undo", record),
        Step::Check(
            "G1 a corner drag shrinks the frame from its far corner",
            corner_shrinks,
        ),
        Step::Check("G2 a side drag widens the frame on that side", side_widens),
        Step::Check(
            "G3 the drawing keeps its scale through both drags",
            scale_kept,
        ),
        Step::Check(
            "G4 the drawing's middle moves with the frame's middle",
            drawing_stays,
        ),
        Step::Check(
            "G5 one undo returns the frame to after the corner drag",
            one_undo,
        ),
    ]
}

fn add_and_save(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.doc.add(rectangle()?);
    c.save_view_as("Plan A".to_owned());
    Ok("rectangle and Plan A".to_owned())
}

fn make_sheet(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = c.doc.add_layout_sized(
        "D-101".to_owned(),
        [297.0, 210.0],
        curva_document::layouts::PaperUnit::Millimetres,
    );
    c.place_view_on_row(sheet, "Plan A");
    run.ids = vec![sheet];
    Ok(format!("sheet {sheet}"))
}

fn open_sheet(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = run.ids.first().copied().unwrap_or(0);
    c.go_to_space(Some(sheet));
    Ok(format!("sheet {sheet} shown"))
}

fn scaled_top(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = run.ids.first().copied().unwrap_or(0);
    let frame = c
        .doc
        .details_on(sheet)
        .first()
        .map(|(d, _)| d.frame)
        .ok_or("no detail")?;
    c.doc.change_detail(frame, |d| {
        d.projection = "Top".to_owned();
        d.scale = Some(0.02);
        d.target = [0.0, 0.0, 0.0];
    });
    Ok("Top at 1:50".to_owned())
}

/// The frame's state: width, height, low and high corners, the target and the scale.
fn state(c: &Curva, run: &UiChecks) -> Option<[f64; VALUES]> {
    let sheet = *run.ids.first()?;
    let (detail, [low, high]) = c.doc.details_on(sheet).into_iter().next()?;
    let target = detail.target;
    Some([
        high[0] - low[0],
        high[1] - low[1],
        low[0],
        low[1],
        high[0],
        high[1],
        target[0],
        target[1],
        detail.scale.unwrap_or(0.0),
    ])
}

fn record(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let values = state(c, run).ok_or("no detail on the sheet")?;
    run.ids.extend(values.map(f64::to_bits));
    Ok(format!("{values:.2?}"))
}

/// The recorded states, in the order they were recorded: before, after the corner, after the
/// side, after undo.
fn recorded(run: &UiChecks) -> Option<Vec<[f64; VALUES]>> {
    let bits = run.ids.get(1..)?;
    Some(
        bits.chunks(VALUES)
            .filter(|chunk| chunk.len() == VALUES)
            .map(|chunk| {
                let mut out = [0.0; VALUES];
                for (slot, bit) in out.iter_mut().zip(chunk) {
                    *slot = f64::from_bits(*bit);
                }
                out
            })
            .collect(),
    )
}

fn corner_shrinks(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let s = recorded(run).unwrap_or_default();
    let ok = s.len() == 4
        && s[1][0] < s[0][0] - 15.0
        && s[1][1] < s[0][1] - 5.0
        && (s[1][2] - s[0][2]).abs() < 0.5
        && (s[1][5] - s[0][5]).abs() < 0.5;
    verdict(
        ok,
        format!(
            "before {:.1}x{:.1}, after {:.1}x{:.1}",
            s[0][0], s[0][1], s[1][0], s[1][1]
        ),
    )
}

fn side_widens(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let s = recorded(run).unwrap_or_default();
    let ok = s.len() == 4 && s[2][0] > s[1][0] + 10.0 && (s[2][2] - s[1][2]).abs() < 0.5;
    verdict(
        ok,
        format!(
            "after corner {:.1} wide, after side {:.1} wide",
            s[1][0], s[2][0]
        ),
    )
}

fn scale_kept(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let s = recorded(run).unwrap_or_default();
    let ok = !s.is_empty()
        && s.iter()
            .all(|v| (v[8] - s[0][8]).abs() < 1e-12 && s[0][8] > 0.0);
    verdict(
        ok,
        format!("scale {:?}", s.iter().map(|v| v[8]).collect::<Vec<_>>()),
    )
}

fn drawing_stays(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let s = recorded(run).unwrap_or_default();
    // The target moves by the frame's middle shift divided by the scale.
    let expect = |from: &[f64; VALUES], to: &[f64; VALUES]| {
        let mid = |v: &[f64; VALUES], i: usize| (v[2 + i] + v[4 + i]) / 2.0;
        (
            from[6] + (mid(to, 0) - mid(from, 0)) / from[8],
            from[7] + (mid(to, 1) - mid(from, 1)) / from[8],
        )
    };
    let ok = s.len() == 4 && {
        let (ex, ey) = expect(&s[0], &s[1]);
        (ex - s[1][6]).abs() < 1e-6 * s[0][6].abs().max(1.0) + 1e-3
            && (ey - s[1][7]).abs() < 1e-6 * s[0][7].abs().max(1.0) + 1e-3
    };
    verdict(ok, format!("states {:.2?}", s))
}

fn one_undo(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let s = recorded(run).unwrap_or_default();
    let ok = s.len() == 4 && (0..VALUES).all(|i| (s[3][i] - s[1][i]).abs() < 1e-6);
    verdict(
        ok,
        format!("after corner {:.2?} after undo {:.2?}", s.get(1), s.get(3)),
    )
}
