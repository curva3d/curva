//! The selections by kind of architectural object, as VisualARQ has them (description 24): `SelWalls`,
//! `SelSlabs`, `SelDoors`, `SelWindows` and `SelOpenings`. Each adds every object of its kind that can
//! be selected to the selection, as the Rhino selections do. Hidden and locked objects are left out,
//! and so are objects inside blocks, as the selectable list leaves them out.
//!
//! Kinds that Curva does not make yet (curtain walls, roofs, columns, beams, stairs, railings, spaces,
//! tags, tables, guides, section lines, furniture, elements and annotations) have no command here.

use super::support::{adding, selectable_where};
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;

/// Whether the object `id` is an OPO object of one of `types`.
fn of_type(doc: &Document, id: u64, types: &[&str]) -> bool {
    doc.opo_object(id)
        .is_some_and(|object| types.contains(&object.opo_type.as_str()))
}

/// Defines a selection command that takes the selectable objects of the OPO types `types`.
macro_rules! select_kind {
    ($(#[$doc:meta])* $ty:ident, $name:literal, $types:expr) => {
        $(#[$doc])*
        #[derive(Default)]
        pub struct $ty;

        impl Recipe for $ty {
            const NAME: &'static str = $name;

            fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
                Vec::new()
            }

            fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
                let found = selectable_where(cx.doc, |o| of_type(cx.doc, o.id, $types));
                Ok(adding(cx.doc, found))
            }
        }
    };
}

const WALLS: &[&str] = &[WALL_TYPE];
const SLABS: &[&str] = &[SLAB_TYPE];
const DOORS: &[&str] = &[DOOR_TYPE];
const WINDOWS: &[&str] = &[WINDOW_TYPE];
const OPENINGS: &[&str] = &[DOOR_TYPE, WINDOW_TYPE];

select_kind!(
    /// `SelWalls`: selects every wall.
    SelWalls,
    "SelWalls",
    WALLS
);
select_kind!(
    /// `SelSlabs`: selects every slab.
    SelSlabs,
    "SelSlabs",
    SLABS
);
select_kind!(
    /// `SelDoors`: selects every door.
    SelDoors,
    "SelDoors",
    DOORS
);
select_kind!(
    /// `SelWindows`: selects every window.
    SelWindows,
    "SelWindows",
    WINDOWS
);
select_kind!(
    /// `SelOpenings`: selects every door and window.
    SelOpenings,
    "SelOpenings",
    OPENINGS
);

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use curva_kernel::Curve;

    #[test]
    fn each_kind_selects_its_own_objects_only() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new(WALL_TYPE));
        let slab = doc.add_opo(OpoObject::new(SLAB_TYPE));
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE));
        let window = doc.add_opo(OpoObject::new(WINDOW_TYPE));
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let cases: [(&str, Vec<u64>); 5] = [
            ("selwalls", vec![wall]),
            ("selslabs", vec![slab]),
            ("seldoors", vec![door]),
            ("selwindows", vec![window]),
            ("selopenings", vec![door, window]),
        ];
        for (command, expected) in cases {
            doc.select(&[]);
            run(&mut doc, &[command]);
            assert_eq!(doc.selection(), expected, "{command}");
        }
        assert!(!doc.selection().contains(&line));
    }
}
