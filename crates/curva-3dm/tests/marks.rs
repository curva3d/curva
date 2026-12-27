//! Level and slope marks through `.3dm` files: each goes out as its point with its record as user
//! text, and comes back as its mark, in place, once.

use curva_document::annotation::{Annotation, LevelMark, SlopeMark, SlopeUnit};
use curva_document::{Linetype, Object, PrintWidth, Shape, State, Unit};

fn object(id: u64, shape: Shape) -> Object {
    Object {
        space: None,
        id,
        shape,
        layer: 0,
        hidden: false,
        name: String::new(),
        recipe: None,
        print_width: PrintWidth::ByLayer,
        locked: false,
        group: None,
        live: None,
        input_of: None,
        colour: None,
        linetype: Linetype::ByLayer,
        user_text: Default::default(),
        section: None,
        ties: Vec::new(),
    }
}

fn round_trip(state: &State) -> State {
    let (model, report) = curva_3dm::export::export(state, None);
    assert!(report.skipped.is_empty(), "{}", report.summary());
    let bytes = curva_3dm::write::write(&model);
    let back = curva_3dm::read::read(&bytes).unwrap();
    let (doc, report) = curva_3dm::import::open(&back);
    assert!(report.skipped.is_empty(), "{}", report.summary());
    doc.state().clone()
}

/// A level mark at `height` on the point (1, 2, height), with its shelf along x.
fn level_at(height: f64) -> LevelMark {
    LevelMark {
        point: [1.0, 2.0, height],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
    }
}

fn level_of(state: &State, index: usize) -> LevelMark {
    match &state.objects[index].shape {
        Shape::Annotation(Annotation::Level(level)) => level.clone(),
        other => panic!("not a level mark: {other:?}"),
    }
}

#[test]
fn a_level_at_3000_mm_comes_back_at_3000_mm_once() {
    let mut state = State::default();
    state.unit = Unit::Millimetres;
    let mark = level_at(3000.0);
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Level(mark.clone()))).into());
    state.next_id = 1;
    let back = round_trip(&state);
    // One object, a level mark, at 3000 mm: no point left over beside it.
    assert_eq!(back.objects.len(), 1);
    let level = level_of(&back, 0);
    assert_eq!(level.point, [1.0, 2.0, 3000.0]);
    assert_eq!(level.height(), 3000.0);
    assert_eq!((level.x, level.y), (mark.x, mark.y));
    assert!(!back.objects[0].user_text.contains_key("curva.levelmark"));
}

#[test]
fn a_level_at_3_m_comes_back_at_3_m_in_a_metre_model() {
    // 3.000 m in a metre model: the height reads 3.0 model units, as it was written.
    let mut state = State::default();
    state.unit = Unit::Metres;
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Level(level_at(3.0)))).into());
    state.next_id = 1;
    let back = round_trip(&state);
    assert_eq!(back.objects.len(), 1);
    assert_eq!(level_of(&back, 0).height(), 3.0);
}

/// The mark's point and its drawn lines and text share one group in the file, so Rhino moves them
/// together; reading the file back gives one mark, with the drawn copy dropped.
#[test]
fn a_level_mark_is_written_with_its_drawn_copy_in_one_group_and_comes_back_once() {
    let mut state = State::default();
    state.unit = Unit::Millimetres;
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Level(level_at(3000.0)))).into());
    state.next_id = 1;
    let (model, _) = curva_3dm::export::export(&state, None);
    assert_eq!(model.groups.len(), 1, "one group for the mark");
    let grouped = model
        .objects
        .iter()
        .filter(|o| o.attributes.groups.contains(&0))
        .count();
    assert!(
        grouped >= 2,
        "the point and its drawn copy share the group, got {grouped}"
    );
    let back = round_trip(&state);
    assert_eq!(back.objects.len(), 1);
    assert_eq!(level_of(&back, 0).height(), 3000.0);
}

#[test]
fn a_slope_mark_comes_back_with_its_direction_unit_and_value_once() {
    let mut state = State::default();
    state.unit = Unit::Millimetres;
    // Falls 1 over a run of 10 towards the west: 10 %, as a direction of length 1.
    let length = 101.0_f64.sqrt();
    let down = [-10.0 / length, 0.0, -1.0 / length];
    let mark = SlopeMark {
        point: [5.0, 0.0, 0.5],
        down,
        unit: SlopeUnit::Percent,
        style: 0,
    };
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Slope(mark.clone()))).into());
    state.next_id = 1;
    let back = round_trip(&state);
    assert_eq!(back.objects.len(), 1);
    let Shape::Annotation(Annotation::Slope(slope)) = &back.objects[0].shape else {
        panic!("not a slope mark");
    };
    assert_eq!(slope.point, mark.point);
    assert_eq!(slope.down, down);
    assert_eq!(slope.unit, SlopeUnit::Percent);
    assert_eq!(slope.text(), "10 %");
}

#[test]
fn a_level_and_a_slope_come_back_as_one_mark_each() {
    let mut state = State::default();
    state.unit = Unit::Millimetres;
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Level(level_at(1500.0)))).into());
    state.objects.push(
        object(
            1,
            Shape::Annotation(Annotation::Slope(SlopeMark {
                point: [0.0, 0.0, 0.0],
                down: [0.0, -1.0, 0.0],
                unit: SlopeUnit::Ratio,
                style: 0,
            })),
        )
        .into(),
    );
    state.next_id = 2;
    let back = round_trip(&state);
    assert_eq!(back.objects.len(), 2);
    assert_eq!(level_of(&back, 0).height(), 1500.0);
    assert!(matches!(
        back.objects[1].shape,
        Shape::Annotation(Annotation::Slope(_))
    ));
}
