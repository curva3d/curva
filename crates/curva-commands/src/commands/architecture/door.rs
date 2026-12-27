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

use super::style_option::{self, STYLE};
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{WallPick, door_preview, wall_near};
use curva_architecture::doors::{DOOR_TYPE, DoorSize};
use curva_architecture::library_inputs;
use curva_architecture::library_versions;
use curva_document::Shape;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;

const WIDTH: &str = "Width";
const HEIGHT: &str = "Height";
const HINGE: &str = "Hinge";
const OPENS: &str = "Opens";
/// The shape of the head of the opening (the table's `top_shape`).
const TOP: &str = "Top";
/// The frame (the table's `frame_type`).
const FRAME: &str = "Frame";
/// The glazing of the leaf (the table's `leaf_glazing`).
const GLAZING: &str = "Glazing";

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
        OptionDef::size(WIDTH, TYPE_SIZE[0], false),
        OptionDef::size(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::name(HINGE, "Left"),
        OptionDef::name(OPENS, "In"),
        OptionDef::name(TOP, "Flat"),
        OptionDef::name(FRAME, "Wrap around"),
        OptionDef::name(GLAZING, "None"),
        OptionDef::name(STYLE, style_option::NONE),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            STYLE => Some(style_option::choices(cx.doc, "door")),
            HINGE => Some(vec!["Left".into(), "Right".into()]),
            OPENS => Some(vec!["In".into(), "Out".into()]),
            TOP => library_inputs::choice_labels("top_shape"),
            FRAME => library_inputs::choice_labels("frame_type"),
            GLAZING => library_inputs::choice_labels("leaf_glazing"),
            _ => None,
        }
    }

    fn style_number(cx: &Context<'_>, option: &str) -> Option<f64> {
        style_option::size_number(cx, "door", option, WIDTH, HEIGHT)
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let offered = &[WIDTH, HEIGHT, HINGE, OPENS, TOP, FRAME, GLAZING, STYLE];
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
        if cx.previewing {
            let add = door_preview(cx.doc, host.wall, host, size)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let mut door = OpoObject::new(DOOR_TYPE).hosted(host);
        door.values = size.values();
        let typed = typed_keys(cx, &door);
        style_option::apply(cx, &mut door, "door", &typed);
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
    ]
}

/// The object-value keys the options the person typed set, which stay the door's own over its style.
fn typed_keys(cx: &Context<'_>, door: &OpoObject) -> Vec<&'static str> {
    [
        (WIDTH, "nominal_width"),
        (HEIGHT, "nominal_height"),
        (TOP, "top_shape"),
        (FRAME, "frame_type"),
        (GLAZING, "leaf_glazing"),
    ]
    .into_iter()
    .filter(|(option, key)| cx.typed(option) && door.values.contains_key(*key))
    .map(|(_, key)| key)
    .collect()
}

/// The size the options ask for, in millimetres: only what differs from the type's.
fn size(cx: &Context<'_>) -> DoorSize {
    let unit = cx.doc.state().unit.millimetres();
    let own = |option: &str, of_type: f64| {
        let mm = cx.number(option) * unit;
        ((mm - of_type).abs() > 1e-6).then_some(mm)
    };
    DoorSize {
        width: own(WIDTH, TYPE_SIZE[0]),
        height: own(HEIGHT, TYPE_SIZE[1]),
        // A new door is the newest version, with the choices the options make.
        choices: library_inputs::picked_values(DOOR_TYPE, &picks(cx)),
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

    /// A door style named `name`, holding a frame width of 0.1 m and, when `size` is given, one
    /// named size `Size` of that width and height in millimetres.
    fn door_style(name: &str, size: Option<(f64, f64)>) -> curva_document::ObjectStyle {
        curva_document::ObjectStyle {
            kind: "door".into(),
            name: name.into(),
            sizes: size
                .map(|(width, height)| curva_document::ObjectSize {
                    name: "Size".into(),
                    width,
                    height,
                    values: Default::default(),
                })
                .into_iter()
                .collect(),
            layers: vec![],
            next_layer_id: 0,
            extra: Default::default(),
            values: [("frame_width".to_owned(), 0.1_f64.into())]
                .into_iter()
                .collect(),
        }
    }

    #[test]
    fn a_typed_width_stays_when_the_style_changes_and_undo_takes_the_change_back() {
        let mut doc = with_wall();
        doc.add_object_style(door_style("Standard", Some((900.0, 2100.0))));
        run(
            &mut doc,
            &["door", "style", "Standard", "width", "1200", "2000,300"],
        );
        let door = doc.state().objects.last().unwrap().id;
        assert_eq!(doc.opo_object(door).unwrap().values["frame_width"], 0.1);
        curva_architecture::style::change_style(&mut doc, "Standard", |doc| {
            doc.edit_object_style("door", "Standard", |s| {
                s.values.insert("frame_width".into(), 0.12_f64.into());
            });
        });
        let object = doc.opo_object(door).unwrap();
        // The typed width is the door's own: the style's size does not replace it.
        assert_eq!(object.values["nominal_width"], 1.2);
        assert_eq!(object.values["frame_width"], 0.12);
        assert!(doc.undo());
        let object = doc.opo_object(door).unwrap();
        assert_eq!(object.values["nominal_width"], 1.2);
        assert_eq!(object.values["frame_width"], 0.1);
    }

    #[test]
    fn a_styles_size_is_read_in_millimetres_and_the_door_follows_its_change() {
        let mut doc = with_wall();
        doc.add_object_style(door_style("Standard", Some((900.0, 2100.0))));
        run(&mut doc, &["door", "style", "Standard", "2000,300"]);
        let door = doc.state().objects.last().unwrap().id;
        // 900 in the style is 900 mm, which the metre model holds as 0.9.
        assert_eq!(doc.opo_object(door).unwrap().values["nominal_width"], 0.9);
        assert_eq!(doc.opo_object(door).unwrap().values["nominal_height"], 2.1);
        curva_architecture::style::change_style(&mut doc, "Standard", |doc| {
            doc.edit_object_style("door", "Standard", |s| s.sizes[0].width = 1200.0);
        });
        assert_eq!(doc.opo_object(door).unwrap().values["nominal_width"], 1.2);
        assert_eq!(doc.opo_object(door).unwrap().values["nominal_height"], 2.1);
    }

    /// The prompt for `option` of a door after its Style is `style` is chosen: the number and unit
    /// it shows.
    fn number_after_style(doc: &mut Document, style: &str, option: &str) -> (f64, String) {
        let mut processor = crate::Processor::default();
        processor.submit(doc, "door");
        processor.submit(doc, "style");
        processor.submit(doc, style);
        processor.submit(doc, option);
        shown(&processor.question().unwrap_or_default())
    }

    #[test]
    fn a_chosen_styles_size_is_the_prompts_value_in_either_unit() {
        for unit in [curva_document::Unit::Millimetres, curva_document::Unit::Metres] {
            let mut doc = with_wall();
            doc.set_unit(unit, false);
            doc.add_object_style(door_style("Standard", Some((900.0, 2100.0))));
            // 900 and 2100 millimetres, shown in the model's unit.
            let (scale, suffix) = match unit {
                curva_document::Unit::Metres => (0.001, "m"),
                _ => (1.0, "mm"),
            };
            let (width, width_unit) = number_after_style(&mut doc, "Standard", "width");
            let (height, _) = number_after_style(&mut doc, "Standard", "height");
            assert_eq!(width_unit, suffix, "{unit:?}");
            assert!((width - 900.0 * scale).abs() < 1e-9, "{unit:?}: {width}");
            assert!((height - 2100.0 * scale).abs() < 1e-9, "{unit:?}: {height}");
        }
    }

    #[test]
    fn a_width_typed_in_the_run_wins_over_the_style() {
        let mut doc = with_wall();
        doc.set_unit(curva_document::Unit::Millimetres, false);
        doc.add_object_style(door_style("Standard", Some((900.0, 2100.0))));
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "door");
        processor.submit(&mut doc, "style");
        processor.submit(&mut doc, "Standard");
        processor.submit(&mut doc, "width");
        processor.submit(&mut doc, "1200");
        processor.submit(&mut doc, "width");
        let (number, unit) = shown(&processor.question().unwrap_or_default());
        assert_eq!((number, unit.as_str()), (1200.0, "mm"));
        // The height is not typed, so the style's still shows.
        assert_eq!(
            number_after_style(&mut doc, "Standard", "height"),
            (2100.0, "mm".to_owned())
        );
    }

    #[test]
    fn choosing_none_brings_back_the_remembered_width() {
        let mut doc = with_wall();
        doc.set_unit(curva_document::Unit::Millimetres, false);
        doc.add_object_style(door_style("Standard", Some((900.0, 2100.0))));
        run(&mut doc, &["door", "width", "1100", "2000,300"]);
        assert_eq!(
            number_after_style(&mut doc, "Standard", "width"),
            (900.0, "mm".to_owned())
        );
        assert_eq!(
            number_after_style(&mut doc, "None", "width"),
            (1100.0, "mm".to_owned())
        );
    }
}
