//! Whether an opening can go where it is asked for on its wall: wider than the wall, or overlapping a
//! door, a window or a niche already in it, along the wall and in height. Touching edges do not
//! overlap, so a window may sit over a door and two may sit side by side. The openings a run has
//! made so far count too, so the first of two overlapping curves wins.

use crate::Message;
use crate::recipe::Context;
use curva_architecture::doors::DoorSize;
use curva_architecture::kinds;
use curva_document::Document;
use curva_document::Shape;
use curva_document::opo::{Host, OpoObject, PATH};
use serde_json::{Map, Value};

/// A door's nominal width, height and sill above its wall's base, in millimetres.
const DOOR_NOMINAL: [f64; 3] = [900.0, 2100.0, 0.0];
/// A window's nominal width, height and sill above its wall's base, in millimetres.
const WINDOW_NOMINAL: [f64; 3] = [1200.0, 1350.0, 900.0];
/// The slack allowed at each end, in the model's unit, so that edges that meet are not overlap.
const TOLERANCE: f64 = 1e-6;

/// The span an opening takes up in its wall, in millimetres: its width, its sill and its head.
#[derive(Clone, Copy, Debug)]
struct Span {
    width: f64,
    sill: f64,
    head: f64,
}

/// The span of an opening of `opo_type` with these values, which keep their sizes in metres. A value
/// that is not kept takes the type's nominal one.
fn span_of(opo_type: &str, values: &Map<String, Value>) -> Span {
    let nominal = if kinds::is_window_type(opo_type) {
        WINDOW_NOMINAL
    } else {
        DOOR_NOMINAL
    };
    let mm = |names: &[&str], fallback: f64| {
        names
            .iter()
            .find_map(|name| values.get(*name).and_then(Value::as_f64))
            .map_or(fallback, |metres| metres * 1000.0)
    };
    let width = mm(&["width", "nominal_width"], nominal[0]);
    let height = mm(&["height", "nominal_height"], nominal[1]);
    let sill = mm(&["sill_height"], nominal[2]);
    Span {
        width,
        sill,
        head: sill + height,
    }
}

/// The length of a wall's path in the model's unit, if it has one.
fn wall_length(doc: &Document, wall: u64) -> Option<f64> {
    let path = doc.opo_object(wall)?.inputs.get(PATH)?;
    Some(
        path.windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum(),
    )
}

/// Refuses an opening the wall cannot take: wider than the wall, or overlapping an opening already in
/// it or among `made` (the openings this run has made so far). The reason is a message key.
///
/// # Errors
///
/// `error.opening.too_wide` or `error.opening.clash`, as the first fault found.
pub(super) fn check_opening(
    cx: &Context<'_>,
    host: &Host,
    opo_type: &str,
    size: &DoorSize,
    made: &[Shape],
) -> Result<(), Message> {
    let mut object = OpoObject::new(opo_type).hosted(*host);
    object.values = size.values();
    check_object(cx, &object, made)
}

/// The same check for an object already made in a wall, such as a niche: its span is read from its
/// values. An object that is not hosted has no fault.
///
/// # Errors
///
/// As [`check_opening`].
pub(super) fn check_object(
    cx: &Context<'_>,
    object: &OpoObject,
    made: &[Shape],
) -> Result<(), Message> {
    let Some(host) = object.host else {
        return Ok(());
    };
    let unit = cx.doc.state().unit.millimetres();
    let span = span_of(&object.opo_type, &object.values);
    if wall_length(cx.doc, host.wall).is_some_and(|length| span.width / unit > length + TOLERANCE) {
        return Err(Message::new("error.opening.too_wide"));
    }
    let clashes = |other: &OpoObject| {
        other.host.is_some_and(|there| {
            there.wall == host.wall && {
                let theirs = span_of(&other.opo_type, &other.values);
                let along = (host.distance - there.distance).abs()
                    < (span.width + theirs.width) / 2.0 / unit - TOLERANCE;
                let up = span.sill < theirs.head - TOLERANCE && theirs.sill < span.head - TOLERANCE;
                along && up
            }
        })
    };
    let standing = cx
        .doc
        .hosted_by(host.wall)
        .into_iter()
        .filter_map(|id| cx.doc.opo_object(id));
    let placed = made.iter().filter_map(|shape| match shape {
        Shape::Opo(other) => Some(other),
        _ => None,
    });
    if standing.chain(placed).any(clashes) {
        return Err(Message::new("error.opening.clash"));
    }
    Ok(())
}
