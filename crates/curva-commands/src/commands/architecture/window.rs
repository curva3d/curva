//! `Window` (spec `docs/specs/windows.md`): move over a wall and the window follows the pointer
//! along it, already cut in; a click places it. A typed number places it that far from the nearer
//! end of the wall under the pointer. It faces the side of the wall the pointer is on, `Flip` the
//! other side. Options: `Width`, `Height` and `Sill` (above the wall's base), `Panels` side by
//! side, `Opens` (how they open), `Hinge` and `Style`.
//!
//! The window belongs to its wall, as a door does.

use super::style_option::{self, NONE, STYLE};
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{door_preview, wall_near};
use curva_architecture::doors::DoorSize;
use curva_architecture::library_inputs;
use curva_architecture::library_versions;
use curva_architecture::windows::{Kind, Opens, WINDOW_TYPE, Window as Shaped};
use curva_document::Shape;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;

const WIDTH: &str = "Width";
const HEIGHT: &str = "Height";
const SILL: &str = "Sill";
const PANELS: &str = "Panels";
const OPENS: &str = "Opens";
const HINGE: &str = "Hinge";
const FLIP: &str = "Flip";
/// The shape of the opening (the library's `outline_mode`).
const SHAPE: &str = "Shape";

/// The window type's own width, height and sill, in millimetres, and its number of panels.
const TYPE_SIZE: [f64; 3] = [1200.0, 1350.0, 900.0];
const TYPE_PANELS: u32 = 2;

/// How far from a wall's drawn line, in millimetres, the pointer still picks it.
const REACH: f64 = 1000.0;

/// The recipe.
#[derive(Default)]
pub struct Window;

impl Recipe for Window {
    const NAME: &'static str = "window";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::size(WIDTH, TYPE_SIZE[0], false),
        OptionDef::size(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::size(SILL, TYPE_SIZE[2], true),
        OptionDef::whole(PANELS, TYPE_PANELS, 1, 3),
        OptionDef::name(OPENS, "Side"),
        OptionDef::name(HINGE, "Left"),
        OptionDef::toggle(FLIP, false),
        OptionDef::name(SHAPE, "Rectangle"),
        OptionDef::name(STYLE, NONE),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            OPENS => &["Fixed", "Side", "TiltTurn"],
            HINGE => &["Left", "Right"],
            SHAPE => return library_inputs::choice_labels("outline_mode"),
            STYLE => return Some(style_option::choices(cx.doc, "window")),
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn style_number(cx: &Context<'_>, option: &str) -> Option<f64> {
        style_option::size_number(cx, "window", option, WIDTH, HEIGHT)
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let offered = &[WIDTH, HEIGHT, SILL, PANELS, OPENS, HINGE, FLIP, SHAPE, STYLE];
        vec![StepDef::point_or_number("prompt.window.place").offering(offered)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // A count that does not fit is refused, not replaced by the type's panels.
        let panels = cx.number(PANELS).round();
        if !(1.0..=3.0).contains(&panels) {
            return Err(Message::with(
                "error.window.panels",
                vec![panels.to_string()],
            ));
        }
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
        let mut window = OpoObject::new(WINDOW_TYPE).hosted(host);
        window.values = size.values();
        let typed = typed_values(cx, &size);
        style_option::apply(cx, &mut window, "window", &typed);
        Ok(Made {
            add: vec![Shape::Opo(window)],
            message: Some(Message::new("done.window")),
            ..Made::default()
        })
    }
}

/// The size and make the options ask for, in millimetres: what differs from the type's, and always
/// how it opens, as the type's two panels differ from each other.
fn size(cx: &Context<'_>) -> DoorSize {
    let unit = cx.doc.state().unit.millimetres();
    let own = |option: &str, of_type: f64| {
        let mm = cx.number(option) * unit;
        ((mm - of_type).abs() > 1e-6).then_some(mm)
    };
    let panels = cx.number(PANELS).round() as u32;
    let opens = match cx.name(OPENS).to_ascii_lowercase().as_str() {
        "fixed" => Opens::Fixed,
        "tiltturn" => Opens::TiltTurn,
        _ => Opens::Side,
    };
    DoorSize {
        width: own(WIDTH, TYPE_SIZE[0]),
        height: own(HEIGHT, TYPE_SIZE[1]),
        kind: Kind::Window(Shaped {
            sill: own(SILL, TYPE_SIZE[2]),
            panels: (panels != TYPE_PANELS)
                .then(|| u8::try_from(panels).ok())
                .flatten(),
            opens: Some(opens),
        }),
        // A new window is the newest version, with the shape the option makes.
        choices: library_inputs::picked_values(
            WINDOW_TYPE,
            &[(
                "outline_mode",
                library_inputs::value_of_label(&cx.name(SHAPE)),
            )],
        ),
        version: Some(library_versions::CURRENT.to_owned()),
    }
}

/// The object values that the options the person typed set, which a chosen style does not replace.
/// A length counts as typed when it differs from the type's own, as the size does, since a number
/// option keeps no typed flag; a name option counts when it has been typed.
fn typed_values(cx: &Context<'_>, size: &DoorSize) -> Vec<&'static str> {
    let mut keys = Vec::new();
    // A size the style gives is not the window's own, so it is not kept as typed.
    if size.width.is_some() && !cx.from_style(WIDTH) {
        keys.push("width");
    }
    if size.height.is_some() && !cx.from_style(HEIGHT) {
        keys.push("height");
    }
    if let Kind::Window(window) = size.kind {
        if window.sill.is_some() {
            keys.push("sill_height");
        }
        if window.panels.is_some() {
            keys.push("panels");
        }
    }
    if cx.typed(OPENS) {
        keys.extend(["panel_1_operation", "panel_2_operation", "panel_3_operation"]);
    }
    if cx.typed(SHAPE) {
        keys.push("outline_mode");
    }
    keys
}

/// Where the answer, or the pointer, puts the window: the wall nearest, how far along it, and
/// which way it faces.
fn host(cx: &Context<'_>, size: &DoorSize) -> Option<Host> {
    let unit = cx.doc.state().unit.millimetres();
    let (at, typed) = match cx.values.first() {
        Some(Value::Point(p)) => (*p, None),
        Some(Value::Number(n)) => (cx.cursor()?, Some(*n)),
        _ => (cx.cursor()?, None),
    };
    let pick = wall_near(cx.doc, at, REACH / unit)?;
    let path: &Vec<Point> = cx.doc.opo_object(pick.wall)?.inputs.get(PATH)?;
    let length: f64 = path
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum();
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
        // Not flipped, a window faces the left of its wall's path.
        swing_flipped: (!pick.left) != cx.toggle(FLIP),
        ..Host::new(pick.wall, distance.clamp(margin, length - margin))
    })
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::Host;

    /// A document with one wall along x, 5000 long.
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
    fn a_window_default_is_the_same_real_size_in_a_metre_model() {
        same_real_size("window", "width");
        same_real_size("window", "height");
        same_real_size("window", "sill");
    }

    fn last(doc: &Document) -> curva_document::opo::OpoObject {
        let id = doc.state().objects.last().expect("an object").id;
        doc.opo_object(id).expect("an OPO object").clone()
    }

    fn host(doc: &Document) -> Host {
        last(doc).host.expect("in a wall")
    }

    #[test]
    fn a_click_by_a_wall_puts_a_window_in_it() {
        let mut doc = with_wall();
        let processor = run(&mut doc, &["window", "2000,300"]);
        assert!(!processor.is_running());
        let window = last(&doc);
        assert_eq!(window.opo_type, "window-casement");
        assert_eq!(window.values["panel_1_operation"], "side_left");
        assert_eq!(window.values["panel_2_operation"], "side_right");
        assert!(!window.values.contains_key("width"), "the type's own");
        assert!(window.built.is_some());
        let host = host(&doc);
        assert_eq!(host.distance, 2000.0);
        assert!(!host.swing_flipped && !host.hinge_flipped);
    }

    #[test]
    fn the_options_are_kept_with_the_window_and_keep_it_in_the_wall() {
        let mut doc = with_wall();
        run(
            &mut doc,
            &[
                "window", "width", "1800", "sill", "1000", "panels", "3", "opens", "fixed", "flip",
                "yes", "4900,300",
            ],
        );
        let window = last(&doc);
        assert_eq!(window.values["width"], 1.8);
        assert_eq!(window.values["sill_height"], 1.0);
        assert_eq!(window.values["panels"], 3);
        assert_eq!(window.values["panel_3_operation"], "fixed");
        assert!(window.built.is_some());
        let host = host(&doc);
        // Half its width and a little from the end.
        assert_eq!(host.distance, 4050.0);
        assert!(host.swing_flipped);
    }

    #[test]
    fn a_moved_window_slides_along_its_wall_and_keeps_its_sill() {
        let mut doc = with_wall();
        run(&mut doc, &["window", "2000,300"]);
        let id = doc.state().objects.last().expect("the window").id;
        doc.select(&[id]);
        run(&mut doc, &["move", "0,0", "500,700"]);
        let window = last(&doc);
        assert_eq!(host(&doc).distance, 2500.0, "only along the wall");
        assert!(!window.values.contains_key("sill_height"));
        assert!(window.built.is_some());
    }

    #[test]
    fn away_from_walls_nothing_is_placed() {
        let mut doc = with_wall();
        run(&mut doc, &["window", "2000,3000"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn a_window_takes_its_style_and_keeps_what_was_typed() {
        let mut doc = with_wall();
        let style = curva_document::ObjectStyle {
            kind: "window".into(),
            name: "Frame".into(),
            sizes: vec![curva_document::ObjectSize {
                name: "Std".into(),
                width: 1200.0,
                height: 1000.0,
                values: Default::default(),
            }],
            layers: vec![],
            next_layer_id: 0,
            extra: Default::default(),
            values: Default::default(),
        };
        doc.add_object_style(style);
        run(
            &mut doc,
            &["window", "style", "Frame", "sill", "1000", "2000,300"],
        );
        let window = last(&doc);
        assert_eq!(window.values["sill_height"], 1.0, "the typed sill");
        assert_eq!(window.values["width"], 1.2, "the style's first size");
        assert_eq!(window.values["height"], 1.0, "the style's first size");

        let changed = curva_architecture::style::change_style(&mut doc, "Frame", |doc| {
            doc.edit_object_style("window", "Frame", |s| s.sizes[0].width = 1500.0);
        });
        assert_eq!(changed, 1);
        let window = last(&doc);
        assert_eq!(window.values["width"], 1.5, "the width follows, in metres");
        assert_eq!(window.values["sill_height"], 1.0, "the typed sill stays");

        assert!(doc.undo());
        assert_eq!(last(&doc).values["width"], 1.2, "one undo takes it back");
    }

    #[test]
    fn the_preview_shows_the_window_cut_into_the_wall() {
        let mut doc = with_wall();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "window");
        let shown = processor.preview(&doc, Some([2000.0, 300.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert_eq!(
            doc.state().objects.len(),
            1,
            "the preview changed the model"
        );
    }
}
