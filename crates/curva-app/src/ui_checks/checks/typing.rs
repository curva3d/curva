//! The typing checks: command lines typed at the command bar, their options and prompts, and Escape.

use super::*;

// ---- Check 3: typing after a viewport click ----

/// Click in empty space of a viewport, then type a command name without clicking the command line.
/// The keys must reach the command line; Enter must then run the command.
pub(super) fn typing() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Click(Spot::Pane(VIEW, 0.50, 0.50), false),
        Step::Wait(4),
        Step::Type("Box"),
        Step::Check(
            "3a typed after a viewport click: the command line reads Box",
            command_line_reads_box,
        ),
        Step::Enter,
        Step::Check("3b Enter runs Box", box_is_running),
        Step::Picture("typing-box-running.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

pub(super) fn command_line_reads_box(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    verdict(
        c.typed == "Box",
        format!("command line reads {:?}", c.typed),
    )
}

pub(super) fn box_is_running(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let running = c.processor.is_running();
    let prompt = c.processor.prompt();
    verdict(
        running && c.typed.is_empty(),
        format!(
            "running {running}; prompt {prompt:?}; command line {:?}",
            c.typed
        ),
    )
}

// ---- Check 2: options, by clicking the label and by typing it, as separate checks ----

/// Circle's 2Point option, clicked and typed; then Rectangle's Center option, clicked and typed.
pub(super) fn options_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Circle"),
        Step::Wait(3),
        Step::Check("2a the Circle prompt lists 2Point", prompt_lists_2point),
        Step::Escape,
        Step::Wait(3),
        Step::Command("Circle"),
        Step::Wait(3),
        Step::Picture("options-circle-chips.png"),
        Step::Click(Spot::Option("2Point"), false),
        Step::Picture("options-circle-clicked.png"),
        Step::Check(
            "2b clicking 2Point moves on to the diameter",
            moved_to_diameter,
        ),
        Step::Escape,
        Step::Wait(3),
        Step::Command("Circle"),
        Step::Wait(3),
        Step::Type("2Point"),
        Step::Enter,
        Step::Wait(3),
        Step::Check(
            "2c typing 2Point moves on to the diameter",
            moved_to_diameter,
        ),
        Step::Do("note the object count", note_count),
        Step::Type("0,0"),
        Step::Enter,
        Step::Type("2000,0"),
        Step::Enter,
        Step::Wait(4),
        Step::Check(
            "2d the typed diameter makes the circle: bounds 0 to 2000, -1000 to 1000",
            circle_on_typed_diameter,
        ),
        Step::Escape,
        Step::Wait(3),
        Step::Command("Rectangle"),
        Step::Wait(3),
        Step::Do("note the Rectangle prompt", note_prompt),
        Step::Click(Spot::Option("Center"), false),
        Step::Check("2e clicking Center moves the Rectangle on", prompt_changed),
        Step::Escape,
        Step::Wait(3),
        Step::Command("Rectangle"),
        Step::Wait(3),
        Step::Do("note the Rectangle prompt", note_prompt),
        Step::Type("Center"),
        Step::Enter,
        Step::Wait(3),
        Step::Check("2f typing Center moves the Rectangle on", prompt_changed),
        Step::Escape,
        Step::Wait(3),
    ]
}

pub(super) fn prompt_lists_2point(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let prompt = c.processor.prompt().unwrap_or_default();
    verdict(prompt.contains("2Point"), format!("prompt {prompt:?}"))
}

pub(super) fn moved_to_diameter(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let question = c.processor.question().unwrap_or_default();
    verdict(
        question.to_lowercase().contains("diameter"),
        format!("question {question:?}"),
    )
}

pub(super) fn note_prompt(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    run.text = c.processor.prompt().unwrap_or_default();
    Ok(format!("prompt {:?}", run.text))
}

pub(super) fn prompt_changed(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let prompt = c.processor.prompt().unwrap_or_default();
    verdict(
        prompt != run.text,
        format!("prompt {prompt:?}, was {:?}", run.text),
    )
}

pub(super) fn note_count(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    run.count = c.doc.state().objects.len();
    Ok(format!("{} objects", run.count))
}

pub(super) fn circle_on_typed_diameter(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let bounds = c
        .doc
        .state()
        .objects
        .last()
        .and_then(|object| object.shape.bounds());
    let fits = bounds.is_some_and(|(low, high)| {
        near(low, [0.0, -1000.0, 0.0]) && near(high, [2000.0, 1000.0, 0.0])
    });
    verdict(
        objects == run.count + 1 && fits,
        format!(
            "objects {objects} (was {}); bounds {bounds:?}, expected 0 to 2000 by -1000 to 1000",
            run.count
        ),
    )
}

// ---- Check 5: Escape ----

/// Copy one copy, then Escape keeps the copy; then with nothing running Escape clears the selection.
pub(super) fn escape() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a line and select it", add_line),
        Step::Do("note the object count", note_count),
        Step::Wait(3),
        Step::Command("Copy"),
        Step::Wait(3),
        Step::Click(Spot::Pane(VIEW, 0.35, 0.50), false),
        Step::Click(Spot::Pane(VIEW, 0.65, 0.50), false),
        Step::Wait(6),
        Step::Check("5a Copy with one copy: one more object", one_more_object),
        Step::Escape,
        Step::Wait(3),
        Step::Check(
            "5b Escape: the copy stays and nothing is running",
            copy_kept,
        ),
        Step::Do("select the line only", select_line),
        Step::Wait(3),
        Step::Escape,
        Step::Wait(3),
        Step::Check(
            "5c Escape with nothing running: the selection is empty",
            selection_empty,
        ),
    ]
}

pub(super) fn add_line(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let line = Curve::line([0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]).map_err(debug_text)?;
    let id = c.doc.add(line);
    c.doc.select(&[id]);
    run.ids = vec![id];
    Ok(format!("line {id} added and selected"))
}

pub(super) fn one_more_object(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    verdict(
        objects == run.count + 1,
        format!("objects {objects}, was {}", run.count),
    )
}

pub(super) fn copy_kept(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let running = c.processor.is_running();
    verdict(
        objects == run.count + 1 && !running,
        format!("objects {objects}, was {}; running {running}", run.count),
    )
}

pub(super) fn select_line(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    c.doc.select(&run.ids);
    Ok(format!("selection {:?}", c.doc.selection()))
}

pub(super) fn selection_empty(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let selection = c.doc.selection();
    verdict(selection.is_empty(), format!("selection {selection:?}"))
}

// ---- Type-ahead: keys typed with no pause between answers (#810) ----

/// Types `line`, then two points and the Enter that ends the line, one key after another with no
/// wait in between, as a fast typist does. Rhino buffers every key; Curva must not drop one.
pub(super) fn typeahead() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("T1 type the line's answers with no pause", type_ahead_line),
        Step::Wait(40),
        Step::Check("T2 the line is made from both points", one_line_was_made),
    ]
}

/// The keys, one per frame, pressed the way a fast typist does: each Enter is followed at once by
/// the next answer.
fn type_ahead_line(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let keys: [&str; 4] = ["line", "0,0,0", "5,0,0", ""];
    let mut frame = 0_u32;
    for (i, text) in keys.iter().enumerate() {
        if !text.is_empty() {
            run.timed
                .push((frame, egui::Event::Text((*text).to_owned())));
        }
        frame += 1;
        run.timed.push((frame, enter_press(true)));
        frame += 1;
        run.timed.push((frame, enter_press(false)));
        let _ = i;
    }
    Ok("queued line, 0,0,0, 5,0,0 and three Enters".to_owned())
}

fn enter_press(pressed: bool) -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: Some(egui::Key::Enter),
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn one_line_was_made(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let n = c.doc.state().objects.len();
    verdict(
        n == 1,
        format!(
            "{n} objects; command line {:?}, prompt {:?}",
            c.typed,
            c.processor.prompt()
        ),
    )
}

/// All of them in one frame, as they arrive while a large model redraws, after an Escape.
pub(super) fn typeahead_at_once() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("T4 Escape and the line's answers in one frame", at_once),
        Step::Wait(40),
        Step::Check("T5 the line is made from both points", one_line_was_made),
    ]
}

fn at_once(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let mut escape = enter_press(true);
    if let egui::Event::Key { key, .. } = &mut escape {
        *key = egui::Key::Escape;
    }
    run.timed.push((0, escape));
    for answer in ["line", "0,0,0", "5,0,0", ""] {
        if !answer.is_empty() {
            run.timed.push((0, egui::Event::Text(answer.to_owned())));
        }
        run.timed.push((0, enter_press(true)));
        run.timed.push((0, enter_press(false)));
    }
    Ok("queued Escape, line, 0,0,0, 5,0,0 and three Enters".to_owned())
}

/// The same answers as `typeahead`, each given after a pause: the control for it.
pub(super) fn typeahead_paused() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Type("line"),
        Step::Enter,
        Step::Wait(4),
        Step::Type("0,0,0"),
        Step::Enter,
        Step::Wait(4),
        Step::Type("5,0,0"),
        Step::Enter,
        Step::Wait(4),
        Step::Enter,
        Step::Wait(30),
        Step::Check("T3 with pauses the line is made", one_line_was_made),
    ]
}
