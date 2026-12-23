//! The openings of a wall and the doors that fill them: each opening is a void cut from the wall,
//! and a door fills its opening with a leaf.

use super::*;

/// An opening's void and, when a door or window fills it, that. Returns the void, and the filling
/// with the name of its common property set.
pub(crate) fn write_opening(
    w: &mut Writer,
    ids: &mut Ids,
    wall: &Wall,
    opening: &Opening,
    context: u32,
    wall_placement: u32,
) -> (u32, Option<(u32, &'static str)>) {
    let frame = axis3(w, [opening.along, 0.0, opening.sill], [1.0, 0.0, 0.0]);
    let placement = local_placement(w, Some(wall_placement), frame);
    let thickness = wall.thickness + 2.0 * VOID_OVERHANG;
    let body = extruded_box(
        w,
        [opening.width / 2.0, 0.0],
        [opening.width, thickness],
        opening.height,
    );
    let shape = product_shape(w, context, body);
    let g = ids.next();
    let void = w.add(
        "IFCOPENINGELEMENT",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text("Opening".into()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Enum("OPENING"),
        ],
    );
    let filling = if let Some(window) = &opening.window {
        let written = write_window(w, ids, window, opening, context, placement);
        Some((written, "Pset_WindowCommon"))
    } else {
        opening.door.as_ref().map(|name| {
            let written = write_door(w, ids, name, opening, context, placement);
            (written, "Pset_DoorCommon")
        })
    };
    (void, filling)
}

/// A door filling an opening: a leaf as wide and high as the opening, centred on the wall's line.
pub(crate) fn write_door(
    w: &mut Writer,
    ids: &mut Ids,
    name: &str,
    opening: &Opening,
    context: u32,
    placement: u32,
) -> u32 {
    let body = extruded_box(
        w,
        [opening.width / 2.0, 0.0],
        [opening.width, DOOR_LEAF],
        opening.height,
    );
    let shape = product_shape(w, context, body);
    let g = ids.of_object(opening.object);
    let operation = if opening.hinge_left {
        "SINGLE_SWING_LEFT"
    } else {
        "SINGLE_SWING_RIGHT"
    };
    let door = w.add(
        "IFCDOOR",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Real(opening.height),
            Arg::Real(opening.width),
            Arg::Enum("DOOR"),
            Arg::Enum(operation),
            Arg::Nil,
        ],
    );
    // One door type per door, named after it: the same operation and no shared type yet.
    let door_type = type_object(
        w,
        ids,
        "IFCDOORTYPE",
        name,
        &[Arg::Enum("DOOR"), Arg::Enum(operation), Arg::Nil, Arg::Nil],
    );
    relate_by_type(w, ids, &[door], door_type);
    door
}
