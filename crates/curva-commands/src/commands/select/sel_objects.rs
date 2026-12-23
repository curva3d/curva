//! The selections of architectural objects, as VisualARQ has them (description 24): one per kind, from
//! the table at the foot of [`kind_selections`]. Each adds every object of its kind that can be
//! selected to the selection, as the Rhino selections do. Hidden and locked objects are left out, and
//! so are objects inside blocks, as the selectable list leaves them out.
//!
//! To add a kind that Curva makes, add one line to the table: its command and its OPO types. Kinds Curva
//! does not make yet (curtain walls, roofs, columns, beams, stairs, railings, spaces, tags, tables,
//! guides, section lines, furniture, elements and annotations) are not in the table.

use super::support::{adding, selectable_where};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::{Document, Object, Shape};

/// Whether the object `id` takes part in a selection of `types`: an OPO object of one of them. An
/// empty list takes every OPO object.
fn takes(doc: &Document, id: u64, types: &[&str]) -> bool {
    doc.opo_object(id)
        .is_some_and(|object| types.is_empty() || types.contains(&object.opo_type.as_str()))
}

/// Defines one selection command per line: the struct, its name, and the command list of this file,
/// which gives each line its own command. An empty list of types selects every architectural object.
macro_rules! kind_selections {
    ($($(#[$doc:meta])* $ty:ident : $types:expr),* $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(Default)]
            pub struct $ty;

            impl Recipe for $ty {
                const NAME: &'static str = stringify!($ty);

                fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
                    Vec::new()
                }

                fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
                    let found = selectable_where(cx.doc, |o| takes(cx.doc, o.id, $types));
                    Ok(adding(cx.doc, found))
                }
            }
        )*

        /// This file's selections, as the command list holds them.
        pub(crate) static COMMANDS: &[crate::commands::CommandDef] = &[
            $(crate::commands::CommandDef {
                name: <$ty as Recipe>::NAME,
                aliases: &[],
                repeatable: false,
                records_undo: true,
                make: || Box::<crate::recipe::RecipeCommand<$ty>>::default(),
                options: <$ty as Recipe>::OPTIONS,
                recipe: true,
            },)*
        ];
    };
}

const WALLS: &[&str] = &[WALL_TYPE];
const SLABS: &[&str] = &[SLAB_TYPE];
const DOORS: &[&str] = &[DOOR_TYPE];
const WINDOWS: &[&str] = &[WINDOW_TYPE];
const OPENINGS: &[&str] = &[DOOR_TYPE, WINDOW_TYPE];
const EVERY: &[&str] = &[];

kind_selections! {
    /// `SelWalls`: selects every wall.
    SelWalls: WALLS,
    /// `SelSlabs`: selects every slab.
    SelSlabs: SLABS,
    /// `SelDoors`: selects every door.
    SelDoors: DOORS,
    /// `SelWindows`: selects every window.
    SelWindows: WINDOWS,
    /// `SelOpenings`: selects every door and window.
    SelOpenings: OPENINGS,
    /// `SelArchitecture`: selects every object of Curva's own kinds, which is every OPO object; plain
    /// geometry is left out. It was `SelCurvaLite`, the Rhino plugin's name.
    SelArchitecture: EVERY,
}

/// The kind of an object for `SelSameKind`: its OPO type when it is an architectural object, or else
/// the kind of its shape (a curve, a solid, a block copy or an annotation).
#[derive(PartialEq)]
enum Kind {
    Opo(String),
    Plain(std::mem::Discriminant<Shape>),
}

fn kind_of(doc: &Document, object: &Object) -> Kind {
    match doc.opo_object(object.id) {
        Some(opo) => Kind::Opo(opo.opo_type.clone()),
        None => Kind::Plain(std::mem::discriminant(&object.shape)),
    }
}

/// `SelSameKind`: asks for one object, and selects every other object of its kind.
#[derive(Default)]
pub struct SelSameKind;

impl Recipe for SelSameKind {
    const NAME: &'static str = "SelSameKind";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.selsamekind.object").one()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picked = objects(cx, 0).first().copied();
        let kind = picked
            .and_then(|id| cx.doc.state().objects.iter().find(|o| o.id == id))
            .map(|object| kind_of(cx.doc, object));
        let Some(kind) = kind else {
            return Ok(Made::default());
        };
        let found = selectable_where(cx.doc, |o| kind_of(cx.doc, o) == kind);
        Ok(adding(cx.doc, found))
    }
}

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
        let cases: [(&str, Vec<u64>); 6] = [
            ("selwalls", vec![wall]),
            ("selslabs", vec![slab]),
            ("seldoors", vec![door]),
            ("selwindows", vec![window]),
            ("selopenings", vec![door, window]),
            ("selarchitecture", vec![wall, slab, door, window]),
        ];
        for (command, expected) in cases {
            doc.select(&[]);
            run(&mut doc, &[command]);
            assert_eq!(doc.selection(), expected, "{command}");
        }
        assert!(!doc.selection().contains(&line));
    }

    #[test]
    fn same_kind_selects_the_others_of_the_picked_kind() {
        let mut doc = Document::default();
        let first = doc.add_opo(OpoObject::new(WALL_TYPE));
        let second = doc.add_opo(OpoObject::new(WALL_TYPE));
        let _door = doc.add_opo(OpoObject::new(DOOR_TYPE));
        doc.select(&[first]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "selsamekind");
        doc.select(&[first]);
        processor.submit(&mut doc, "");
        assert_eq!(doc.selection(), vec![first, second]);
    }
}
