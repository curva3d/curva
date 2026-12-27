//! Each answer keeps the option values it was given with (`Context::setting_at`): an option
//! changed after one point does not change that point's record, undo drops the record with its
//! answer, and a command run again starts from the values then, not from an earlier run's records.

use super::*;
use curva_document::Unit;
use std::cell::RefCell;

const FLAG: &str = "Flag";

thread_local! {
    /// What the probe's `make` saw: each answer's `Flag` record, as the command finished.
    static SEEN: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
}

/// Three points, with a `Flag` toggle and `Undo` offered at each: the make records each answer's
/// `Flag` as it stood then.
#[derive(Default)]
struct Probe;

impl Recipe for Probe {
    const NAME: &'static str = "settingsprobe";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(FLAG, false), OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        (0..3)
            .map(|_| StepDef::point("prompt.sphere.centre").offering(&[FLAG, "Undo"]))
            .collect()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let seen = (0..cx.values.len())
            .map(|i| cx.setting_at(i, FLAG).map(str::to_owned))
            .collect();
        SEEN.with(|s| *s.borrow_mut() = seen);
        Ok(Made::default())
    }
}

/// The records the last command's make saw, with `Yes`/`No` for each answer.
fn seen() -> Vec<Option<String>> {
    SEEN.with(|s| s.borrow().clone())
}

fn yes_no(values: &[&str]) -> Vec<Option<String>> {
    values.iter().map(|v| Some((*v).to_owned())).collect()
}

/// Gives each answer in order to a new run of the probe.
fn run(doc: &mut Document, answers: Vec<Answer>) {
    let mut command = RecipeCommand::<Probe>::default();
    command.step(doc, None);
    for answer in answers {
        command.step(doc, Some(answer));
    }
}

#[test]
fn an_option_changed_between_two_points_is_kept_by_each_point_as_it_was() {
    // The first point with Flag No, then Flag is chosen, and the next two points take Yes.
    let mut doc = Document::default();
    run(
        &mut doc,
        vec![
            Answer::Point([0.0; 3]),
            Answer::Option(FLAG),
            Answer::Point([1.0, 0.0, 0.0]),
            Answer::Point([2.0, 0.0, 0.0]),
        ],
    );
    assert_eq!(seen(), yes_no(&["No", "Yes", "Yes"]));
}

#[test]
fn undo_across_a_change_drops_the_undone_point_and_keeps_the_rest_aligned() {
    // Point 1 with Flag Yes is undone; Flag is then chosen back to No, and the two points that
    // follow take No. Had the undone record stayed, the second point's record would be Yes.
    let mut doc = Document::default();
    run(
        &mut doc,
        vec![
            Answer::Point([0.0; 3]),
            Answer::Option(FLAG),
            Answer::Point([1.0, 0.0, 0.0]),
            Answer::Option("Undo"),
            Answer::Option(FLAG),
            Answer::Point([2.0, 0.0, 0.0]),
            Answer::Point([3.0, 0.0, 0.0]),
        ],
    );
    assert_eq!(seen(), yes_no(&["No", "No", "No"]));
}

#[test]
fn a_command_run_again_starts_from_the_values_then_not_from_the_earlier_run() {
    // The first run ends with its first point at No. Flag, remembered as Yes, is what the second
    // run starts from, so its first point is Yes: not the earlier run's record.
    let mut doc = Document::default();
    run(
        &mut doc,
        vec![
            Answer::Point([0.0; 3]),
            Answer::Option(FLAG),
            Answer::Point([1.0, 0.0, 0.0]),
            Answer::Point([2.0, 0.0, 0.0]),
        ],
    );
    assert_eq!(seen(), yes_no(&["No", "Yes", "Yes"]));
    run(
        &mut doc,
        vec![
            Answer::Point([0.0; 3]),
            Answer::Point([1.0, 0.0, 0.0]),
            Answer::Point([2.0, 0.0, 0.0]),
        ],
    );
    assert_eq!(seen(), yes_no(&["Yes", "Yes", "Yes"]));
}

const WIDTH: &str = "Width";

/// Two points, with a distance `Width` and `Undo` offered: the make records each point's width as
/// it stood when the point was given.
#[derive(Default)]
struct Widths;

impl Recipe for Widths {
    const NAME: &'static str = "settingswidths";
    const OPTIONS: &'static [OptionDef] =
        &[OptionDef::distance(WIDTH, 900.0, false), OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        (0..2)
            .map(|_| StepDef::point("prompt.sphere.centre").offering(&[WIDTH, "Undo"]))
            .collect()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let seen = (0..cx.values.len())
            .map(|i| cx.setting_at(i, WIDTH).map(str::to_owned))
            .collect();
        SEEN.with(|s| *s.borrow_mut() = seen);
        Ok(Made::default())
    }
}

#[test]
fn a_width_typed_after_a_point_is_kept_by_each_point_as_it_was_and_undo_drops_its_record() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Widths>::default();
    command.step(&mut doc, None);
    command.step(&mut doc, Some(Answer::Point([0.0; 3])));
    command.step(&mut doc, Some(Answer::Option(WIDTH)));
    command.step(&mut doc, Some(Answer::Number(1200.0)));
    command.step(&mut doc, Some(Answer::Point([1.0, 0.0, 0.0])));
    command.step(&mut doc, Some(Answer::Option("Undo")));
    command.step(&mut doc, Some(Answer::Point([2.0, 0.0, 0.0])));
    assert_eq!(
        seen(),
        vec![Some("900".to_owned()), Some("1200".to_owned())]
    );
}

const RADIUS: &str = "Radius";

thread_local! {
    /// The radius the size probe's `make` read, as its command finished.
    static READ: RefCell<f64> = const { RefCell::new(f64::NAN) };
}

/// One point, with a length option that is remembered as a real size.
#[derive(Default)]
struct SizeProbe;

impl Recipe for SizeProbe {
    const NAME: &'static str = "settingssize";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::size(RADIUS, 1.0, true)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.sphere.centre").offering(&[RADIUS])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        READ.with(|r| *r.borrow_mut() = cx.number(RADIUS));
        Ok(Made::default())
    }
}

/// One point, with a plain length option: its default is one model unit, as Fillet's Radius is.
#[derive(Default)]
struct DistanceProbe;

impl Recipe for DistanceProbe {
    const NAME: &'static str = "settingsdistance";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::distance(RADIUS, 1.0, true)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.sphere.centre").offering(&[RADIUS])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        READ.with(|r| *r.borrow_mut() = cx.number(RADIUS));
        Ok(Made::default())
    }
}

/// Gives `answers` to a new run of the size probe and returns the radius its make read.
fn radius_after(doc: &mut Document, answers: Vec<Answer>) -> f64 {
    radius_after_in::<SizeProbe>(doc, answers)
}

/// Gives `answers` to a new run of the probe `R` and returns the radius its make read.
fn radius_after_in<R: Recipe + Default>(doc: &mut Document, answers: Vec<Answer>) -> f64 {
    let mut command = RecipeCommand::<R>::default();
    command.step(doc, None);
    for answer in answers {
        command.step(doc, Some(answer));
    }
    READ.with(|r| *r.borrow())
}

/// A length option is kept in millimetres, so a length typed in one unit keeps its real size
/// when the unit changes. Hand-worked: 2 m is 2000 mm, 2 ft is 609.6 mm and 2 in is 50.8 mm.
/// Typed in each unit, then read back in millimetres after the change, each gives those numbers.
#[test]
fn a_length_option_keeps_its_real_size_when_the_unit_changes() {
    let cases = [
        (Unit::Metres, 2000.0),
        (Unit::Feet, 609.6),
        (Unit::Inches, 50.8),
        (Unit::Millimetres, 2.0),
    ];
    for (unit, real_mm) in cases {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        let typed = radius_after(
            &mut doc,
            vec![
                Answer::Option(RADIUS),
                Answer::Number(2.0),
                Answer::Point([0.0; 3]),
            ],
        );
        assert!((typed - 2.0).abs() < 1e-9, "{unit:?} typed: {typed}");
        doc.set_unit(Unit::Millimetres, false);
        let read = radius_after(&mut doc, vec![Answer::Point([0.0; 3])]);
        assert!((read - real_mm).abs() < 1e-9, "{unit:?} read: {read}");
    }
}

/// A plain length's default is one model unit until a length is typed: in a metre model it is
/// 1.0, not 1000. A length typed as 2 m is kept as 2000 mm, and reads back as 2000 mm in a
/// millimetre model. Hand-worked: 1 model unit is 1 m, and 2 m is 2000 mm.
#[test]
fn a_plain_length_defaults_to_one_model_unit_and_is_kept_in_millimetres_once_typed() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let default = radius_after_in::<DistanceProbe>(&mut doc, vec![Answer::Point([0.0; 3])]);
    assert!((default - 1.0).abs() < 1e-9, "default in metres: {default}");
    let typed = radius_after_in::<DistanceProbe>(
        &mut doc,
        vec![
            Answer::Option(RADIUS),
            Answer::Number(2.0),
            Answer::Point([0.0; 3]),
        ],
    );
    assert!((typed - 2.0).abs() < 1e-9, "typed in metres: {typed}");
    assert_eq!(doc.remembered("settingsdistance.radius"), Some(2000.0));
    doc.set_unit(Unit::Millimetres, false);
    let read = radius_after_in::<DistanceProbe>(&mut doc, vec![Answer::Point([0.0; 3])]);
    assert!((read - 2000.0).abs() < 1e-9, "read in millimetres: {read}");
}

const SIGNED: &str = "Offset";

thread_local! {
    /// The second number the distances probe's `make` read, as its command finished.
    static SECOND: RefCell<f64> = const { RefCell::new(f64::NAN) };
}

/// One point, with a signed length option, as a wall's Offset is.
#[derive(Default)]
struct SignedProbe;

impl Recipe for SignedProbe {
    const NAME: &'static str = "settingssigned";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::signed_distance(SIGNED, 0.0)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.sphere.centre").offering(&[SIGNED])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        READ.with(|r| *r.borrow_mut() = cx.number(SIGNED));
        Ok(Made::default())
    }
}

/// Two lengths, as Chamfer's Distances: the first is read by `make` and the second is kept too.
#[derive(Default)]
struct DistancesProbe;

impl Recipe for DistancesProbe {
    const NAME: &'static str = "settingsdistances";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::distances(RADIUS, 1.0)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.sphere.centre").offering(&[RADIUS])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        READ.with(|r| *r.borrow_mut() = cx.number(RADIUS));
        SECOND.with(|r| *r.borrow_mut() = cx.second_number(RADIUS));
        Ok(Made::default())
    }
}

/// A point, then a remembered length, as Contour's distance is.
#[derive(Default)]
struct StepProbe;

impl Recipe for StepProbe {
    const NAME: &'static str = "settingsstep";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::point("prompt.sphere.centre"),
            StepDef::number("prompt.contour.distance").remembered_length("Distance", 1.0),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if let Some(value) = cx.values.get(1).and_then(Value::number) {
            READ.with(|r| *r.borrow_mut() = value);
        }
        Ok(Made::default())
    }
}

/// Gives `answers` to a new run of the probe `R` and returns what its make read, as `read`
/// picks it from the thread's values.
fn read_after<R: Recipe + Default>(
    doc: &mut Document,
    answers: Vec<Answer>,
    read: &'static std::thread::LocalKey<RefCell<f64>>,
) -> f64 {
    read.with(|r| *r.borrow_mut() = f64::NAN);
    let mut command = RecipeCommand::<R>::default();
    command.step(doc, None);
    for answer in answers {
        command.step(doc, Some(answer));
    }
    read.with(|r| *r.borrow())
}

/// A signed length is kept in millimetres as a plain length is, so a wall's Offset typed as minus
/// 2 m is kept as minus 2000 mm and reads back as minus 2000 mm in a millimetre model. Its default
/// is 0 in every unit.
#[test]
fn a_signed_length_is_kept_in_millimetres_once_typed() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let default = read_after::<SignedProbe>(&mut doc, vec![Answer::Point([0.0; 3])], &READ);
    assert!(default.abs() < 1e-9, "default: {default}");
    let typed = read_after::<SignedProbe>(
        &mut doc,
        vec![
            Answer::Option(SIGNED),
            Answer::Number(-2.0),
            Answer::Point([0.0; 3]),
        ],
        &READ,
    );
    assert!((typed + 2.0).abs() < 1e-9, "typed: {typed}");
    assert_eq!(doc.remembered("settingssigned.offset"), Some(-2000.0));
    doc.set_unit(Unit::Millimetres, false);
    let read = read_after::<SignedProbe>(&mut doc, vec![Answer::Point([0.0; 3])], &READ);
    assert!((read + 2000.0).abs() < 1e-9, "read in millimetres: {read}");
}

/// Two lengths, typed 2 m and 3 m in a metre model, are kept as 2000 mm and 3000 mm, and read back
/// as 2000 mm and 3000 mm in a millimetre model. Each is kept under its own key.
#[test]
fn both_lengths_of_a_pair_are_kept_in_millimetres() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let answers = vec![
        Answer::Option(RADIUS),
        Answer::Number(2.0),
        Answer::Number(3.0),
        Answer::Point([0.0; 3]),
    ];
    read_after::<DistancesProbe>(&mut doc, answers, &READ);
    assert_eq!(doc.remembered("settingsdistances.radius"), Some(2000.0));
    assert_eq!(
        doc.remembered("settingsdistances.radius.second"),
        Some(3000.0)
    );
    doc.set_unit(Unit::Millimetres, false);
    let first = read_after::<DistancesProbe>(&mut doc, vec![Answer::Point([0.0; 3])], &READ);
    let second = read_after::<DistancesProbe>(&mut doc, vec![Answer::Point([0.0; 3])], &SECOND);
    assert!((first - 2000.0).abs() < 1e-9, "first: {first}");
    assert!((second - 3000.0).abs() < 1e-9, "second: {second}");
}

/// A remembered length step is kept in millimetres too: typed 2 m in a metre model, it is 2000 mm,
/// and Enter gives 2000 mm back as 2 m in a metre model, or 2000 mm in a millimetre model.
#[test]
fn a_remembered_length_step_is_kept_in_millimetres() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let default = read_after::<StepProbe>(
        &mut doc,
        vec![Answer::Point([0.0; 3]), Answer::Empty],
        &READ,
    );
    assert!((default - 1.0).abs() < 1e-9, "default in metres: {default}");
    let typed = read_after::<StepProbe>(
        &mut doc,
        vec![Answer::Point([0.0; 3]), Answer::Number(2.0)],
        &READ,
    );
    assert!((typed - 2.0).abs() < 1e-9, "typed in metres: {typed}");
    assert_eq!(doc.remembered("settingsstep.distance"), Some(2000.0));
    doc.set_unit(Unit::Millimetres, false);
    let read = read_after::<StepProbe>(
        &mut doc,
        vec![Answer::Point([0.0; 3]), Answer::Empty],
        &READ,
    );
    assert!((read - 2000.0).abs() < 1e-9, "read in millimetres: {read}");
}
