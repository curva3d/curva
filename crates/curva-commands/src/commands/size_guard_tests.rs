//! The size guard: objects drawn by typed commands must have the size they were typed at, in
//! metres, in a millimetre, metre, feet and inch model. Each kind has a helper in [`size_m`] that
//! reads its real size back as metres; a kind with no helper makes the test fail, with a message
//! that says what to add.
//!
//! Covered: box, wall, slab, door, window and dimension, all on main. Not covered, because main
//! does not have them: beam, stair, column, room and schedule. Those are added here when they land.

use super::run;
use curva_document::annotation::Annotation;
use curva_document::{Document, Shape, Unit};

/// How near a size must be to the typed one, in metres (a micrometre).
const NEAR_M: f64 = 1e-6;

/// The typed number for a length of `metres`, in the model's `unit`, as a person would type it.
fn typed(metres: f64, unit: Unit) -> String {
    format!("{}", metres * 1000.0 / unit.millimetres())
}

/// A point typed in the model's unit: `x` and `y` in metres, `z` zero.
fn corner(x: f64, y: f64, unit: Unit) -> String {
    format!("{},{},0", typed(x, unit), typed(y, unit))
}

/// One case: the kind of the object drawn last, the typed commands that draw it, and the sizes in
/// metres that its real size must include.
struct Case {
    kind: &'static str,
    commands: fn(Unit) -> Vec<String>,
    sizes: &'static [f64],
}

/// Walls are 3 m high in these cases; their thickness is the type's own, so it is not checked.
fn box_commands(unit: Unit) -> Vec<String> {
    vec![
        "box".into(),
        "0,0,0".into(),
        corner(4.0, 2.0, unit),
        typed(3.0, unit),
    ]
}

fn wall_commands(unit: Unit) -> Vec<String> {
    vec![
        "wall".into(),
        "Height".into(),
        typed(3.0, unit),
        "0,0".into(),
        corner(4.0, 0.0, unit),
        String::new(),
    ]
}

fn slab_commands(unit: Unit) -> Vec<String> {
    vec![
        "slab".into(),
        "0,0".into(),
        corner(6.0, 0.0, unit),
        corner(6.0, 4.0, unit),
        corner(0.0, 4.0, unit),
        String::new(),
    ]
}

/// A 5 m wall first, then a door of 1 m by 2.2 m two metres along it and 0.3 m off it.
fn door_commands(unit: Unit) -> Vec<String> {
    vec![
        "wall".into(),
        "Height".into(),
        typed(3.0, unit),
        "0,0".into(),
        corner(5.0, 0.0, unit),
        String::new(),
        "door".into(),
        "Width".into(),
        typed(1.0, unit),
        "Height".into(),
        typed(2.2, unit),
        corner(2.0, 0.3, unit),
    ]
}

/// A 5 m wall first, then a window of 1 m by 1.2 m, two metres along it and 0.3 m off it.
fn window_commands(unit: Unit) -> Vec<String> {
    vec![
        "wall".into(),
        "Height".into(),
        typed(3.0, unit),
        "0,0".into(),
        corner(5.0, 0.0, unit),
        String::new(),
        "window".into(),
        "Width".into(),
        typed(1.0, unit),
        "Height".into(),
        typed(1.2, unit),
        corner(2.0, 0.3, unit),
    ]
}

/// A horizontal dimension from 0,0 to 4 m, its line 1 m off.
fn dimension_commands(unit: Unit) -> Vec<String> {
    vec![
        "Dim".into(),
        "0,0".into(),
        corner(4.0, 0.0, unit),
        corner(2.0, 1.0, unit),
    ]
}

const CASES: &[Case] = &[
    Case {
        kind: "box",
        commands: box_commands,
        sizes: &[4.0, 2.0, 3.0],
    },
    Case {
        kind: "wall",
        commands: wall_commands,
        sizes: &[4.0, 3.0],
    },
    Case {
        kind: "slab",
        commands: slab_commands,
        sizes: &[6.0, 4.0],
    },
    Case {
        kind: "door",
        commands: door_commands,
        sizes: &[1.0, 2.2],
    },
    Case {
        kind: "window",
        commands: window_commands,
        sizes: &[1.0, 1.2],
    },
    Case {
        kind: "dimension",
        commands: dimension_commands,
        sizes: &[4.0],
    },
];

/// The real size of the object `id` of `kind`, in metres: a body's three extents, or a
/// dimension's measured length. A kind with no helper here fails the test.
fn size_m(doc: &Document, id: u64, kind: &str, unit: Unit) -> Vec<f64> {
    let metres = unit.millimetres() / 1000.0;
    let object = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .expect("the object drawn last");
    match kind {
        "box" | "wall" | "slab" | "door" | "window" => {
            let body = object
                .shape
                .body()
                .unwrap_or_else(|| panic!("a {kind} is not a solid body"));
            let (low, high) = body.bounds().expect("a body has bounds");
            (0..3).map(|i| (high[i] - low[i]) * metres).collect()
        }
        "dimension" => match &object.shape {
            Shape::Annotation(Annotation::Dimension(d)) => vec![d.value() * metres],
            _ => panic!("a dimension is not a dimension annotation"),
        },
        other => panic!(
            "no size helper for the kind `{other}`: add one to size_m in size_guard_tests.rs, \
             and a case to CASES"
        ),
    }
}

/// Runs one case in `unit` and checks that every expected size is in the object's real size.
fn check(case: &Case, unit: Unit) {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    let commands = (case.commands)(unit);
    let words: Vec<&str> = commands.iter().map(String::as_str).collect();
    run(&mut doc, &words);
    let id = doc
        .state()
        .objects
        .last()
        .unwrap_or_else(|| panic!("{} drew nothing in {unit:?}", case.kind))
        .id;
    let sizes = size_m(&doc, id, case.kind, unit);
    for want in case.sizes {
        assert!(
            sizes.iter().any(|s| (s - want).abs() < NEAR_M),
            "{} in {unit:?}: {want} m is not among its sizes {sizes:?}",
            case.kind
        );
    }
}

/// Hand-worked, in metres: a box 4 × 2 × 3 m, a wall 4 m long and 3 m high (its thickness is the
/// type's own), a slab 6 × 4 m, a door 1 m wide and 2.2 m high, a window 1 m wide and 1.2 m high,
/// and a dimension of 4 m. Each is typed in millimetres, metres, feet and inches (the typed number
/// is the same length in the model's unit), and must be found at its size in metres.
#[test]
fn drawn_objects_have_their_typed_size_in_every_unit() {
    for unit in Unit::ALL {
        for case in CASES {
            check(case, unit);
        }
    }
}
