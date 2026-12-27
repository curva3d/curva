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

use super::opening::{aligned_distance, base_mm};
use super::opening_check::check_opening;
use super::opening_run::{curve_points, finish, run_curves};
use crate::Message;
use crate::commands::arguments::refuse_locked;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{WallPick, door_preview, wall_near};
use curva_architecture::doors::{DOOR_TYPE, DoorSize};
use curva_architecture::kinds;
use curva_architecture::library_inputs;
use curva_architecture::library_versions;
use curva_document::Shape;
use curva_document::named_sizes::SizeKind;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_kernel::Point;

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
/// Each closed upright curve picked gives a door of its shape.
const FROM_CURVES: &str = "FromCurves";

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
        OptionDef::distance(WIDTH, TYPE_SIZE[0], false),
        OptionDef::distance(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::name(HINGE, "Left"),
        OptionDef::name(OPENS, "In"),
        OptionDef::name(HORIZONTAL, "Centre"),
        OptionDef::name(TOP, "Flat"),
        OptionDef::name(FRAME, "Wrap around"),
        OptionDef::name(GLAZING, "None"),
        OptionDef::mode(FROM_CURVES),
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

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(FROM_CURVES) {
            return vec![StepDef::objects("prompt.door.curves").curves()];
        }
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
            FROM_CURVES,
        ];
        vec![StepDef::point_or_number("prompt.door.place").offering(offered)]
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
        let opo_type = size.opo_type.as_deref().unwrap_or(DOOR_TYPE);
        crate::commands::arguments::refuse_locked(cx, &[host.wall])?;
        check_opening(cx, &host, opo_type, &size, &[])?;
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
        // A door of another kind is that kind's own object.
        opo_type: (opo_type != DOOR_TYPE).then(|| opo_type.to_owned()),
        // A new door is the newest version, with the choices the options make.
        choices: library_inputs::picked_values(opo_type, &picks(cx)),
        version: Some(library_versions::CURRENT.to_owned()),
        ..DoorSize::default()
    }
}

/// `FromCurves`: a door of each closed upright curve picked, at its place along the nearest wall, on
/// the floor or on its base. A curve that cannot be a door is left out and the message says why; the
/// others still go in.
fn from_curves(cx: &Context<'_>) -> Result<Made, Message> {
    if cx.previewing {
        return Ok(Made::default());
    }
    let ids = crate::commands::arguments::objects(cx, 0);
    if ids.is_empty() {
        return Err(Message::new("error.door.no_curves"));
    }
    let unit = cx.doc.state().unit.millimetres();
    let run = run_curves(cx, ids, |cx, id, made| one_door(cx, id, unit, made));
    finish(run, "done.door.curves", "error.door.curves")
}

/// The door one curve picked makes, and whether it is only a rectangle around the curve; or the key of
/// the reason it cannot be one. `made` holds the openings this run has made so far.
fn one_door(
    cx: &Context<'_>,
    id: u64,
    unit: f64,
    made: &[Shape],
) -> Result<(Shape, bool), &'static str> {
    let points = curve_points(cx, id).ok_or("error.curve.not_curve")?;
    let (door, host, size, rectangle) = from_curve(cx, &points, unit)?;
    refuse_locked(cx, &[host.wall]).map_err(|refusal| refusal.key)?;
    check_opening(cx, &host, DOOR_TYPE, &size, made).map_err(|refusal| refusal.key)?;
    Ok((Shape::Opo(door), rectangle))
}

/// One curve as a door: its door, its host, its size, and whether it is only a rectangle around the
/// curve. Or the reason it cannot be one.
fn from_curve(
    cx: &Context<'_>,
    points: &[Point],
    unit: f64,
) -> Result<(OpoObject, Host, DoorSize, bool), &'static str> {
    let outline = curve_outline(cx, points, unit)?;
    if outline.round && !outline.rectangle {
        return Err("error.door.round");
    }
    let mut size = size(cx);
    size.width = Some(outline.width * unit);
    size.height = Some(outline.height * unit);
    let host = host_at(cx, outline.at, None, &size).ok_or("error.curve.no_wall")?;
    // Its foot is on the wall's floor, or on its base, which the door builder lifts it to.
    let above = (outline.low - outline.floor) * unit;
    if above.abs() > 0.5 && (above - base_mm(cx, host.wall)).abs() > 0.5 {
        return Err("error.curve.not_on_floor");
    }
    // A Kind is set for the floor: a door of a Kind on its base alone is refused.
    if size.opo_type.is_some() && above.abs() > 0.5 {
        return Err("error.door.kind_not_floor");
    }
    let mut door = OpoObject::new(DOOR_TYPE).hosted(host);
    door.values = size.values();
    Ok((door, host, size, !outline.rectangle))
}

/// A curve picked for an opening, as its outline: its size in model units, its lowest point and the
/// floor of the wall it stands along, the place to put it on the wall, and whether its points lie on
/// its bounding rectangle (or on the ellipse inside it). A curve that cannot stand for an opening is
/// refused with the reason.
pub(super) struct Outline {
    pub width: f64,
    pub height: f64,
    pub low: f64,
    pub floor: f64,
    pub at: Point,
    pub rectangle: bool,
    pub round: bool,
}

pub(super) fn curve_outline(
    cx: &Context<'_>,
    points: &[Point],
    unit: f64,
) -> Result<Outline, &'static str> {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Err("error.curve.not_curve");
    };
    // Closed: its ends meet.
    if (first[0] - last[0]).hypot(first[1] - last[1]) > 1e-6 || (first[2] - last[2]).abs() > 1e-6 {
        return Err("error.curve.not_closed");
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
        return Err("error.curve.flat");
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
        return Err("error.curve.not_upright");
    }
    let (ux, uy) = (dx / width, dy / width);
    if points
        .iter()
        .any(|p| ((p[0] - a[0]) * uy - (p[1] - a[1]) * ux).abs() > 1e-4 * width.max(height))
    {
        return Err("error.curve.not_upright");
    }
    // Along its wall: its footprint runs the way the wall does, within about ten degrees.
    let at = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, low[2]];
    let pick = wall_near(cx.doc, at, REACH / unit).ok_or("error.curve.no_wall")?;
    let path = cx
        .doc
        .opo_object(pick.wall)
        .and_then(|wall| wall.inputs.get(PATH))
        .ok_or("error.curve.no_wall")?;
    let (Some(w0), Some(w1)) = (path.first(), path.last()) else {
        return Err("error.curve.no_wall");
    };
    let (wx, wy) = (w1[0] - w0[0], w1[1] - w0[1]);
    let wall_length = wx.hypot(wy);
    if wall_length <= 1e-9 || (ux * wy - uy * wx).abs() / wall_length > 0.1736 {
        return Err("error.curve.not_along_wall");
    }
    let (rectangle, round) = outline_shape(points, a, (ux, uy), (width, height), (low[2], high[2]));
    Ok(Outline {
        width,
        height,
        low: low[2],
        floor: w0[2],
        at,
        rectangle,
        round,
    })
}

/// Whether the curve's points lie on its bounding rectangle, and whether they lie on the ellipse
/// inside it, in the curve's own plane. `a` is the end of its width, `dir` the unit direction of the
/// width, `size` its width and height, and `heights` its lowest and highest points.
fn outline_shape(
    points: &[Point],
    a: Point,
    dir: (f64, f64),
    size: (f64, f64),
    heights: (f64, f64),
) -> (bool, bool) {
    let (width, height) = size;
    let (low, high) = heights;
    let project = |p: &Point| ((p[0] - a[0]) * dir.0 + (p[1] - a[1]) * dir.1, p[2]);
    let tolerance = 0.01 * width.max(height);
    let rectangle = points.iter().all(|p| {
        let (u, z) = project(p);
        [
            u.abs(),
            (u - width).abs(),
            (z - low).abs(),
            (z - high).abs(),
        ]
        .into_iter()
        .fold(f64::INFINITY, f64::min)
            <= tolerance
    });
    let round = points.iter().all(|p| {
        let (u, z) = project(p);
        let x = (u - width / 2.0) / (width / 2.0);
        let y = (z - (low + high) / 2.0) / (height / 2.0);
        (x * x + y * y - 1.0).abs() <= 0.05
    });
    (rectangle, round)
}

/// Where the answer, or the pointer, puts the door: the wall nearest, how far along it, and
/// which way it hinges and opens.
fn host(cx: &Context<'_>, size: &DoorSize) -> Option<Host> {
    let (at, typed) = match cx.values.first() {
        Some(Value::Point(p)) => (*p, None),
        Some(Value::Number(n)) => (cx.cursor()?, Some(*n)),
        _ => (cx.cursor()?, None),
    };
    host_at(cx, at, typed, size)
}

/// The host for a door at `at` on the nearest wall, `typed` from its nearer end.
fn host_at(cx: &Context<'_>, at: Point, typed: Option<f64>, size: &DoorSize) -> Option<Host> {
    let unit = cx.doc.state().unit.millimetres();
    let reach = REACH / unit;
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
}

#[cfg(test)]
mod opening_tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn doors_side_by_side_that_only_touch_are_allowed() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        run(&mut doc, &["door", "2000,300"]);
        // Both are 900 wide: the second starts where the first ends.
        run(&mut doc, &["door", "2900,300"]);
        assert_eq!(doc.state().objects.len(), 3, "wall and both doors");
    }
}

#[cfg(test)]
mod from_curves_tests {
    use super::{DOOR_TYPE, Point};
    use crate::Processor;
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use curva_kernel::Curve;

    /// A document with a wall along x from 0 to 5000, on the ground or on a floor of the given height.
    fn wall_on(floor: Option<f64>) -> Document {
        let mut doc = Document::default();
        if let Some(elevation) = floor {
            let level = doc.add_level("Floor", elevation).expect("a level");
            doc.set_current_level(level);
        }
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        doc
    }

    /// A closed upright rectangle in the wall's plane (y = 0), from x0 to x1 and z0 to z1, in mm.
    fn upright(doc: &mut Document, x0: f64, x1: f64, z0: f64, z1: f64) -> u64 {
        let points: Vec<Point> = vec![
            [x0, 0.0, z0],
            [x1, 0.0, z0],
            [x1, 0.0, z1],
            [x0, 0.0, z1],
            [x0, 0.0, z0],
        ];
        doc.add(Curve::polyline(points, false).expect("a curve"))
    }

    fn doors(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|d| d.opo_type == DOOR_TYPE)
            .cloned()
            .collect()
    }

    /// Picks the curves with the door's FromCurves and returns the processor's log.
    fn from_curves(doc: &mut Document, curves: &[u64]) -> Vec<String> {
        let mut processor = Processor::default();
        processor.submit(doc, "door");
        processor.submit(doc, "fromcurves");
        doc.select(curves);
        processor.submit(doc, "");
        processor.log().to_vec()
    }

    fn number(door: &OpoObject, key: &str) -> f64 {
        door.values
            .get(key)
            .and_then(|v| v.as_f64())
            .unwrap_or(f64::NAN)
    }

    #[test]
    fn an_upright_curve_on_the_ground_floor_is_a_door_of_its_size() {
        let mut doc = wall_on(None);
        let curve = upright(&mut doc, 1000.0, 1900.0, 0.0, 2100.0);
        from_curves(&mut doc, &[curve]);
        let made = doors(&doc);
        assert_eq!(made.len(), 1, "one door for one curve");
        assert!(
            (number(&made[0], "nominal_width") - 0.9).abs() < 1e-6,
            "width 0.9 m"
        );
        assert!(
            (number(&made[0], "nominal_height") - 2.1).abs() < 1e-6,
            "height 2.1 m"
        );
    }

    #[test]
    fn an_upright_curve_on_a_floor_above_is_a_door_on_that_floor() {
        let mut doc = wall_on(Some(3000.0));
        let curve = upright(&mut doc, 1000.0, 1900.0, 3000.0, 5100.0);
        from_curves(&mut doc, &[curve]);
        assert_eq!(doors(&doc).len(), 1, "one door on the floor above");
    }

    #[test]
    fn an_upright_curve_on_the_wall_base_is_a_door_lifted_to_it() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "baseoffset", "500", "0,0", "5000,0", ""],
        );
        let curve = upright(&mut doc, 1000.0, 1900.0, 500.0, 2600.0);
        from_curves(&mut doc, &[curve]);
        assert_eq!(doors(&doc).len(), 1, "one door on the wall's base");
    }

    #[test]
    fn a_curve_standing_above_its_floor_is_refused_and_says_why() {
        let mut doc = wall_on(None);
        let curve = upright(&mut doc, 1000.0, 1900.0, 300.0, 2400.0);
        let log = from_curves(&mut doc, &[curve]);
        assert!(doors(&doc).is_empty(), "no door off the floor");
        assert!(log.iter().any(|l| l.contains("floor")), "{log:?}");
    }

    #[test]
    fn a_bad_curve_is_left_out_and_the_others_still_go_in() {
        let mut doc = wall_on(None);
        let good = upright(&mut doc, 1000.0, 1900.0, 0.0, 2100.0);
        let bad = upright(&mut doc, 3000.0, 3900.0, 300.0, 2400.0);
        let log = from_curves(&mut doc, &[bad, good]);
        assert_eq!(doors(&doc).len(), 1, "the good curve makes its door");
        assert!(
            log.iter().any(|l| l.contains("not on the floor")),
            "{log:?}"
        );
    }

    #[test]
    fn of_two_overlapping_curves_the_first_wins_and_the_later_is_left_out() {
        let mut doc = wall_on(None);
        let first = upright(&mut doc, 1000.0, 1900.0, 0.0, 2100.0);
        let second = upright(&mut doc, 1500.0, 2400.0, 0.0, 2100.0);
        let log = from_curves(&mut doc, &[first, second]);
        assert_eq!(doors(&doc).len(), 1, "one door");
        assert!(
            log.iter().any(|l| l.contains("already in that place")),
            "{log:?}"
        );
    }

    #[test]
    fn a_door_kind_on_a_curve_on_the_base_is_refused_and_says_why() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "baseoffset", "500", "0,0", "5000,0", ""],
        );
        let curve = upright(&mut doc, 1000.0, 1900.0, 500.0, 2600.0);
        let before = doc.state().objects.len();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "door");
        processor.submit(&mut doc, "kind");
        processor.submit(&mut doc, "double");
        processor.submit(&mut doc, "fromcurves");
        doc.select(&[curve]);
        processor.submit(&mut doc, "");
        assert_eq!(doc.state().objects.len(), before, "no door of that Kind");
        assert!(
            processor.log().iter().any(|l| l.contains("floor")),
            "{:?}",
            processor.log()
        );
    }
}
