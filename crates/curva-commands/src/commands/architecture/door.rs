//! `Door` (spec `docs/specs/opo-walls-and-doors.md` §3): move over a wall and the door follows the
//! pointer along it, already cut in, its swing showing; a click places it. A typed number places it
//! that far from the nearer end of the wall under the pointer. Options: `Width` and `Height` (the
//! door's nominal size), `Hinge` (Left, Right) and `Opens` (In: towards the side of the wall the
//! pointer is on; Out: away from it). `Top`, `Frame` and `Glazing` are the library's choices for the
//! head, the frame and the leaf's glass (see `curva_architecture::library_inputs`); a door whose
//! bundled object does not declare them takes no value for them.
//!
//! The door belongs to its wall (#988): move the wall and the door goes with it; move the door and
//! it slides along its wall. Other door types wait for a type library (spec §2).

use super::opening::aligned_distance;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{WallPick, door_preview, wall_near};
use curva_architecture::convert::MM;
use curva_architecture::doors::{DOOR_TYPE, DoorSize};
use curva_architecture::kinds;
use curva_architecture::library_inputs;
use curva_architecture::library_versions;
use curva_document::Shape;
use curva_document::named_sizes::SizeKind;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;

/// The kind of door: the library's own object for it (single, double, sliding and so on).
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
/// How deep the opening is cut through the wall, in millimetres; none when zero, as the library has it.
const CUT_DEPTH: &str = "CutDepth";

/// The door type's own nominal size, in millimetres: a door this size keeps no values of its own.
const TYPE_SIZE: [f64; 2] = [900.0, 2000.0];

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
        OptionDef::distance(WIDTH, TYPE_SIZE[0], false),
        OptionDef::distance(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::distance(CUT_DEPTH, 0.0, true),
        OptionDef::name(HINGE, "Left"),
        OptionDef::name(OPENS, "In"),
        OptionDef::name(HORIZONTAL, "Centre"),
        OptionDef::name(TOP, "Flat"),
        OptionDef::name(FRAME, "Wrap around"),
        OptionDef::name(GLAZING, "None"),
        OptionDef::undo(),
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
            _ => None,
        }
    }

    /// Each click places a door, which keeps the options it was placed with.
    fn closes_object(&self, answer: &Value) -> bool {
        matches!(answer, Value::Point(_) | Value::Number(_))
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let values = cx.values;
        // One step for each door placed so far; an Enter after a door ends the command, and each
        // click places the next door with the same settings.
        let mut steps: Vec<StepDef> = (0..values.len())
            .map(|_| StepDef::point_or_number("prompt.door.place"))
            .collect();
        if matches!(values.last(), Some(Value::Empty)) {
            return steps;
        }
        let mut offered: Vec<&'static str> = vec![
            KIND, SIZE, WIDTH, HEIGHT, HINGE, OPENS, HORIZONTAL, TOP, FRAME, GLAZING,
        ];
        if !values.is_empty() {
            offered.push("Undo");
        }
        let pending = if values.is_empty() {
            StepDef::point_or_number("prompt.door.place")
        } else {
            StepDef::point_or_number("prompt.door.place").optional()
        };
        steps.push(pending.offering(&offered));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let size = size(cx);
        if cx.previewing {
            // The door being placed follows the pointer: its answer is not made yet.
            let Some(host) = host(cx, &size, None) else {
                return Ok(Made::default());
            };
            let add = door_preview(cx.doc, host.wall, host, size)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let mut add = Vec::new();
        for (index, answer) in cx
            .values
            .iter()
            .enumerate()
            .filter(|(_, v)| matches!(v, Value::Point(_) | Value::Number(_)))
        {
            // The door is made with the options it was placed with, not the latest ones.
            let placed = cx.placed(index);
            let sized = self::size(&placed);
            let Some(host) = host(&placed, &sized, Some(answer)) else {
                return Err(Message::new("error.door.no_wall"));
            };
            let mut door = OpoObject::new(kind_type(&placed)).hosted(host);
            door.values = sized.values();
            add.push(Shape::Opo(door));
        }
        if add.is_empty() {
            return Ok(Made::default());
        }
        Ok(Made {
            add,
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
        // A new door is the newest version, with the choices the options make.
        choices: with_cut_depth(cx, library_inputs::picked_values(opo_type, &picks(cx))),
        version: Some(library_versions::CURRENT.to_owned()),
        opo_type: Some(opo_type.to_owned()),
        ..DoorSize::default()
    }
}

/// The choices with the cut depth the options give, in metres, when it is cut: the library stores
/// `cut_depth` as a length and cuts none at zero.
fn with_cut_depth(
    cx: &Context<'_>,
    mut choices: serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    let depth_mm = cx.number(CUT_DEPTH) * cx.doc.state().unit.millimetres();
    if depth_mm > 0.0 {
        choices.insert("cut_depth".to_owned(), serde_json::json!(depth_mm / MM));
    }
    choices
}

/// Where the answer, or the pointer, puts the door: the wall nearest, how far along it, and
/// which way it hinges and opens.
fn host(cx: &Context<'_>, size: &DoorSize, answer: Option<&Value>) -> Option<Host> {
    let unit = cx.doc.state().unit.millimetres();
    let reach = REACH / unit;
    let (at, typed) = match answer {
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
        let processor = run(&mut doc, &["door", "2000,300", ""]);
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
            &["door", "hinge", "right", "opens", "out", "2000,300", ""],
        );
        let host = door_host(&doc);
        assert!(host.hinge_flipped && host.swing_flipped);
    }

    #[test]
    fn a_door_aligned_left_or_right_starts_or_ends_at_its_point() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "horizontal", "left", "2000,300", ""]);
        assert_eq!(door_host(&doc).distance, 2450.0);
        let mut doc = with_wall();
        run(&mut doc, &["door", "horizontal", "right", "2000,300", ""]);
        assert_eq!(door_host(&doc).distance, 1550.0);
    }

    #[test]
    fn a_door_keeps_whole_inside_its_wall() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "4900,-200", ""]);
        let host = door_host(&doc);
        assert_eq!(host.distance, 4500.0);
        // Below the wall, opening in, towards the click: flipped.
        assert!(host.swing_flipped);
    }

    #[test]
    fn away_from_walls_nothing_is_placed() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "2000,3000", ""]);
        assert_eq!(doc.state().objects.len(), 1);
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
            &["door", "width", "1200", "height", "2400", "4900,300", ""],
        );
        let door = doc.state().objects.last().unwrap().id;
        let object = doc.opo_object(door).unwrap();
        assert_eq!(object.values["nominal_width"], 1.2);
        assert_eq!(object.values["nominal_height"], 2.4);
        // Half its width and a little from the end.
        assert_eq!(object.host.unwrap().distance, 4350.0);
    }

    #[test]
    fn a_door_of_the_type_size_keeps_no_values_of_its_own() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "2000,300", ""]);
        let door = doc.state().objects.last().unwrap().id;
        assert!(doc.opo_object(door).unwrap().values.is_empty());
    }
    #[test]
    fn each_click_places_a_door_until_enter_ends_the_command() {
        let mut doc = with_wall();
        let processor = run(&mut doc, &["door", "1000,300", "3000,300", ""]);
        assert!(!processor.is_running());
        let doors = doc
            .state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|opo| opo.opo_type == DOOR_TYPE)
            })
            .count();
        assert_eq!(doors, 2, "one door for each click");
    }
    #[test]
    fn a_cut_depth_is_kept_in_metres_for_the_library() {
        let mut doc = with_wall();
        run(&mut doc, &["door", "cutdepth", "100", "2000,300", ""]);
        let door = doc.state().objects.last().unwrap().id;
        let cut = doc
            .opo_object(door)
            .unwrap()
            .values
            .get("cut_depth")
            .and_then(|v| v.as_f64());
        assert!(cut.is_some_and(|m| (m - 0.1).abs() < 1e-9), "{cut:?}");
    }
    #[test]
    fn a_width_typed_after_a_door_is_not_given_to_it() {
        let mut doc = with_wall();
        run(
            &mut doc,
            &["door", "2000,300", "width", "1200", "3000,300", ""],
        );
        let doors: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|opo| opo.opo_type == DOOR_TYPE)
            .collect();
        assert_eq!(doors.len(), 2);
        assert!(
            doors[0].values.get("nominal_width").is_none(),
            "the first keeps the type's width"
        );
        let second = doors[1]
            .values
            .get("nominal_width")
            .and_then(|v| v.as_f64());
        assert!(second.is_some_and(|w| (w - 1.2).abs() < 1e-9), "{second:?}");
    }
}
