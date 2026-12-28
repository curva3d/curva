//! `Window` (spec `docs/specs/windows.md`): move over a wall and the window follows the pointer
//! along it, already cut in; a click places it. A typed number places it that far from the nearer
//! end of the wall under the pointer. It faces the side of the wall the pointer is on, `Flip` the
//! other side. Options: `Width`, `Height` and `Sill` (above the wall's base), `Panels` side by
//! side, `Opens` (how they open) and `Hinge`. `Bar rows`, `Bar columns`, `Inside sill`, `Outside
//! sill`, `Inner projection`, `Outer projection` and `Plan angle` are the library's glazing bars,
//! sill boards and plan opening, kept only where they differ from the type's.
//!
//! The window belongs to its wall, as a door does.

use super::opening::aligned_distance;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{door_preview, wall_near};
use curva_architecture::doors::DoorSize;
use curva_architecture::kinds;
use curva_architecture::library_inputs;
use curva_architecture::library_versions;
use curva_architecture::opening_curves::{CurveRefusal, rectangle_of};
use curva_architecture::settings::current_parameters;
use curva_architecture::windows::{Kind, Opens, WINDOW_TYPE, Window as Shaped};
use curva_document::named_sizes::SizeKind;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_document::{Document, Shape};
use curva_kernel::Point;
use serde_json::json;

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
const HINGE: &str = "Hinge";
const FLIP: &str = "Flip";
/// The shape of the opening (the library's `outline_mode`).
const SHAPE: &str = "Shape";
/// The glazing bars down and across, per panel (the library's `bar_rows` and `bar_columns`).
const BAR_ROWS: &str = "Bar rows";
const BAR_COLUMNS: &str = "Bar columns";
/// The sill boards inside and outside (the library's `interior_sill` and `exterior_sill`).
const INSIDE_SILL: &str = "Inside sill";
const OUTSIDE_SILL: &str = "Outside sill";
/// How far the inside and outside sills project beyond the wall face, in millimetres.
const INNER_PROJECTION: &str = "Inner projection";
const OUTER_PROJECTION: &str = "Outer projection";
/// The plan opening angle, in degrees (the library's `opening_angle`).
const PLAN_ANGLE: &str = "Plan angle";
/// The window made from a closed upright rectangle picked in a wall.
const FROM_CURVES: &str = "FromCurves";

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
        OptionDef::name(KIND, "Casement"),
        OptionDef::name(SIZE, OTHER),
        OptionDef::size(WIDTH, TYPE_SIZE[0], false),
        OptionDef::size(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::size(SILL, TYPE_SIZE[2], true),
        OptionDef::whole(PANELS, TYPE_PANELS, 1, 3),
        OptionDef::name(OPENS, "Side"),
        OptionDef::name(HORIZONTAL, "Centre"),
        OptionDef::name(HINGE, "Left"),
        OptionDef::toggle(FLIP, false),
        OptionDef::name(SHAPE, "Rectangle"),
        OptionDef::whole(BAR_ROWS, 0, 0, 8),
        OptionDef::whole(BAR_COLUMNS, 0, 0, 8),
        // Each starts at the bundled object's own default, which `default_toggle` and
        // `default_number` read; these are the same values, for a build without that object.
        OptionDef::toggle(INSIDE_SILL, true),
        OptionDef::toggle(OUTSIDE_SILL, true),
        OptionDef::size(INNER_PROJECTION, 40.0, true),
        OptionDef::size(OUTER_PROJECTION, 40.0, true),
        OptionDef::number(PLAN_ANGLE, 90.0),
        OptionDef::mode(FROM_CURVES),
    ];

    fn default_toggle(_doc: &Document, option: &str) -> Option<bool> {
        match option {
            INSIDE_SILL | OUTSIDE_SILL => object_default(option)?.as_bool(),
            _ => None,
        }
    }

    fn default_number(doc: &Document, _values: &[Value], option: &str) -> Option<f64> {
        match option {
            INNER_PROJECTION | OUTER_PROJECTION => {
                let metres = object_default(option)?.as_f64()?;
                Some(metres * 1000.0 / doc.state().unit.millimetres())
            }
            _ => None,
        }
    }

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            OPENS => &["Fixed", "Side", "TiltTurn"],
            HINGE => &["Left", "Right"],
            HORIZONTAL => &["Left", "Centre", "Right"],
            SHAPE => return library_inputs::choice_labels("outline_mode"),
            KIND => return Some(kinds::offered_labels(kinds::window_kinds())),
            SIZE => return Some(size_labels(cx)),
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(FROM_CURVES) {
            return vec![StepDef::objects("prompt.window.curves").curves()];
        }
        let offered = &[
            KIND,
            SIZE,
            WIDTH,
            HEIGHT,
            SILL,
            PANELS,
            OPENS,
            HINGE,
            HORIZONTAL,
            FLIP,
            SHAPE,
            BAR_ROWS,
            BAR_COLUMNS,
            INSIDE_SILL,
            OUTSIDE_SILL,
            INNER_PROJECTION,
            OUTER_PROJECTION,
            PLAN_ANGLE,
        ];
        vec![StepDef::point_or_number("prompt.window.place").offering(offered)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(FROM_CURVES) {
            return from_curve(cx);
        }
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
        let opo_type = size.opo_type.as_deref().unwrap_or(WINDOW_TYPE);
        let mut window = OpoObject::new(opo_type).hosted(host);
        window.values = size.values();
        Ok(Made {
            add: vec![Shape::Opo(window)],
            message: Some(Message::new("done.window")),
            ..Made::default()
        })
    }
}

/// The window made from a closed upright rectangle picked in a wall (`FromCurves`): its width and
/// height are the rectangle's, its sill is the rectangle's bottom above the wall's base, and it
/// stands where the rectangle's middle is along the wall.
fn from_curve(cx: &Context<'_>) -> Result<Made, Message> {
    let unit = cx.doc.state().unit.millimetres();
    let Some(&id) = objects(cx, 0).first() else {
        return if cx.previewing || cx.values.is_empty() {
            Ok(Made::default())
        } else {
            Err(Message::new("error.window.curve.none"))
        };
    };
    let curve = cx
        .doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| o.shape.curve())
        .ok_or_else(|| Message::new("error.window.curve.none"))?;
    let points = match (curve.control_points(), curve.is_closed()) {
        (Ok(points), Ok(true)) => points,
        _ => return Err(Message::new("error.window.curve.open")),
    };
    let rect = rectangle_of(&points).map_err(|refusal| {
        Message::new(match refusal {
            CurveRefusal::NotClosed => "error.window.curve.open",
            CurveRefusal::NotRectangle => "error.window.curve.shape",
            CurveRefusal::NotUpright => "error.window.curve.upright",
        })
    })?;
    let pick = wall_near(
        cx.doc,
        [rect.centre[0], rect.centre[1], rect.base],
        REACH / unit,
    )
    .ok_or_else(|| Message::new("error.door.no_wall"))?;
    let path: &Vec<Point> = cx
        .doc
        .opo_object(pick.wall)
        .and_then(|o| o.inputs.get(PATH))
        .ok_or_else(|| Message::new("error.door.no_wall"))?;
    let wall_base = path.first().map_or(0.0, |p| p[2]);
    let length: f64 = path
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum();
    let width_mm = rect.width * unit;
    let mut size = size(cx);
    size.width = Some(width_mm);
    size.height = Some(rect.height * unit);
    if let Kind::Window(shaped) = &mut size.kind {
        shaped.sill = Some((rect.base - wall_base) * unit);
    }
    // Half its width from either end, so it stays whole in the wall, as the pointer placement does.
    let margin = ((width_mm / 2.0 + 50.0) / unit).min(length / 2.0);
    let host = Host {
        hinge_flipped: cx.name(HINGE).eq_ignore_ascii_case("Right"),
        swing_flipped: (!pick.left) != cx.toggle(FLIP),
        ..Host::new(pick.wall, pick.distance.clamp(margin, length - margin))
    };
    if cx.previewing {
        let add = door_preview(cx.doc, host.wall, host, size)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        return Ok(Made {
            add,
            ..Made::default()
        });
    }
    let opo_type = size.opo_type.as_deref().unwrap_or(WINDOW_TYPE);
    let mut window = OpoObject::new(opo_type).hosted(host);
    window.values = size.values();
    Ok(Made {
        add: vec![Shape::Opo(window)],
        message: Some(Message::new("done.window")),
        ..Made::default()
    })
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
    let kind = kinds::type_of_label(kinds::window_kinds(), &cx.name(KIND)).unwrap_or(WINDOW_TYPE);
    DoorSize {
        // A window of another kind is that kind's own object.
        opo_type: (kind != WINDOW_TYPE).then(|| kind.to_owned()),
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
        choices: window_choices(cx),
        version: Some(library_versions::CURRENT.to_owned()),
    }
}

/// The bundled window object's own default for an input, as its newest version declares it; `None`
/// when the object does not declare it.
fn object_default(name: &str) -> Option<serde_json::Value> {
    current_parameters(WINDOW_TYPE)
        .into_iter()
        .find(|p| p.name == name)
        .map(|p| p.default)
}

/// What the options make of the window besides its size: its shape, its glazing bars, sill
/// boards, sill projections and plan angle, in the library's units (counts, flags, metres and
/// degrees), each kept only where it differs from the type's.
fn window_choices(cx: &Context<'_>) -> serde_json::Map<String, serde_json::Value> {
    let mm_per_unit = cx.doc.state().unit.millimetres();
    // Rounded to the nanometre, so that a default in another unit still reads as the object's own.
    let metres = |option: &str| (cx.number(option) * mm_per_unit / 1000.0 * 1e9).round() / 1e9;
    let mut choices = library_inputs::picked_values(
        WINDOW_TYPE,
        &[(
            "outline_mode",
            library_inputs::value_of_label(&cx.name(SHAPE)),
        )],
    );
    choices.extend(library_inputs::set_values(
        WINDOW_TYPE,
        &[
            ("bar_rows", json!(cx.number(BAR_ROWS).round() as u64)),
            ("bar_columns", json!(cx.number(BAR_COLUMNS).round() as u64)),
            ("interior_sill", json!(cx.toggle(INSIDE_SILL))),
            ("exterior_sill", json!(cx.toggle(OUTSIDE_SILL))),
            ("inner_sill_projection", json!(metres(INNER_PROJECTION))),
            ("outer_sill_projection", json!(metres(OUTER_PROJECTION))),
            ("opening_angle", json!(cx.number(PLAN_ANGLE))),
        ],
    ));
    choices
}

/// Where the answer, or the pointer, puts the window: the wall nearest, how far along it, and
/// which way it faces.
pub(super) fn host(cx: &Context<'_>, size: &DoorSize) -> Option<Host> {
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
    use curva_architecture::settings::current_parameters;
    use curva_architecture::windows::WINDOW_TYPE;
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
    fn a_window_kind_fixed_places_a_fixed_window() {
        let mut doc = with_wall();
        run(&mut doc, &["window", "kind", "fixed", "2000,300"]);
        let window = doc.state().objects.last().unwrap().id;
        assert_eq!(doc.opo_object(window).unwrap().opo_type, "window-fixed");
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
    fn a_window_aligned_left_or_right_starts_or_ends_at_its_point() {
        let mut doc = with_wall();
        // The default width is 1200 (main's TYPE_SIZE): half of it is 600.
        run(&mut doc, &["window", "horizontal", "left", "2000,300"]);
        assert_eq!(host(&doc).distance, 2600.0);
        let mut doc = with_wall();
        run(&mut doc, &["window", "horizontal", "right", "2000,300"]);
        assert_eq!(host(&doc).distance, 1400.0);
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

    #[test]
    fn a_new_window_keeps_the_bundled_objects_sill_and_projection_defaults() {
        let mut doc = with_wall();
        run(&mut doc, &["window", "2000,300"]);
        let window = last(&doc);
        let object = current_parameters(WINDOW_TYPE);
        for name in [
            "interior_sill",
            "exterior_sill",
            "inner_sill_projection",
            "outer_sill_projection",
        ] {
            let default = object
                .iter()
                .find(|p| p.name == name)
                .unwrap_or_else(|| panic!("{name} in the object"))
                .default
                .clone();
            // Untouched, the window keeps no value of its own, so it has the object's default.
            let got = window
                .values
                .get(name)
                .cloned()
                .unwrap_or_else(|| default.clone());
            assert_eq!(got, default, "{name}");
        }
    }
}
