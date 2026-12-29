//! The writers of walls, their openings and their doors, and the box a door or window is made
//! of (moves only, from `lib.rs`; see `lib.rs` for the views that use them).

use super::*;

/// Writes each wall with its openings and doors. Returns the elements the storey contains: the
/// walls and the doors.
pub(crate) fn write_walls<'a>(
    w: &mut Writer,
    ids: &mut Ids,
    types: &mut Types<'a>,
    walls: &'a [Wall],
    contexts: Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    let mut contained = Vec::new();
    for wall in walls {
        let wall_type = *types
            .walls
            .entry(wall.type_name.as_str())
            .or_insert_with(|| {
                type_object(
                    w,
                    ids,
                    "IFCWALLTYPE",
                    &wall.type_name,
                    &[Arg::Enum("STANDARD")],
                )
            });
        if !wall.layers.is_empty() {
            types
                .layer_sets
                .entry(wall.type_name.as_str())
                .or_insert_with(|| layer_set(w, ids, &wall.type_name, wall_type, &wall.layers));
        }
        let (wall_id, wall_placement) =
            write_wall(w, ids, wall, wall_type, contexts, storey_placement);
        contained.push(wall_id);
        let flags: Vec<(&str, bool)> = [
            ("IsExternal", wall.is_external),
            ("LoadBearing", wall.load_bearing),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
        .collect();
        if !flags.is_empty() {
            property_set(w, ids, "Pset_WallCommon", &flags, &[wall_id]);
        }
        if let (Some(set), Some(offset)) = (
            types.layer_sets.get(wall.type_name.as_str()),
            wall.layer_offset,
        ) {
            layer_set_usage(w, ids, *set, offset, wall_id);
        }
        for opening in &wall.openings {
            let (void, filling) =
                write_opening(w, ids, wall, opening, contexts.body, wall_placement);
            relate_void(w, ids, wall_id, void);
            if let Some((filling, common)) = filling {
                relate_fill(w, ids, void, filling);
                contained.push(filling);
                if let Some(external) = wall.is_external {
                    property_set(w, ids, common, &[("IsExternal", external)], &[filling]);
                }
            }
        }
    }
    contained
}

/// The wall as a box: its plan line, thickness and height. Returns the wall's number and its
/// placement, which its openings are placed in.
pub(crate) fn write_wall(
    w: &mut Writer,
    ids: &mut Ids,
    wall: &Wall,
    wall_type: u32,
    contexts: Contexts,
    storey_placement: u32,
) -> (u32, u32) {
    let (dx, dy, length) = wall_line(wall);
    let frame = axis3(w, [wall.start[0], wall.start[1], wall.base], [dx, dy, 0.0]);
    let placement = local_placement(w, Some(storey_placement), frame);
    let shape = match &wall.faces {
        Some(faces) => {
            let face_set =
                crate::solid::triangulated_face_set(w, &faces.points, &faces.triangles, 1.0);
            crate::contexts::faceted_wall_shape(w, contexts, face_set, length)
        }
        None => {
            let body = match &wall.footprint {
                Some(footprint) => profile::extruded_outline(w, footprint, wall.height),
                None => extruded_box(
                    w,
                    [length / 2.0, 0.0],
                    [length, wall.thickness],
                    wall.height,
                ),
            };
            wall_shape(w, contexts, body, length)
        }
    };
    let g = ids.next();
    let id = w.add(
        "IFCWALL",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(wall.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Enum("STANDARD"),
        ],
    );
    relate_by_type(w, ids, &[id], wall_type);
    (id, placement)
}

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
    let g = ids.next();
    let operation = opening.operation.unwrap_or(if opening.hinge_left {
        "SINGLE_SWING_LEFT"
    } else {
        "SINGLE_SWING_RIGHT"
    });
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

/// A box in the local frame: a rectangle centred at `centre` in plan, extruded `height` up.
pub(crate) fn extruded_box(w: &mut Writer, centre: [f64; 2], size: [f64; 2], height: f64) -> u32 {
    let at = axis2(w, centre, [1.0, 0.0]);
    let profile = w.add(
        "IFCRECTANGLEPROFILEDEF",
        &[
            Arg::Enum("AREA"),
            Arg::Nil,
            Arg::Ref(at),
            Arg::Real(size[0]),
            Arg::Real(size[1]),
        ],
    );
    let origin = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
    let up = direction(w, &[0.0, 0.0, 1.0]);
    w.add(
        "IFCEXTRUDEDAREASOLID",
        &[
            Arg::Ref(profile),
            Arg::Ref(origin),
            Arg::Ref(up),
            Arg::Real(height),
        ],
    )
}
