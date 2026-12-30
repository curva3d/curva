//! Layouts renamed from the keyboard and by a slow second click, a name refused, their order, and
//! the project's details in Settings.

use super::*;

fn row(name: &'static str) -> Spot {
    Spot::Noted("layout", name, 0.0, 0.0)
}

/// Longer than the pause that tells a slow second click from a double-click.
const PAUSE: Step = Step::Do("a pause", |_, _, _| {
    std::thread::sleep(std::time::Duration::from_millis(400));
    Ok("400 ms".to_owned())
});

const F2: Step = Step::Do("press F2", |_, _, run| {
    run.key(egui::Key::F2);
    Ok("F2".to_owned())
});

pub(super) fn layout_names() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Do("sheets A, AB and C, and their panel", three_sheets),
        Step::Wait(SETTLE),
    ];
    steps.extend(names());
    steps.extend(project());
    steps
}

fn names() -> Vec<Step> {
    vec![
        Step::Click(row("2"), false),
        F2,
        Step::Wait(SETTLE),
        Step::Type("1"),
        Step::Picture("renaming.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("N1 F2 renames the picked sheet", |c, _, _| {
            order(c, "A, AB, C1")
        }),
        Step::Click(row("0"), false),
        F2,
        Step::Wait(SETTLE),
        Step::Type("B"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Picture("refused.png"),
        Step::Check("N2 a used name is refused, and said", |c, _, _| {
            let said = c.text.render(&Message::new("ui.layouts.name_used"));
            let lines = c.processor.log();
            let told = lines.iter().any(|line| line.contains(&said));
            order(c, "A, AB, C1").and_then(|names| verdict(told, names))
        }),
        Step::Type("2"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("N3 it stayed to be changed", |c, _, _| {
            order(c, "AB2, AB, C1")
        }),
        F2,
        Step::Wait(SETTLE),
        Step::Type("x"),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Check("N4 Escape leaves the name", |c, _, _| {
            order(c, "AB2, AB, C1")
        }),
        Step::Click(row("1"), false),
        PAUSE,
        Step::Click(row("1"), false),
        PAUSE,
        Step::Wait(SETTLE),
        Step::Type("3"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("N5 a slow second click renames", |c, _, _| {
            order(c, "AB2, AB3, C1")
        }),
        Step::RightClick(row("2")),
        Step::Wait(SETTLE),
        Step::Picture("menu.png"),
        Step::Escape,
        Step::Wait(SETTLE),
    ]
}

/// Scrolls the General page down to the Project group. The page is taller than the Settings
/// dialog in a 680-high window, so the group sits below its lower edge until it is scrolled to.
/// The pointer rests on a row of the first group, which is always in view, and the wheel turns
/// down three notches.
const SCROLL_TO_PROJECT: Step =
    Step::Do("scroll Settings down to the Project group", |c, ui, run| {
        let at = c
            .resolve(ui.ctx(), Spot::Noted("setting", "Appearance", 0.0, 0.0))
            .ok_or("the Settings page is not on screen")?;
        run.timed.push((0, egui::Event::PointerMoved(at)));
        for frame in 1..=3u32 {
            run.timed.push((frame, wheel(0.0, -100.0)));
        }
        Ok(format!("wheeled down at {at:?}"))
    });

fn wheel(dx: f32, dy: f32) -> egui::Event {
    egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(dx, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    }
}

/// A detail typed in Settings goes into the model's file, and one undo takes it back.
fn project() -> Vec<Step> {
    vec![
        Step::Do("open Settings in a high window", |c, ui, _| {
            let size = egui::vec2(1280.0, 1000.0);
            let size = egui::ViewportCommand::InnerSize(size);
            ui.ctx().send_viewport_cmd(size);
            c.layout = c.layout.without(layout::Piece::Layouts);
            c.open_piece(layout::Piece::Settings);
            Ok("General".to_owned())
        }),
        Step::Wait(SETTLE),
        SCROLL_TO_PROJECT,
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("project", "Project", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Type("Harbour Library"),
        Step::Wait(SETTLE),
        Step::Picture("project.png"),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Check("N6 the project's name is in the model", |c, _, _| {
            project_is(c, Some("Harbour Library"))
        }),
        Step::Do("undo", |c, _, _| Ok(format!("undone {}", c.doc.undo()))),
        Step::Check("N7 one undo takes it back", |c, _, _| project_is(c, None)),
    ]
}

fn three_sheets(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let paper = || curva_document::layouts::paper_size("A3").ok_or("no A3");
    for name in ["A", "AB", "C"] {
        c.doc.add_layout(name.to_owned(), paper()?, true);
    }
    c.open_piece(layout::Piece::Layouts);
    order(c, "A, AB, C")
}

fn order(c: &Curva, wanted: &str) -> Result<String, String> {
    let names = c.doc.layouts().iter().map(|sheet| sheet.name.as_str());
    let names: Vec<&str> = names.collect();
    verdict(names.join(", ") == wanted, names.join(", "))
}

fn project_is(c: &Curva, wanted: Option<&str>) -> Result<String, String> {
    let held = c.doc.state().document_text.get("Project");
    verdict(held.map(String::as_str) == wanted, format!("{held:?}"))
}
