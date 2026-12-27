//! `Window` (spec `docs/specs/windows.md`): move over a wall and the window follows the pointer
//! along it, already cut in; a click places it. A typed number places it that far from the nearer
//! end of the wall under the pointer. It faces the side of the wall the pointer is on, `Flip` the
//! other side. Options: `Width`, `Height` and `Sill` (above the wall's base), `Panels` side by
//! side, `Opens` (how they open) and `Hinge`.
//!
//! The window belongs to its wall, as a door does.

use super::opening::aligned_distance;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{door_preview, wall_near};
use curva_architecture::doors::DoorSize;
use curva_architecture::kinds;
use curva_architecture::library_inputs;
use curva_architecture::library_versions;
use curva_architecture::walls::WallSettings;
use curva_architecture::windows::{Kind, Opens, WINDOW_TYPE, Window as Shaped};
use curva_document::Shape;
use curva_document::named_sizes::SizeKind;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;

/// The kind of window: the library's own object for it (casement, fixed, sliding and so on).
const KIND: &str = "Kind";

const SIZE: &str = "Size";
const OTHER: &str = "Other";
const WIDTH: &str = "Width";
const HEIGHT: &str = "Height";
const SILL: &str = "Sill";
const PANELS: &str = "Panels";
const OPENS: &str = "Opens";
/// Where the point sits across the window: its left edge, its centre or its right edge.
const HORIZONTAL: &str = "Horizontal";
/// Where the window sits up the wall: its bottom at the sill, its middle or its head at the top.
const VERTICAL: &str = "Vertical";
const HINGE: &str = "Hinge";
const FLIP: &str = "Flip";
/// The shape of the opening (the library's `outline_mode`).
const SHAPE: &str = "Shape";

/// The window type's own width, height and sill, in millimetres, and its number of panels.
const TYPE_SIZE: [f64; 3] = [1200.0, 1350.0, 900.0];
const TYPE_PANELS: u32 = 2;
/// The size a new window starts with, in millimetres (width, height, sill), and its leaves: as tried
/// in VisualARQ 3.2. The styles keep OPO's own values, `TYPE_SIZE`.
const START_SIZE: [f64; 3] = [900.0, 1000.0, 1000.0];
const START_PANELS: u32 = 1;

/// How far from a wall's drawn line, in millimetres, the pointer still picks it.
const REACH: f64 = 1000.0;

/// The recipe.
#[derive(Default)]
pub struct Window;

impl Recipe for Window {
    const NAME: &'static str = "window";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(KIND, "Casement"),
        OptionDef::name(SIZE, OTHER),
        OptionDef::distance(WIDTH, START_SIZE[0], false),
        OptionDef::distance(HEIGHT, START_SIZE[1], false),
        OptionDef::distance(SILL, START_SIZE[2], true),
        OptionDef::name(VERTICAL, "Bottom"),
        OptionDef::whole(PANELS, START_PANELS, 1, 3),
        OptionDef::name(OPENS, "Side"),
        OptionDef::name(HORIZONTAL, "Centre"),
        OptionDef::name(HINGE, "Left"),
        OptionDef::toggle(FLIP, false),
        OptionDef::name(SHAPE, "Rectangle"),
        OptionDef::undo(),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            OPENS => &["Fixed", "Side", "TiltTurn"],
            HINGE => &["Left", "Right"],
            HORIZONTAL => &["Left", "Centre", "Right"],
            VERTICAL => &["Bottom", "Centre", "Top"],
            SHAPE => return library_inputs::choice_labels("outline_mode"),
            KIND => return Some(kinds::offered_labels(kinds::window_kinds())),
            SIZE => return Some(size_labels(cx)),
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    /// Each click places a window, which keeps the options it was placed with.
    fn closes_object(&self, answer: &Value) -> bool {
        matches!(answer, Value::Point(_) | Value::Number(_))
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let values = cx.values;
        // One step for each window placed so far; an Enter after a window ends the command, and each
        // click places the next window with the same settings.
        let mut steps: Vec<StepDef> = (0..values.len())
            .map(|_| StepDef::point_or_number("prompt.window.place_vertical"))
            .collect();
        if matches!(values.last(), Some(Value::Empty)) {
            return steps;
        }
        let mut offered: Vec<&'static str> = vec![
            KIND, SIZE, WIDTH, HEIGHT, SILL, VERTICAL, PANELS, OPENS, HINGE, HORIZONTAL, FLIP,
            SHAPE,
        ];
        if !values.is_empty() {
            offered.push("Undo");
        }
        let pending = if values.is_empty() {
            StepDef::point_or_number("prompt.window.place_vertical")
        } else {
            StepDef::point_or_number("prompt.window.place_vertical").optional()
        };
        steps.push(pending.offering(&offered));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let size = size(cx);
        if cx.previewing {
            // The window being placed follows the pointer: its answer is not made yet.
            let mut sized = size;
            let Some(host) = host(cx, &sized, None) else {
                return Ok(Made::default());
            };
            if aligned_sill(cx, host.wall, &mut sized).is_err() {
                return Ok(Made::default());
            }
            let add = door_preview(cx.doc, host.wall, host, sized)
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
            // The window is made with the options it was placed with, not the latest ones.
            let placed = cx.placed(index);
            let mut sized = self::size(&placed);
            let Some(host) = host(&placed, &sized, Some(answer)) else {
                return Err(Message::new("error.door.no_wall"));
            };
            aligned_sill(&placed, host.wall, &mut sized)?;
            let opo_type = sized.opo_type.as_deref().unwrap_or(WINDOW_TYPE);
            let mut window = OpoObject::new(opo_type).hosted(host);
            window.values = sized.values();
            add.push(Shape::Opo(window));
        }
        if add.is_empty() {
            return Ok(Made::default());
        }
        Ok(Made {
            add,
            message: Some(Message::new("done.window")),
            ..Made::default()
        })
    }
}

/// The size and make the options ask for, in millimetres: what differs from the type's, and always
/// how it opens, as the type's two panels differ from each other.
/// The named sizes of windows, for the Size option's list, with Other last.
fn size_labels(cx: &Context<'_>) -> Vec<String> {
    let mut labels: Vec<String> = cx
        .doc
        .named_sizes(SizeKind::Window)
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
        .named_sizes(SizeKind::Window)
        .into_iter()
        .find(|size| size.name == name)
        .map(|size| (size.width * 1000.0, size.height * 1000.0))
}

/// Places the sill by the window's vertical alignment, in millimetres above the wall's base: its
/// bottom at the typed sill (Bottom), its middle at the middle of the wall (Centre) or its head at
/// the wall's top (Top). A sill below the base, or a head above the top of the wall, is refused.
fn aligned_sill(cx: &Context<'_>, wall: u64, size: &mut DoorSize) -> Result<(), Message> {
    let unit = cx.doc.state().unit.millimetres();
    let Some(object) = cx.doc.opo_object(wall) else {
        return Ok(());
    };
    let wall_mm = WallSettings::from_values(&object.values).height;
    let height = size.height.unwrap_or(TYPE_SIZE[1]);
    let typed = cx.number(SILL) * unit;
    let sill = match cx.name(VERTICAL).as_str() {
        "Top" => typed - height,
        "Centre" => typed - height / 2.0,
        _ => typed,
    };
    if sill < 0.0 {
        return Err(Message::new("error.opening.sill_below_base"));
    }
    if sill + height > wall_mm + 1e-6 {
        return Err(Message::new("error.window.head_above_wall"));
    }
    if let Kind::Window(shaped) = &mut size.kind {
        shaped.sill = ((sill - TYPE_SIZE[2]).abs() > 1e-6).then_some(sill);
    }
    Ok(())
}

fn size(cx: &Context<'_>) -> DoorSize {
    let unit = cx.doc.state().unit.millimetres();
    let (width_mm, height_mm) =
        named_size(cx).unwrap_or((cx.number(WIDTH) * unit, cx.number(HEIGHT) * unit));
    let own = |mm: f64, of_type: f64| ((mm - of_type).abs() > 1e-6).then_some(mm);
    let panels = cx.number(PANELS).round() as u32;
    let opens = match cx.name(OPENS).to_ascii_lowercase().as_str() {
        "fixed" => Opens::Fixed,
        "tiltturn" => Opens::TiltTurn,
        _ => Opens::Side,
    };
    let opo_type =
        kinds::type_of_label(kinds::window_kinds(), &cx.name(KIND)).unwrap_or(WINDOW_TYPE);
    DoorSize {
        opo_type: Some(opo_type.to_owned()),
        width: own(width_mm, TYPE_SIZE[0]),
        height: own(height_mm, TYPE_SIZE[1]),
        kind: Kind::Window(Shaped {
            sill: own(cx.number(SILL) * unit, TYPE_SIZE[2]),
            panels: (panels != TYPE_PANELS)
                .then(|| u8::try_from(panels).ok())
                .flatten(),
            opens: Some(opens),
        }),
        // A new window is the newest version, with the shape the option makes.
        choices: library_inputs::picked_values(
            opo_type,
            &[(
                "outline_mode",
                library_inputs::value_of_label(&cx.name(SHAPE)),
            )],
        ),
        version: Some(library_versions::CURRENT.to_owned()),
    }
}

/// Where the answer, or the pointer, puts the window: the wall nearest, how far along it, and
/// which way it faces.
pub(crate) fn host(cx: &Context<'_>, size: &DoorSize, answer: Option<&Value>) -> Option<Host> {
    let unit = cx.doc.state().unit.millimetres();
    let (at, typed) = match answer {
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
    // Aligned first, so that the clamp below still keeps it whole in the wall.
    let width = size.width.unwrap_or(TYPE_SIZE[0]) / unit;
    let distance = aligned_distance(distance, &cx.name(HORIZONTAL), width);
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
        let processor = run(&mut doc, &["window", "2000,300", "", ""]);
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
    fn a_window_aligned_left_or_right_starts_or_ends_at_its_point() {
        let mut doc = with_wall();
        run(&mut doc, &["window", "horizontal", "left", "2000,300", ""]);
        assert_eq!(host(&doc).distance, 2450.0);
        let mut doc = with_wall();
        run(&mut doc, &["window", "horizontal", "right", "2000,300", ""]);
        assert_eq!(host(&doc).distance, 1550.0);
    }

    #[test]
    fn a_window_centred_or_at_the_top_sits_by_its_height_in_the_wall() {
        let mut doc = with_wall();
        run(
            &mut doc,
            &[
                "window", "height", "1500", "sill", "1500", "vertical", "centre", "2000,300",
            ],
        );
        assert_eq!(last(&doc).values["sill_height"], 0.75);
        let mut doc = with_wall();
        run(
            &mut doc,
            &[
                "window", "height", "1500", "sill", "2100", "vertical", "top", "2000,300",
            ],
        );
        assert_eq!(last(&doc).values["sill_height"], 0.6);
    }

    #[test]
    fn a_window_whose_head_would_be_over_the_wall_is_refused() {
        let mut doc = with_wall();
        let before = doc.state().objects.len();
        run(
            &mut doc,
            &["window", "height", "1000", "sill", "2500", "2000,300", ""],
        );
        assert_eq!(doc.state().objects.len(), before);
    }

    #[test]
    fn a_window_whose_top_would_be_over_the_wall_is_refused() {
        let mut doc = with_wall();
        let before = doc.state().objects.len();
        run(
            &mut doc,
            &[
                "window", "height", "1000", "sill", "3500", "vertical", "top", "2000,300",
            ],
        );
        assert_eq!(doc.state().objects.len(), before);
    }

    #[test]
    fn a_moved_window_slides_along_its_wall_and_keeps_its_sill() {
        let mut doc = with_wall();
        run(&mut doc, &["window", "2000,300", ""]);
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
        run(&mut doc, &["window", "2000,3000", ""]);
        assert_eq!(doc.state().objects.len(), 1);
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

#[cfg(test)]
mod start_tests {
    use super::{START_PANELS, START_SIZE};

    #[test]
    fn a_new_window_starts_at_900_by_1000_with_its_sill_at_1000_and_one_leaf() {
        assert_eq!(START_SIZE, [900.0, 1000.0, 1000.0]);
        assert_eq!(START_PANELS, 1);
    }
    #[test]
    fn each_click_places_a_window_until_enter_ends_the_command() {
        let mut doc = with_wall();
        let processor = run(&mut doc, &["window", "1000,300", "3000,300", ""]);
        assert!(!processor.is_running());
        let windows = doc
            .state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|opo| opo.opo_type == WINDOW_TYPE)
            })
            .count();
        assert_eq!(windows, 2, "one window for each click");
    }
    #[test]
    fn a_width_typed_after_a_window_is_not_given_to_it() {
        let mut doc = with_wall();
        run(
            &mut doc,
            &["window", "2000,300", "width", "1200", "3000,300", ""],
        );
        let windows: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|opo| opo.opo_type == WINDOW_TYPE)
            .collect();
        assert_eq!(windows.len(), 2);
        assert!(
            windows[0].values.get("nominal_width").is_none(),
            "the first keeps the type's width"
        );
        let second = windows[1]
            .values
            .get("nominal_width")
            .and_then(|v| v.as_f64());
        assert!(second.is_some_and(|w| (w - 1.2).abs() < 1e-9), "{second:?}");
    }
}
