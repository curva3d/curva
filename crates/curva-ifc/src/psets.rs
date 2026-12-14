//! Property sets of Boolean flags, written as IFC (Pset_WallCommon, Pset_DoorCommon).

use crate::Ids;
use crate::step::{Arg, Writer};

/// A property set of Boolean flags (IsExternal, LoadBearing), given to the objects
/// (`Pset_WallCommon` for a wall, `Pset_DoorCommon` for a door).
pub(crate) fn property_set(
    w: &mut Writer,
    ids: &mut Ids,
    name: &str,
    flags: &[(&str, bool)],
    objects: &[u32],
) {
    let values: Vec<Arg> = flags
        .iter()
        .map(|(flag_name, on)| {
            let flag = if *on { "T" } else { "F" };
            Arg::Ref(w.add(
                "IFCPROPERTYSINGLEVALUE",
                &[
                    Arg::Text((*flag_name).to_owned()),
                    Arg::Nil,
                    Arg::Typed("IFCBOOLEAN", Box::new(Arg::Enum(flag))),
                    Arg::Nil,
                ],
            ))
        })
        .collect();
    let set_id = ids.next();
    let set = w.add(
        "IFCPROPERTYSET",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::List(values),
        ],
    );
    let g = ids.next();
    let objects: Vec<Arg> = objects.iter().map(|&id| Arg::Ref(id)).collect();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(objects),
            Arg::Ref(set),
        ],
    );
}
