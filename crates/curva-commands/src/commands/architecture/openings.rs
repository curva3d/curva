//! `Opening`, `OpeningFromCurves` and `OpeningArray` (spec `docs/specs/openings.md`, after
//! VisualARQ's `vaOpening` and `vaOpeningArray`), and what `Door` and `Window` share with them:
//! the pick of a wall, `Horizontal` and `Vertical` placement, `Alignment` in the wall and the
//! `FromCurves` commands.
//!
//! An opening is a void in a wall with nothing in it. Move over a wall and it follows the
//! pointer, cut in; a click places it. A typed number places it that far from the nearer end of
//! the wall. Options: `Width`, `Height`, `Sill` (above the wall's base), `Horizontal` (Left,
//! Center, Right: which part of the opening the pointer holds) and `Vertical` (Bottom, Top).

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::{WallPick, door_preview, wall_near};
use curva_architecture::doors::{DOOR_TYPE, DoorSize};
use curva_architecture::windows::{
    Kind, OPENING_TYPE, WINDOW_TYPE, Window as Shaped, layers_thickness, set_sill,
};
use curva_document::opo::{Host, OpoObject, PATH};
use curva_document::{Document, Shape};
use curva_kernel::Point;

pub(super) const WIDTH: &str = "Width";
pub(super) const HEIGHT: &str = "Height";
pub(super) const SILL: &str = "Sill";
pub(super) const HORIZONTAL: &str = "Horizontal";
pub(super) const VERTICAL: &str = "Vertical";
pub(super) const ALIGNMENT: &str = "Alignment";
pub(super) const OFFSET: &str = "Offset";

/// How far from a wall's drawn line, in millimetres, the pointer still picks it.
pub(super) const REACH: f64 = 1000.0;

/// The thickness of the library's default wall, in millimetres, for a wall with no layers of its
/// own.
const DEFAULT_THICKNESS: f64 = 230.0;

/// The depth of the casement window's frame, in millimetres, which `Alignment` flushes with a
/// face of the wall.
const FRAME_DEPTH: f64 = 80.0;

/// The names an option offers, as the command line takes them.
pub(super) fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|&name| name.to_owned()).collect()
}

/// The choices of the options these commands share, if `option` is one of them.
pub(super) fn shared_choices(option: &str) -> Option<Vec<String>> {
    match option {
        HORIZONTAL => Some(names(&["Left", "Center", "Right"])),
        VERTICAL => Some(names(&["Bottom", "Top"])),
        ALIGNMENT => Some(names(&["Interior", "Center", "Exterior"])),
        _ => None,
    }
}

/// A wall's path length in plan, in the model's unit.
pub(super) fn wall_length(doc: &Document, wall: u64) -> Option<f64> {
    let path: &Vec<Point> = doc.opo_object(wall)?.inputs.get(PATH)?;
    Some(
        path.windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum(),
    )
}

/// How thick a wall is, in millimetres: its layers added up, else the library's default.
fn wall_thickness(doc: &Document, wall: u64) -> f64 {
    doc.opo_object(wall)
        .and_then(|o| layers_thickness(&o.values))
        .unwrap_or(DEFAULT_THICKNESS)
}

/// Where the frame of a window stands across its wall (`reveal_offset`, millimetres, positive
/// towards the window's outside), from `Alignment` and `Offset`; `None` when it stands in the
/// wall's middle, as the type has it.
pub(super) fn frame_offset(cx: &Context<'_>, wall: u64) -> Option<f64> {
    let unit = cx.doc.state().unit.millimetres();
    let flush = (wall_thickness(cx.doc, wall) - FRAME_DEPTH) / 2.0;
    let side = match cx.name(ALIGNMENT).to_ascii_lowercase().as_str() {
        "interior" => -flush,
        "exterior" => flush,
        _ => 0.0,
    };
    let total = side + cx.number(OFFSET) * unit;
    (total.abs() > 1e-6).then_some(total)
}

/// The sill an option asks for, in millimetres, as the bottom of the opening: `Vertical` Top
/// takes the number as where the top is.
pub(super) fn sill_mm(cx: &Context<'_>, height_mm: f64) -> f64 {
    let unit = cx.doc.state().unit.millimetres();
    let given = cx.number(SILL) * unit;
    if cx.name(VERTICAL).eq_ignore_ascii_case("Top") {
        given - height_mm
    } else {
        given
    }
}

/// Where the answer, or the pointer, puts an opening `width` millimetres wide: the wall nearest
/// and how far along it the opening's middle is, in the model's unit. `Horizontal` says which part
/// of the opening the point is, seen from the side of the wall the pointer is on.
pub(super) fn place(cx: &Context<'_>, width: f64) -> Option<(WallPick, f64)> {
    let unit = cx.doc.state().unit.millimetres();
    let (at, typed) = match cx.values.first() {
        Some(Value::Point(p)) => (*p, None),
        Some(Value::Number(n)) => (cx.cursor()?, Some(*n)),
        _ => (cx.cursor()?, None),
    };
    let pick = wall_near(cx.doc, at, REACH / unit)?;
    let length = wall_length(cx.doc, pick.wall)?;
    let distance = match typed {
        // From the nearer end, as in Archicad and Revit.
        Some(n) if pick.distance <= length / 2.0 => n,
        Some(n) => length - n,
        None => pick.distance,
    };
    // Seen from the pointer's side, the path runs to the left when the pointer is on its left.
    let rightwards = if pick.left { -1.0 } else { 1.0 };
    let shift = match cx.name(HORIZONTAL).to_ascii_lowercase().as_str() {
        "left" => rightwards * width / 2.0 / unit,
        "right" => -rightwards * width / 2.0 / unit,
        _ => 0.0,
    };
    // Half its width from either end, so it stays whole in the wall.
    let half = (width / 2.0 + 50.0) / unit;
    let margin = half.min(length / 2.0);
    Some((pick, (distance + shift).clamp(margin, length - margin)))
}

/// The `Opening` command's recipe.
#[derive(Default)]
pub struct Opening;

/// The opening's own width, height and sill, in millimetres: the casement window's, whose void it
/// cuts.
const TYPE_SIZE: [f64; 3] = [1200.0, 1350.0, 900.0];

/// The cut depth an opening starts with, in millimetres: 0 is Auto, through the whole wall.
const CUT_DEPTH: &str = "CutDepth";

impl Recipe for Opening {
    const NAME: &'static str = "opening";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(WIDTH, TYPE_SIZE[0], false),
        OptionDef::distance(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::signed_distance(SILL, TYPE_SIZE[2]),
        OptionDef::name(HORIZONTAL, "Center"),
        OptionDef::name(VERTICAL, "Bottom"),
        OptionDef::name(ALIGNMENT, "Center"),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::distance(CUT_DEPTH, 0.0, true),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        shared_choices(option)
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let offered = &[
            WIDTH, HEIGHT, SILL, HORIZONTAL, VERTICAL, ALIGNMENT, OFFSET, CUT_DEPTH,
        ];
        vec![StepDef::point_or_number("prompt.opening.place").offering(offered)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut size = opening_size(cx);
        let width = size.width.unwrap_or(TYPE_SIZE[0]);
        let Some((pick, distance)) = place(cx, width) else {
            return if cx.previewing || cx.values.is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.door.no_wall"))
            };
        };
        // Alignment and Offset place the hole across its wall, as they place a window's frame.
        if let Kind::Opening(shaped) = &mut size.kind {
            shaped.offset = frame_offset(cx, pick.wall);
        }
        let host = Host {
            swing_flipped: !pick.left,
            ..Host::new(pick.wall, distance)
        };
        if cx.previewing {
            let add = door_preview(cx.doc, host.wall, host, size)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let mut opening = OpoObject::new(OPENING_TYPE).hosted(host);
        opening.values = size.values();
        Ok(Made {
            add: vec![Shape::Opo(opening)],
            message: Some(Message::new("done.opening")),
            ..Made::default()
        })
    }
}

/// The size the options ask for, in millimetres: only what differs from the type's.
fn opening_size(cx: &Context<'_>) -> DoorSize {
    let unit = cx.doc.state().unit.millimetres();
    let own = |mm: f64, of_type: f64| ((mm - of_type).abs() > 1e-6).then_some(mm);
    let height = cx.number(HEIGHT) * unit;
    DoorSize {
        width: own(cx.number(WIDTH) * unit, TYPE_SIZE[0]),
        height: own(height, TYPE_SIZE[1]),
        kind: Kind::Opening(Shaped {
            sill: own(sill_mm(cx, height), TYPE_SIZE[2]),
            ..Shaped::default()
        }),
        // Zero is Auto: the hole goes through the whole wall.
        cut_depth: Some(cx.number(CUT_DEPTH) * unit).filter(|depth| depth.abs() > 1e-6),
        ..DoorSize::default()
    }
}

/// What `FromCurves` makes.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Made3 {
    Opening,
    Door,
    Window,
}

/// The openings, doors or windows that fit closed curves lying in a wall's plane: each curve's
/// bounding rectangle gives the width, height and sill, and the wall nearest its middle holds it.
/// A curve that is not closed or has no wall near is left. Curves that are not rectangles take
/// their bounding rectangle: shaped openings wait for OPO (opo-format/library#153).
pub(super) fn from_curves(cx: &Context<'_>, what: Made3) -> Result<Made, Message> {
    let unit = cx.doc.state().unit.millimetres();
    let mut add = Vec::new();
    let mut used = Vec::new();
    for &id in objects(cx, 0) {
        let Some(shape) = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| &o.shape)
        else {
            continue;
        };
        if !shape
            .curve()
            .is_some_and(|c| c.is_closed().unwrap_or(false))
        {
            continue;
        }
        let Some((lo, hi)) = shape.bounds() else {
            continue;
        };
        let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, 0.0];
        let Some(pick) = wall_near(cx.doc, middle, REACH / unit) else {
            continue;
        };
        let base = cx
            .doc
            .opo_object(pick.wall)
            .and_then(|o| o.inputs.get(PATH))
            .and_then(|p| p.first())
            .map_or(0.0, |p| p[2]);
        let width = (hi[0] - lo[0]).hypot(hi[1] - lo[1]) * unit;
        let height = (hi[2] - lo[2]) * unit;
        if width <= 1.0 || height <= 1.0 {
            continue;
        }
        let sill = (lo[2] - base) * unit;
        let host = Host {
            swing_flipped: !pick.left,
            ..Host::new(pick.wall, pick.distance)
        };
        let (opo_type, kind) = match what {
            Made3::Opening => (
                OPENING_TYPE,
                Kind::Opening(Shaped {
                    sill: Some(sill),
                    ..Shaped::default()
                }),
            ),
            Made3::Window => (
                WINDOW_TYPE,
                Kind::Window(Shaped {
                    sill: Some(sill),
                    ..Shaped::default()
                }),
            ),
            Made3::Door => (DOOR_TYPE, Kind::Door),
        };
        let mut object = OpoObject::new(opo_type).hosted(host);
        object.values = DoorSize {
            width: Some(width),
            height: Some(height),
            kind,
            ..DoorSize::default()
        }
        .values();
        add.push(Shape::Opo(object));
        used.push(id);
    }
    if add.is_empty() {
        return if objects(cx, 0).is_empty() {
            Ok(Made::default())
        } else {
            Err(Message::new("error.openingfromcurves.none"))
        };
    }
    let mut made = Made {
        add,
        message: Some(Message::new("done.openingfromcurves")),
        ..Made::default()
    };
    if cx.toggle(DELETE_INPUT) && !cx.previewing {
        made.remove = used;
    }
    Ok(made)
}

pub(super) const DELETE_INPUT: &str = "DeleteInput";

macro_rules! from_curves_recipe {
    ($name:ident, $command:literal, $what:expr, $prompt:literal) => {
        /// `FromCurves` for this kind of opening.
        #[derive(Default)]
        pub struct $name;

        impl Recipe for $name {
            const NAME: &'static str = $command;
            const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(DELETE_INPUT, false)];

            fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
                vec![StepDef::objects($prompt).curves().offering(&[DELETE_INPUT])]
            }

            fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
                from_curves(cx, $what)
            }
        }
    };
}

from_curves_recipe!(
    OpeningFromCurves,
    "openingfromcurves",
    Made3::Opening,
    "prompt.openingfromcurves.curves"
);
from_curves_recipe!(
    DoorFromCurves,
    "doorfromcurves",
    Made3::Door,
    "prompt.openingfromcurves.curves"
);
from_curves_recipe!(
    WindowFromCurves,
    "windowfromcurves",
    Made3::Window,
    "prompt.openingfromcurves.curves"
);

const COUNT_PATH: &str = "CountAlongPath";
const COUNT_ELEVATION: &str = "CountAlongElevation";
const SPACING_PATH: &str = "SpacingAlongPath";
const SPACING_ELEVATION: &str = "SpacingAlongElevation";

/// `OpeningArray`: copies of the picked doors, windows and openings of one wall in a grid, along
/// the wall and up its face. Copies that would not fit in the wall are left out; doors stand on
/// the floor, so they are copied along the wall only.
#[derive(Default)]
pub struct OpeningArray;

impl Recipe for OpeningArray {
    const NAME: &'static str = "openingarray";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::whole(COUNT_PATH, 3, 1, 200),
        OptionDef::whole(COUNT_ELEVATION, 1, 1, 50),
        OptionDef::signed_distance(SPACING_PATH, 1500.0),
        OptionDef::signed_distance(SPACING_ELEVATION, 1500.0),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.openingarray.openings").offering(&[
            COUNT_PATH,
            COUNT_ELEVATION,
            SPACING_PATH,
            SPACING_ELEVATION,
        ])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let unit = cx.doc.state().unit.millimetres();
        let sources: Vec<(&OpoObject, Host)> = objects(cx, 0)
            .iter()
            .filter_map(|&id| cx.doc.opo_object(id))
            .filter(|o| curva_architecture::doors::is_opening(&o.opo_type))
            .filter_map(|o| Some((o, o.host?)))
            .collect();
        if sources.is_empty() {
            return if objects(cx, 0).is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.openingarray.none"))
            };
        }
        if sources.iter().any(|(_, h)| h.wall != sources[0].1.wall) {
            return Err(Message::new("error.openingarray.walls"));
        }
        let (along, up) = (
            cx.number(COUNT_PATH).round() as u32,
            cx.number(COUNT_ELEVATION).round() as u32,
        );
        let (step_along, step_up) = (cx.number(SPACING_PATH), cx.number(SPACING_ELEVATION));
        let length = wall_length(cx.doc, sources[0].1.wall).unwrap_or(0.0);
        let mut add = Vec::new();
        for (source, host) in &sources {
            let size = DoorSize::of(&source.opo_type, &source.values);
            let width = size.width.unwrap_or(match source.opo_type.as_str() {
                DOOR_TYPE => curva_architecture::doors::FIT_WIDTH_MM,
                _ => curva_architecture::windows::FIT_WIDTH_MM,
            });
            let is_door = source.opo_type == DOOR_TYPE;
            let sill = match size.kind {
                Kind::Window(w) | Kind::Opening(w) => w.sill.unwrap_or(TYPE_SIZE[2]),
                Kind::Door => 0.0,
            };
            for row in 0..if is_door { 1 } else { up } {
                for column in 0..along {
                    if row == 0 && column == 0 {
                        continue;
                    }
                    let distance = host.distance + f64::from(column) * step_along;
                    let half = width / 2.0 / unit;
                    if distance - half < 0.0 || distance + half > length {
                        continue;
                    }
                    let mut copy = (*source).clone();
                    copy.built = None;
                    copy.host = Some(Host {
                        distance,
                        at: None,
                        ..*host
                    });
                    if row > 0 {
                        let raised = sill + f64::from(row) * step_up * unit;
                        set_sill(&mut copy.values, raised);
                    }
                    add.push(Shape::Opo(copy));
                }
            }
        }
        Ok(Made {
            add,
            message: Some(Message::new("done.openingarray")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
#[path = "openings_tests.rs"]
mod tests;
