//! `Window` (spec `docs/specs/windows.md`): move over a wall and the window follows the pointer
//! along it, already cut in; a click places it. A typed number places it that far from the nearer
//! end of the wall under the pointer. It faces the side of the wall the pointer is on, `Flip` the
//! other side. Options: `Width`, `Height` and `Sill` (above the wall's base), `Panels` side by
//! side, `Opens` (how they open) and `Hinge`.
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
const HINGE: &str = "Hinge";
const FLIP: &str = "Flip";
/// Each closed upright curve picked gives a window of its shape.
const FROM_CURVES: &str = "FromCurves";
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
        OptionDef::name(KIND, "Casement"),
        OptionDef::name(SIZE, OTHER),
        OptionDef::distance(WIDTH, TYPE_SIZE[0], false),
        OptionDef::distance(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::distance(SILL, TYPE_SIZE[2], true),
        OptionDef::whole(PANELS, TYPE_PANELS, 1, 3),
        OptionDef::name(OPENS, "Side"),
        OptionDef::name(HORIZONTAL, "Centre"),
        OptionDef::name(HINGE, "Left"),
        OptionDef::toggle(FLIP, false),
        OptionDef::name(SHAPE, "Rectangle"),
        OptionDef::mode(FROM_CURVES),
    ];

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
            KIND, SIZE, WIDTH, HEIGHT, SILL, PANELS, OPENS, HINGE, HORIZONTAL, FLIP, SHAPE,
            FROM_CURVES,
        ];
        vec![StepDef::point_or_number("prompt.window.place").offering(offered)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(FROM_CURVES) {
            return from_curves(cx);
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

/// Where the answer, or the pointer, puts the window: the wall nearest, how far along it, and
/// which way it faces.
pub(super) fn host(cx: &Context<'_>, size: &DoorSize) -> Option<Host> {
    let (at, typed) = match cx.values.first() {
        Some(Value::Point(p)) => (*p, None),
        Some(Value::Number(n)) => (cx.cursor()?, Some(*n)),
        _ => (cx.cursor()?, None),
    };
    host_at(cx, at, typed, size)
}

/// The host for a window at `at` on the nearest wall, `typed` from its nearer end (or along it).
fn host_at(cx: &Context<'_>, at: Point, typed: Option<f64>, size: &DoorSize) -> Option<Host> {
    let unit = cx.doc.state().unit.millimetres();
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

/// `FromCurves`: a window of each closed upright curve picked, at its place along the nearest wall.
/// Its width and height are the curve's, and its sill is its lowest point above the wall's floor, as
/// a window's sill is above its wall's base. A curve that cannot be a window is left out and the
/// message says why. A curve that is neither a rectangle nor round is made as a rectangle around it.
fn from_curves(cx: &Context<'_>) -> Result<Made, Message> {
    if cx.previewing {
        return Ok(Made::default());
    }
    let ids = objects(cx, 0);
    if ids.is_empty() {
        return Err(Message::new("error.window.no_curves"));
    }
    let unit = cx.doc.state().unit.millimetres();
    let mut made = Made::default();
    let mut reasons: Vec<&'static str> = Vec::new();
    let mut as_rectangles = 0;
    for &id in ids {
        let points = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .and_then(|curve| curve.sample().ok());
        let Some(points) = points else {
            reasons.push("not a curve");
            continue;
        };
        match from_curve(cx, &points, unit) {
            Ok((window, host, size, rectangle)) => {
                crate::commands::arguments::refuse_locked(cx, &[host.wall])?;
                super::door::check_opening(cx, &host, WINDOW_TYPE, &size)?;
                if rectangle {
                    as_rectangles += 1;
                }
                made.add.push(Shape::Opo(window));
            }
            Err(reason) => reasons.push(reason),
        }
    }
    if made.add.is_empty() {
        return Err(Message::with(
            "error.window.curves",
            vec![reasons.join("; ")],
        ));
    }
    let left = if reasons.is_empty() {
        String::new()
    } else {
        format!(
            ", {} curves left out: {}",
            reasons.len(),
            reasons.join("; ")
        )
    };
    let rectangles = if as_rectangles > 0 {
        format!(" {as_rectangles} curves made as rectangles: neither a rectangle nor round.")
    } else {
        String::new()
    };
    made.message = Some(Message::with(
        "done.window.curves",
        vec![made.add.len().to_string(), left, rectangles],
    ));
    Ok(made)
}

/// One curve as a window: its window, its host, its size, and whether it is only a rectangle around
/// the curve. Or the reason it cannot be one.
fn from_curve(
    cx: &Context<'_>,
    points: &[Point],
    unit: f64,
) -> Result<(OpoObject, Host, DoorSize, bool), &'static str> {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Err("not a curve");
    };
    // Closed: its ends meet.
    if (first[0] - last[0]).hypot(first[1] - last[1]) > 1e-6 || (first[2] - last[2]).abs() > 1e-6 {
        return Err("not closed");
    }
    let (mut low, mut high) = (first, first);
    for p in points {
        for k in 0..3 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    let height = high[2] - low[2];
    if height <= 1e-9 {
        return Err("flat");
    }
    // Upright: its footprint on the ground is a line, so the plane it stands in is vertical.
    let farthest = |from: Point| -> Point {
        let mut best = from;
        let mut best_distance = -1.0;
        for p in points {
            let d = (p[0] - from[0]).hypot(p[1] - from[1]);
            if d > best_distance {
                best_distance = d;
                best = *p;
            }
        }
        best
    };
    let a = farthest(first);
    let b = farthest(a);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let width = dx.hypot(dy);
    if width <= 1e-9 {
        return Err("not upright");
    }
    let (ux, uy) = (dx / width, dy / width);
    if points
        .iter()
        .any(|p| ((p[0] - a[0]) * uy - (p[1] - a[1]) * ux).abs() > 1e-4 * width.max(height))
    {
        return Err("not upright");
    }
    // Along its wall: its footprint runs the way the wall does, within about ten degrees.
    let at = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, low[2]];
    let Some(pick) = wall_near(cx.doc, at, REACH / unit) else {
        return Err("no wall near it");
    };
    let path = cx
        .doc
        .opo_object(pick.wall)
        .and_then(|wall| wall.inputs.get(PATH))
        .ok_or("no wall near it")?;
    let (Some(w0), Some(w1)) = (path.first(), path.last()) else {
        return Err("no wall near it");
    };
    let (wx, wy) = (w1[0] - w0[0], w1[1] - w0[1]);
    let wall_length = wx.hypot(wy);
    if wall_length <= 1e-9 || (ux * wy - uy * wx).abs() / wall_length > 0.1736 {
        return Err("not along its wall");
    }
    // Its sill, above the wall's floor, in millimetres; a curve below the floor is no window.
    let sill = low[2] - w0[2];
    if sill < -1e-9 {
        return Err("below its wall's floor");
    }
    // Rectangle or round, by where the curve's points lie in its own plane.
    let project = |p: &Point| ((p[0] - a[0]) * ux + (p[1] - a[1]) * uy, p[2]);
    let tolerance = 0.01 * width.max(height);
    let rectangle = points.iter().all(|p| {
        let (u, z) = project(p);
        [
            u.abs(),
            (u - width).abs(),
            (z - low[2]).abs(),
            (z - high[2]).abs(),
        ]
        .into_iter()
        .fold(f64::INFINITY, f64::min)
            <= tolerance
    });
    let round = !rectangle
        && points.iter().all(|p| {
            let (u, z) = project(p);
            let x = (u - width / 2.0) / (width / 2.0);
            let y = (z - (low[2] + high[2]) / 2.0) / (height / 2.0);
            (x * x + y * y - 1.0).abs() <= 0.05
        });
    let shape = if round { "round" } else { "rectangle" };
    let mut size = size(cx);
    size.width = Some(width * unit);
    size.height = Some(height * unit);
    if let Kind::Window(window) = &mut size.kind {
        window.sill = Some(sill * unit);
    }
    size.choices =
        library_inputs::picked_values(WINDOW_TYPE, &[("outline_mode", shape.to_owned())]);
    let at = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, low[2]];
    let host = host_at(cx, at, None, &size).ok_or("no wall near it")?;
    let mut window = OpoObject::new(WINDOW_TYPE).hosted(host);
    window.values = size.values();
    Ok((window, host, size, !rectangle && !round))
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
        run(&mut doc, &["window", "horizontal", "left", "2000,300"]);
        assert_eq!(host(&doc).distance, 2450.0);
        let mut doc = with_wall();
        run(&mut doc, &["window", "horizontal", "right", "2000,300"]);
        assert_eq!(host(&doc).distance, 1550.0);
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
}

#[cfg(test)]
mod opening_tests {
    use crate::commands::run;
    use curva_document::Document;

    /// A wall 5000 long, along x, and a door in it at 2000.
    fn wall_with_door() -> Document {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        run(&mut doc, &["door", "2000,300"]);
        doc
    }

    #[test]
    fn a_window_over_a_door_is_allowed() {
        let mut doc = wall_with_door();
        // The door's head is at 2100; a window whose sill is 2100 only touches it.
        run(&mut doc, &["window", "sill", "2100", "2000,300"]);
        assert_eq!(doc.state().objects.len(), 3, "wall, door and window");
    }

    #[test]
    fn a_window_overlapping_a_door_is_refused() {
        let mut doc = wall_with_door();
        let processor = run(&mut doc, &["window", "2000,300"]);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("already in that place")),
            "{:?}",
            processor.log()
        );
        assert_eq!(doc.state().objects.len(), 2, "the model stays as it was");
    }
}

#[cfg(test)]
mod from_curves_tests {
    use super::WINDOW_TYPE;
    use crate::Processor;
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use curva_kernel::Curve;

    /// A document with a wall along x from 0 to 5000 on the ground, or on a floor of the given height.
    fn wall_on(floor: Option<f64>) -> Document {
        let mut doc = Document::default();
        if let Some(elevation) = floor {
            let level = doc.add_level("Floor", elevation).expect("a level");
            doc.set_current_level(level);
        }
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        doc
    }

    /// A closed rectangle standing in the wall's plane (y = 0), from x0 to x1 and z0 to z1, in mm.
    fn upright(doc: &mut Document, x0: f64, x1: f64, z0: f64, z1: f64) -> u64 {
        let points = vec![
            [x0, 0.0, z0],
            [x1, 0.0, z0],
            [x1, 0.0, z1],
            [x0, 0.0, z1],
            [x0, 0.0, z0],
        ];
        doc.add(Curve::polyline(points, false).expect("a curve"))
    }

    /// The windows in the document, in order.
    fn windows(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|w| w.opo_type == WINDOW_TYPE)
            .cloned()
            .collect()
    }

    /// Picks the curves with the window's FromCurves and returns the processor's log.
    fn from_curves(doc: &mut Document, curves: &[u64]) -> Vec<String> {
        let mut processor = Processor::default();
        processor.submit(doc, "window");
        processor.submit(doc, "fromcurves");
        doc.select(curves);
        processor.submit(doc, "");
        processor.log().to_vec()
    }

    fn number(window: &OpoObject, key: &str) -> f64 {
        window
            .values
            .get(key)
            .and_then(|v| v.as_f64())
            .unwrap_or(f64::NAN)
    }

    #[test]
    fn an_upright_curve_on_the_ground_floor_is_a_window_with_its_size_and_sill() {
        let mut doc = wall_on(None);
        let curve = upright(&mut doc, 1000.0, 2000.0, 900.0, 2100.0);
        from_curves(&mut doc, &[curve]);
        let made = windows(&doc);
        assert_eq!(made.len(), 1, "one window for one curve");
        assert!((number(&made[0], "width") - 1.0).abs() < 1e-6, "width 1 m");
        assert!(
            (number(&made[0], "height") - 1.2).abs() < 1e-6,
            "height 1.2 m"
        );
        assert!(
            (number(&made[0], "sill_height") - 0.9).abs() < 1e-6,
            "sill 0.9 m above the floor"
        );
    }

    #[test]
    fn an_upright_curve_on_a_floor_above_has_its_sill_above_that_floor() {
        let mut doc = wall_on(Some(3000.0));
        let curve = upright(&mut doc, 1000.0, 2000.0, 3900.0, 5100.0);
        from_curves(&mut doc, &[curve]);
        let made = windows(&doc);
        assert_eq!(made.len(), 1, "one window on the floor above");
        assert!(
            (number(&made[0], "sill_height") - 0.9).abs() < 1e-6,
            "sill 0.9 m above the floor at 3 m, not 3.9 m above the ground"
        );
    }

    #[test]
    fn a_flat_curve_is_refused_and_says_why() {
        let mut doc = wall_on(None);
        let flat = doc.add(
            Curve::polyline(
                vec![
                    [1000.0, 0.0, 0.0],
                    [2000.0, 0.0, 0.0],
                    [2000.0, 1000.0, 0.0],
                    [1000.0, 1000.0, 0.0],
                    [1000.0, 0.0, 0.0],
                ],
                false,
            )
            .expect("a curve"),
        );
        let log = from_curves(&mut doc, &[flat]);
        assert!(windows(&doc).is_empty(), "no window for a flat curve");
        assert!(log.iter().any(|l| l.contains("flat")), "{log:?}");
    }
}
