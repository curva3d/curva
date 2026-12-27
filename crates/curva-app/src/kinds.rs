//! The kinds of object with handles, listed in `KINDS`: each kind says which objects it matches, its
//! points, how a point moves, what may be set, and its value handles. A kind is added here by its own
//! lane, as one `Kind` constant listed in `KINDS`.

use crate::column_grips::{COLUMN_DEPTH, COLUMN_HEIGHT, COLUMN_ROLL, COLUMN_WIDTH};
use crate::object_handles::{
    HOST, Kind, PointHandles, WALL_HEIGHT, allow_any, grips_mover, member_mover,
};
use crate::slab_grips::SLAB_THICKNESS;
use crate::window_grips::{DOOR_HEIGHT, WINDOW_SILL, WINDOW_TOP};
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::opo::{BOUNDARY, PATH};

/// The kinds with handles. Each lane adds its own kind here.
pub(crate) const KINDS: &[Kind] = &[
    Kind {
        matches: is_wall,
        points: PATH,
        mover: grips_mover,
        allow: allow_any,
        point_handles: PointHandles::None,
        stored_metres: false,
        values: &[WALL_HEIGHT],
    },
    Kind {
        matches: is_column,
        points: PATH,
        mover: member_mover,
        allow: allow_any,
        point_handles: PointHandles::Base,
        stored_metres: true,
        values: &[COLUMN_HEIGHT, COLUMN_WIDTH, COLUMN_DEPTH, COLUMN_ROLL],
    },
    Kind {
        matches: is_beam,
        points: PATH,
        mover: member_mover,
        allow: allow_any,
        point_handles: PointHandles::All,
        stored_metres: true,
        values: &[],
    },
    Kind {
        matches: is_window,
        points: HOST,
        mover: grips_mover,
        allow: allow_any,
        point_handles: PointHandles::None,
        stored_metres: false,
        values: &[WINDOW_SILL, WINDOW_TOP],
    },
    Kind {
        matches: is_door,
        points: HOST,
        mover: grips_mover,
        allow: allow_any,
        point_handles: PointHandles::None,
        stored_metres: false,
        values: &[DOOR_HEIGHT],
    },
    Kind {
        matches: is_slab,
        points: BOUNDARY,
        mover: grips_mover,
        allow: allow_any,
        point_handles: PointHandles::None,
        stored_metres: false,
        values: &[SLAB_THICKNESS],
    },
];

fn is_wall(kind: &str) -> bool {
    kind == WALL_TYPE
}

fn is_column(kind: &str) -> bool {
    kind == COLUMN_TYPE
}

fn is_beam(kind: &str) -> bool {
    kind == BEAM_TYPE
}

fn is_window(kind: &str) -> bool {
    kind == WINDOW_TYPE
}

fn is_door(kind: &str) -> bool {
    kind == DOOR_TYPE
}

fn is_slab(kind: &str) -> bool {
    kind == SLAB_TYPE
}
