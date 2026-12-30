//! `Door` (spec `docs/specs/opo-walls-and-doors.md` §3): move over a wall and the door follows the
//! pointer along it, already cut in, its swing showing; a click places it. A typed number places it
//! that far from the nearer end of the wall under the pointer. Options: `Width` and `Height` (the
//! door's nominal size), `Hinge` (Left, Right) and `Opens` (In: towards the side of the wall the
//! pointer is on; Out: away from it). `Top`, `Frame` and `Glazing` are the library's choices for the
//! head, the frame and the leaf's glass (see `curva_architecture::library_inputs`); a door whose
//! bundled object does not declare them takes no value for them. `Leaf edge` (rebated or flush),
//! `Handle height`, `Backset` and `Plan angle` are the library's leaf edge, handle and plan
//! opening, given in millimetres or degrees and kept only where they differ from the type's.
//!
//! The door belongs to its wall (#988): move the wall and the door goes with it; move the door and
//! it slides along its wall. Other door types wait for a type library (spec §2).

use super::opening::aligned_distance;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{WallPick, door_preview, opening_fits, wall_near};
use curva_architecture::doors::{DOOR_TYPE, DoorSize};
use curva_architecture::kinds;
use curva_architecture::library_inputs;
use curva_architecture::library_versions;
use curva_architecture::walls::{Fault, WallError};
use curva_document::Shape;
use curva_document::named_sizes::SizeKind;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;
use serde_json::json;

/// The message for a door whose preview cannot be made: the person's own words where the failure
/// has a kind, and the failure's English otherwise.
pub(super) fn preview_failure(error: WallError) -> Message {
    preview_failure_as(error, "error.door.no_fit")
}

/// The message for a window whose preview cannot be made: as [`preview_failure`], with the window's
/// own sentence for a window that does not fit.
pub(super) fn window_preview_failure(error: WallError) -> Message {
    preview_failure_as(error, "error.window.no_fit")
}

/// The plain message for a failure of a door or window preview: `no_fit` names the sentence of the
/// command's own kind for an opening that does not fit.
fn preview_failure_as(error: WallError, no_fit: &'static str) -> Message {
    match error.fault() {
        Some(Fault::DoorDoesNotFit) => Message::new(no_fit),
        Some(Fault::NotAWall) => Message::new("error.wall.not_a_wall"),
        Some(Fault::CornersFailed) => Message::new("error.wall.corners_failed"),
        Some(Fault::CornersLeftEmpty) => Message::new("error.wall.corners_empty"),
        // The words of a kernel failure are for the log; the person gets a plain sentence.
        Some(Fault::Geometry) | None => {
            curva_document::log_file::log_line(&format!(
                "A door or window preview failed: {error}"
            ));
            Message::new("error.geometry_plain")
        }
    }
}

/// The kind of door: the single swing, or the library's double, sliding, folding, pocket or garage.
const KIND: &str = "Kind";

const SIZE: &str = "Size";
const OTHER: &str = "Other";
const WIDTH: &str = "Width";
const HEIGHT: &str = "Height";
const HINGE: &str = "Hinge";
const OPENS: &str = "Opens";
/// Where the point sits across the door: its left edge, its centre or its right edge.
const HORIZONTAL: &str = "Horizontal";
/// The shape of the head of the opening (the table's `top_shape`).
const TOP: &str = "Top";
/// The frame (the table's `frame_type`).
const FRAME: &str = "Frame";
/// The glazing of the leaf (the table's `leaf_glazing`).
const GLAZING: &str = "Glazing";
/// The leaf's edge, rebated or flush (the table's `leaf_type`).
const LEAF_EDGE: &str = "Leaf edge";
/// The handle's height above the floor, in millimetres (the table's `handle_height`).
const HANDLE_HEIGHT: &str = "Handle height";
/// The handle's backset from the leaf's edge, in millimetres (the table's `backset`).
const BACKSET: &str = "Backset";
/// The plan opening angle, in degrees (the table's `opening_angle`).
const PLAN_ANGLE: &str = "Plan angle";

/// The door type's own nominal size, in millimetres: a door this size keeps no values of its own.
const TYPE_SIZE: [f64; 2] = [900.0, 2100.0];

/// How far from a wall's drawn line, in millimetres, the pointer still picks it.
const REACH: f64 = 1000.0;

/// The recipe.
#[derive(Default)]
pub struct Door;

impl Recipe for Door {
    const NAME: &'static str = "door";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(KIND, "Single"),
        OptionDef::name(SIZE, OTHER),
        OptionDef::size(WIDTH, TYPE_SIZE[0], false),
        OptionDef::size(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::name(HINGE, "Left"),
        OptionDef::name(OPENS, "In"),
        OptionDef::name(HORIZONTAL, "Centre"),
        OptionDef::name(TOP, "Flat"),
        OptionDef::name(FRAME, "Wrap around"),
        OptionDef::name(GLAZING, "None"),
        OptionDef::name(LEAF_EDGE, "Rebated"),
        OptionDef::size(HANDLE_HEIGHT, 1000.0, false),
        OptionDef::size(BACKSET, 55.0, false),
        OptionDef::number(PLAN_ANGLE, 90.0),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            HINGE => Some(vec!["Left".into(), "Right".into()]),
            HORIZONTAL => Some(vec!["Left".into(), "Centre".into(), "Right".into()]),
            OPENS => Some(vec!["In".into(), "Out".into()]),
            TOP => library_inputs::choice_labels("top_shape"),
            FRAME => library_inputs::choice_labels("frame_type"),
            GLAZING => library_inputs::choice_labels("leaf_glazing"),
            KIND => Some(kinds::offered_labels(kinds::door_kinds())),
            SIZE => Some(size_labels(cx)),
            LEAF_EDGE => library_inputs::choice_labels("leaf_type"),
            _ => None,
        }
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let offered = &[
            KIND,
            SIZE,
            WIDTH,
            HEIGHT,
            HINGE,
            OPENS,
            HORIZONTAL,
            TOP,
            FRAME,
            GLAZING,
            LEAF_EDGE,
            HANDLE_HEIGHT,
            BACKSET,
            PLAN_ANGLE,
        ];
        vec![StepDef::point_or_number("prompt.door.place").offering(offered)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let size = size(cx);
        let Some(host) = host(cx, &size) else {
            return if cx.previewing || cx.values.is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.door.no_wall"))
            };
        };
        if !opening_fits(cx.doc, host.wall, host, &size) {
            // The door is wider than the straight run of wall it stands on: no preview is drawn,
            // and a click says plainly why no door was placed.
            return if cx.previewing {
                Ok(Made::default())
            } else {
                Err(Message::new("error.opening.too_wide"))
            };
        }
        if cx.previewing {
            let add = door_preview(cx.doc, host.wall, host, size).map_err(preview_failure)?;
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let opo_type = size.opo_type.as_deref().unwrap_or(DOOR_TYPE);
        let mut door = OpoObject::new(opo_type).hosted(host);
        door.values = size.values();
        Ok(Made {
            add: vec![Shape::Opo(door)],
            message: Some(Message::new("done.door")),
            ..Made::default()
        })
    }
}

/// The choices the options make, as the library's inputs name them.
fn picks(cx: &Context<'_>) -> Vec<(&'static str, String)> {
    vec![
        ("top_shape", library_inputs::value_of_label(&cx.name(TOP))),
        (
            "frame_type",
            library_inputs::value_of_label(&cx.name(FRAME)),
        ),
        (
            "leaf_glazing",
            library_inputs::value_of_label(&cx.name(GLAZING)),
        ),
        (
            "leaf_type",
            library_inputs::value_of_label(&cx.name(LEAF_EDGE)),
        ),
    ]
}

/// The object type of the Kind option; single swing when it names no kind offered.
fn kind_type(cx: &Context<'_>) -> &'static str {
    kinds::type_of_label(kinds::door_kinds(), &cx.name(KIND)).unwrap_or(DOOR_TYPE)
}

/// The named sizes of doors, for the Size option's list, with Other last.
fn size_labels(cx: &Context<'_>) -> Vec<String> {
    let mut labels: Vec<String> = cx
        .doc
        .named_sizes(SizeKind::Door)
        .iter()
        .map(|size| size.name.clone())
        .collect();
    labels.push(OTHER.into());
    labels
}

/// The width and height, in millimetres, of the named size the Size option picks; `None` for Other
/// or a name that is no longer in the list.
fn named_size(cx: &Context<'_>) -> Option<(f64, f64)> {
    let name = cx.name(SIZE);
    if name == OTHER {
        return None;
    }
    cx.doc
        .named_sizes(SizeKind::Door)
        .into_iter()
        .find(|size| size.name == name)
        .map(|size| (size.width * 1000.0, size.height * 1000.0))
}

/// What the options make of the object besides its size: its choices, and its handle, backset and
/// plan angle in the library's units (metres and degrees), each kept only where it differs from
/// the type's.
fn door_choices(cx: &Context<'_>, opo_type: &str) -> serde_json::Map<String, serde_json::Value> {
    let mm_per_unit = cx.doc.state().unit.millimetres();
    let metres = |option: &str| cx.number(option) * mm_per_unit / 1000.0;
    let mut choices = library_inputs::picked_values(opo_type, &picks(cx));
    choices.extend(library_inputs::set_values(
        opo_type,
        &[
            ("handle_height", json!(metres(HANDLE_HEIGHT))),
            ("backset", json!(metres(BACKSET))),
            ("opening_angle", json!(cx.number(PLAN_ANGLE))),
        ],
    ));
    choices
}

/// The size the options ask for, in millimetres: a named size when the Size option picks one,
/// else the Width and Height typed; only what differs from the type's.
fn size(cx: &Context<'_>) -> DoorSize {
    let unit = cx.doc.state().unit.millimetres();
    let (width_mm, height_mm) =
        named_size(cx).unwrap_or((cx.number(WIDTH) * unit, cx.number(HEIGHT) * unit));
    let own = |mm: f64, of_type: f64| ((mm - of_type).abs() > 1e-6).then_some(mm);
    let opo_type = kind_type(cx);
    DoorSize {
        width: own(width_mm, TYPE_SIZE[0]),
        height: own(height_mm, TYPE_SIZE[1]),
        // A door of another kind is that kind's own object.
        opo_type: (opo_type != DOOR_TYPE).then(|| opo_type.to_owned()),
        // A new door is the newest version, with the choices the options make.
        choices: door_choices(cx, opo_type),
        version: Some(library_versions::CURRENT.to_owned()),
        ..DoorSize::default()
    }
}

/// Where the answer, or the pointer, puts the door: the wall nearest, how far along it, and
/// which way it hinges and opens.
fn host(cx: &Context<'_>, size: &DoorSize) -> Option<Host> {
    let unit = cx.doc.state().unit.millimetres();
    let reach = REACH / unit;
    let (at, typed) = match cx.values.first() {
        Some(Value::Point(p)) => (*p, None),
        Some(Value::Number(n)) => (cx.cursor()?, Some(*n)),
        _ => (cx.cursor()?, None),
    };
    let pick = wall_near(cx.doc, at, reach)?;
    let length = wall_length(cx, pick.wall)?;
    let distance = match typed {
        // From the nearer end, as in Archicad and Revit.
        Some(n) if pick.distance <= length / 2.0 => n,
        Some(n) => length - n,
        None => pick.distance,
    };
    // Aligned first, so that the clamp below still keeps it whole in the wall.
    let width = size.width.unwrap_or(TYPE_SIZE[0]) / unit;
    let distance = aligned_distance(distance, &cx.name(HORIZONTAL), width);
    // Half its width from either end, so it stays whole in the wall.
    let half = size.width.unwrap_or(TYPE_SIZE[0]) / 2.0 + 50.0;
    let margin = (half / unit).min(length / 2.0);
    Some(Host {
        hinge_flipped: cx.name(HINGE).eq_ignore_ascii_case("Right"),
        swing_flipped: swing_flipped(&pick, cx.name(OPENS).eq_ignore_ascii_case("In")),
        ..Host::new(pick.wall, distance.clamp(margin, length - margin))
    })
}

/// A door not flipped opens to the left of its wall's path: opening in, towards the pointer, is
/// flipped when the pointer is on the right; opening out, the other way.
fn swing_flipped(pick: &WallPick, opens_in: bool) -> bool {
    pick.left != opens_in
}

/// The length of a wall's path in plan.
fn wall_length(cx: &Context<'_>, wall: u64) -> Option<f64> {
    let path: &Vec<Point> = cx.doc.opo_object(wall)?.inputs.get(PATH)?;
    Some(
        path.windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum(),
    )
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::Host;

    /// A document with one wall along x, 5000 long, drawn with the Wall command.
    fn with_wall() -> Document {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        doc
    }

    /// The number and unit in a prompt's `<...>` value, such as 0.9 m.
    fn shown(question: &str) -> (f64, String) {
        let inner = question
            .split('<')
            .nth(1)
            .unwrap_or("")
            .split('>')
            .next()
            .unwrap_or("");
        let mut parts = inner.split_whitespace();
        let number = parts
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or(f64::NAN);
        (number, parts.next().unwrap_or("").to_owned())
    }

    /// The prompt for one option of the command, after `first` is typed, in `unit`.
    fn prompt_in(first: &str, option: &str, unit: curva_document::Unit) -> String {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, first);
        processor.submit(&mut doc, option);
        processor.question().unwrap_or_default()
    }

    /// The same real size in both units: the default of each option shows as the metre model's
    /// number times a thousand, in millimetres.
    fn same_real_size(first: &str, option: &str) {
        let mm = shown(&prompt_in(first, option, curva_document::Unit::Millimetres));
        let m = shown(&prompt_in(first, option, curva_document::Unit::Metres));
        assert_eq!(mm.1, "mm", "{first} {option}");
        assert_eq!(m.1, "m", "{first} {option}");
        assert!(
            (mm.0 - m.0 * 1000.0).abs() < 1e-9,
            "{first} {option}: {mm:?} {m:?}"
        );
    }

    #[test]
    fn a_door_default_is_the_same_real_size_in_a_metre_model() {
        same_real_size("door", "width");
        same_real_size("door", "height");
    }

    fn door_host(doc: &Document) -> Host {
        doc.state()
            .objects
            .iter()
            .find_map(|o| doc.opo_object(o.id).and_then(|x| x.host))
            .expect("a door in a wall")
    }

    #[test]
    fn a_click_by_a_wall_puts_a_door_in_it() {
        let mut doc = with_wall();
        let processor = run(&mut doc, &["door", "2000,300"]);
        assert!(!processor.is_running());
        let host = door_host(&doc);
        assert_eq!(host.distance, 2000.0);
        // Opening in, towards the click, which is to the left of the wall: not flipped.
        assert!(!host.swing_flipped && !host.hinge_flipped);
        // The door is built, standing in its wall.
        let door = doc.state().objects.last().unwrap().id;
        assert!(doc.opo_object(door).unwrap().built.is_some());
    }

    #[test]
    fn hinge_and_opens_flip_the_door() {
        let mut doc = with_wall();
        run(
            &mut doc,
            &["door", "hinge", "right", "opens", "out", "2000,300"],
        );
        let host = door_host(&doc);
        assert!(host.hinge_flipped && host.swing_flipped);
    }

    #[test]
    fn a_door_aligned_left_or_right_starts_or_ends_at_its_point() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "horizontal", "left", "2000,300"]);
        assert_eq!(door_host(&doc).distance, 2450.0);
        let mut doc = with_wall();
        run(&mut doc, &["door", "horizontal", "right", "2000,300"]);
        assert_eq!(door_host(&doc).distance, 1550.0);
    }

    #[test]
    fn a_door_keeps_whole_inside_its_wall() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "4900,-200"]);
        let host = door_host(&doc);
        assert_eq!(host.distance, 4500.0);
        // Below the wall, opening in, towards the click: flipped.
        assert!(host.swing_flipped);
    }

    #[test]
    fn away_from_walls_nothing_is_placed() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "2000,3000"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn a_kind_double_places_a_double_swing_door() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "kind", "double", "2000,300"]);
        let door = doc.state().objects.last().unwrap().id;
        assert_eq!(doc.opo_object(door).unwrap().opo_type, "door-double-swing");
    }

    #[test]
    fn the_preview_shows_the_door_cut_into_the_wall() {
        let mut doc = with_wall();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "door");
        let shown = processor.preview(&doc, Some([2000.0, 300.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert_eq!(
            doc.state().objects.len(),
            1,
            "the preview changed the model"
        );
    }

    #[test]
    fn width_and_height_are_kept_with_the_door_and_keep_it_in_the_wall() {
        let mut doc = with_wall();
        run(
            &mut doc,
            &["door", "width", "1200", "height", "2400", "4900,300"],
        );
        let door = doc.state().objects.last().unwrap().id;
        let object = doc.opo_object(door).unwrap();
        assert_eq!(object.values["nominal_width"], 1.2);
        assert_eq!(object.values["nominal_height"], 2.4);
        // Half its width and a little from the end.
        assert_eq!(object.host.unwrap().distance, 4350.0);
    }

    #[test]
    // Its name stays as it was: a new door keeps only its library version, not no values.
    fn a_door_of_the_type_size_keeps_no_values_of_its_own() {
        use curva_architecture::library_versions::{CURRENT, VERSION_KEY};
        let mut doc = with_wall();
        run(&mut doc, &["door", "2000,300"]);
        let door = doc.state().objects.last().unwrap().id;
        let values = &doc.opo_object(door).unwrap().values;
        // No size is kept: the newest object takes its size from its type, and the only value
        // the door keeps is the version it was built with.
        assert_eq!(values.len(), 1, "{values:?}");
        assert_eq!(values[VERSION_KEY], CURRENT);
    }

    #[test]
    fn a_door_wider_than_its_wall_is_refused_in_plain_words() {
        let mut doc = with_wall();
        let processor = run(&mut doc, &["door", "width", "6000", "2500,300"]);
        assert!(!processor.is_running());
        assert_eq!(
            doc.state().objects.len(),
            1,
            "the wall stands and no door was added"
        );
        assert!(
            processor
                .log()
                .iter()
                .any(|line| line.contains("wider than its wall")),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn the_preview_draws_no_door_wider_than_its_wall() {
        let mut doc = with_wall();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "door");
        processor.submit(&mut doc, "width");
        processor.submit(&mut doc, "6000");
        assert!(
            processor
                .preview_bodies(&doc, Some([2500.0, 300.0, 0.0]), "")
                .is_empty(),
            "no preview where no door can go"
        );
        assert!(
            processor
                .preview(&doc, Some([2500.0, 300.0, 0.0]), "")
                .is_empty(),
            "not even its lines"
        );
        // A door that fits the wall still previews (a fresh document: the last width is remembered).
        let mut doc = with_wall();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "door");
        let shown = processor.preview_bodies(&doc, Some([2500.0, 300.0, 0.0]), "");
        assert!(!shown.is_empty(), "a door that fits is drawn");
    }

    #[test]
    fn a_door_that_fits_a_short_wall_still_places() {
        let mut doc = with_wall();
        // 4900 wide in a 5000 wall: the builder slides it to the middle and it fits whole.
        run(&mut doc, &["door", "width", "4900", "100,300"]);
        assert_eq!(doc.state().objects.len(), 2, "the door was placed");
        let door = doc.state().objects.last().unwrap().id;
        assert!(doc.opo_object(door).unwrap().built.is_some());
    }
}
