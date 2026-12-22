//! Elements made of solids, written as faceted shapes: a railing (IFCRAILING), or a curtain wall
//! (IFCCURTAINWALL) with its mullions (IFCMEMBER) and panels (IFCPLATE) aggregated under it.
//!
//! Their geometry is a triangle mesh in millimetres, measured from the storey, written as
//! IFCTRIANGULATEDFACESET: the Reference View takes tessellated shapes, and these objects are
//! built of many parts (balusters, mullions, glass) with no one profile to extrude.

use crate::contexts::Contexts;
use crate::psets::property_set;
use crate::step::{Arg, Writer};
use crate::{Ids, axis3, local_placement, product_definition};

/// What a part of a curtain wall is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartClass {
    /// A mullion, transom or other frame member (IFCMEMBER).
    Member,
    /// A glass or spandrel panel (IFCPLATE).
    Plate,
}

/// What an element is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementClass {
    /// A railing or guard (IFCRAILING).
    Railing,
    /// A curtain wall (IFCCURTAINWALL).
    CurtainWall,
}

/// A triangle mesh, closed or not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// The corners, in millimetres.
    pub points: Vec<[f64; 3]>,
    /// Triangles, as three indices into `points`, from 0.
    pub triangles: Vec<[u32; 3]>,
}

/// A part of an element: its own class, name and mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// What it is.
    pub class: PartClass,
    /// Its name.
    pub name: String,
    /// Its shape.
    pub mesh: Mesh,
}

/// A railing or curtain wall.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// What it is.
    pub class: ElementClass,
    /// Its name.
    pub name: String,
    /// What it is in IFC's list, such as `GUARDRAIL` or `USERDEFINED`.
    pub predefined: String,
    /// What it is when `predefined` is `USERDEFINED`, such as `STICK`.
    pub object_type: Option<String>,
    /// The meshes of its own shape (a railing's posts, rail and infill together).
    pub body: Vec<Mesh>,
    /// The parts aggregated under it (a curtain wall's mullions and panels).
    pub parts: Vec<Part>,
    /// Whether it is external; `None` writes nothing.
    pub is_external: Option<bool>,
}

impl ElementClass {
    fn entity(self) -> &'static str {
        match self {
            Self::Railing => "IFCRAILING",
            Self::CurtainWall => "IFCCURTAINWALL",
        }
    }

    fn pset(self) -> &'static str {
        match self {
            Self::Railing => "Pset_RailingCommon",
            Self::CurtainWall => "Pset_CurtainWallCommon",
        }
    }

    /// The predefined types IFC lists for it.
    fn known(self) -> &'static [&'static str] {
        match self {
            Self::Railing => &[
                "HANDRAIL",
                "GUARDRAIL",
                "BALUSTRADE",
                "USERDEFINED",
                "NOTDEFINED",
            ],
            Self::CurtainWall => &["USERDEFINED", "NOTDEFINED"],
        }
    }
}

/// IFC's own name for a predefined type; anything it does not list is written as not defined.
fn predefined(class: ElementClass, name: &str) -> &'static str {
    class
        .known()
        .iter()
        .find(|known| known.eq_ignore_ascii_case(name))
        .copied()
        .unwrap_or("NOTDEFINED")
}

/// The meshes as one tessellated shape each, in the Body context.
fn shape(w: &mut Writer, contexts: Contexts, meshes: &[&Mesh]) -> Option<u32> {
    let items: Vec<Arg> = meshes
        .iter()
        .filter(|m| !m.triangles.is_empty())
        .map(|mesh| Arg::Ref(face_set(w, mesh)))
        .collect();
    if items.is_empty() {
        return None;
    }
    let body = w.add(
        "IFCSHAPEREPRESENTATION",
        &[
            Arg::Ref(contexts.body),
            Arg::Text("Body".into()),
            Arg::Text("Tessellation".into()),
            Arg::List(items),
        ],
    );
    Some(product_definition(w, &[body]))
}

/// One mesh as IFCTRIANGULATEDFACESET, its indices counted from 1 as IFC does.
fn face_set(w: &mut Writer, mesh: &Mesh) -> u32 {
    let points = mesh
        .points
        .iter()
        .map(|p| Arg::List(p.iter().map(|&c| Arg::Real(c)).collect()))
        .collect();
    let list = w.add("IFCCARTESIANPOINTLIST3D", &[Arg::List(points), Arg::Nil]);
    let faces = mesh
        .triangles
        .iter()
        .map(|t| Arg::List(t.iter().map(|&i| Arg::Int(i64::from(i) + 1)).collect()))
        .collect();
    w.add(
        "IFCTRIANGULATEDFACESET",
        &[
            Arg::Ref(list),
            Arg::Nil,
            Arg::Nil,
            Arg::List(faces),
            Arg::Nil,
        ],
    )
}

/// Writes one rooted product with the shape of `meshes`, at the storey's own origin.
fn product(
    w: &mut Writer,
    ids: &mut Ids,
    entity: &str,
    name: &str,
    kind: Kind<'_>,
    shape: Option<u32>,
    placement: u32,
) -> u32 {
    let g = ids.next();
    w.add(
        entity,
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            kind.object_type
                .map_or(Arg::Nil, |t| Arg::Text(t.to_owned())),
            Arg::Ref(placement),
            shape.map_or(Arg::Nil, Arg::Ref),
            Arg::Nil,
            Arg::Enum(kind.predefined),
        ],
    )
}

/// The type attributes of a product.
#[derive(Clone, Copy)]
struct Kind<'a> {
    predefined: &'static str,
    object_type: Option<&'a str>,
}

/// Writes the elements of one storey and returns them, for the storey to contain.
pub(crate) fn write_elements(
    w: &mut Writer,
    ids: &mut Ids,
    elements: &[Element],
    contexts: Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    let mut written = Vec::new();
    for element in elements {
        // Everything is placed at the storey's origin; the meshes are measured from it.
        let frame = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
        let placement = local_placement(w, Some(storey_placement), frame);
        let own: Vec<&Mesh> = element.body.iter().collect();
        let shape_of = shape(w, contexts, &own);
        let kind = Kind {
            predefined: predefined(element.class, &element.predefined),
            object_type: element.object_type.as_deref(),
        };
        let id = product(
            w,
            ids,
            element.class.entity(),
            &element.name,
            kind,
            shape_of,
            placement,
        );
        if let Some(external) = element.is_external {
            property_set(
                w,
                ids,
                element.class.pset(),
                &[("IsExternal", external)],
                &[id],
            );
        }
        let mut parts = Vec::new();
        for part in &element.parts {
            let entity = match part.class {
                PartClass::Member => "IFCMEMBER",
                PartClass::Plate => "IFCPLATE",
            };
            let part_shape = shape(w, contexts, &[&part.mesh]);
            let kind = Kind {
                predefined: "NOTDEFINED",
                object_type: None,
            };
            parts.push(product(
                w, ids, entity, &part.name, kind, part_shape, placement,
            ));
        }
        if !parts.is_empty() {
            let g = ids.next();
            w.add(
                "IFCRELAGGREGATES",
                &[
                    Arg::Text(g),
                    Arg::Nil,
                    Arg::Nil,
                    Arg::Nil,
                    Arg::Ref(id),
                    Arg::List(parts.into_iter().map(Arg::Ref).collect()),
                ],
            );
        }
        written.push(id);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Storey, storeys_view_with_elements};

    fn quad() -> Mesh {
        Mesh {
            points: vec![
                [0.0, 0.0, 0.0],
                [100.0, 0.0, 0.0],
                [100.0, 0.0, 100.0],
                [0.0, 0.0, 100.0],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        }
    }

    fn storey<'a>() -> Storey<'a> {
        Storey {
            name: "Ground floor",
            elevation: 0.0,
            walls: &[],
        }
    }

    #[test]
    fn a_railing_is_written_with_its_shape_and_flag() {
        let railing = Element {
            class: ElementClass::Railing,
            name: "Railing 1".into(),
            predefined: "guardrail".into(),
            object_type: None,
            body: vec![quad(), quad()],
            parts: Vec::new(),
            is_external: Some(true),
        };
        let text = storeys_view_with_elements(
            "House",
            "2026-12-20T00:00:00",
            &[storey()],
            &[Vec::new()],
            &[vec![railing]],
        );
        for (entity, count) in [
            ("=IFCRAILING(", 1),
            ("=IFCTRIANGULATEDFACESET(", 2),
            ("=IFCRELCONTAINEDINSPATIALSTRUCTURE(", 1),
        ] {
            assert_eq!(text.matches(entity).count(), count, "{entity}\n{text}");
        }
        assert!(text.contains(".GUARDRAIL."), "{text}");
        assert!(text.contains("'Pset_RailingCommon'"), "{text}");
        assert!(
            text.contains("(1,2,3)") && text.contains("(1,3,4)"),
            "{text}"
        );
    }

    #[test]
    fn a_curtain_wall_aggregates_its_members_and_panels() {
        let wall = Element {
            class: ElementClass::CurtainWall,
            name: "Curtain wall 1".into(),
            predefined: "userdefined".into(),
            object_type: Some("STICK".into()),
            body: Vec::new(),
            parts: vec![
                Part {
                    class: PartClass::Member,
                    name: "Mullion".into(),
                    mesh: quad(),
                },
                Part {
                    class: PartClass::Plate,
                    name: "Glass".into(),
                    mesh: quad(),
                },
            ],
            is_external: None,
        };
        let text = storeys_view_with_elements(
            "House",
            "2026-12-20T00:00:00",
            &[storey()],
            &[Vec::new()],
            &[vec![wall]],
        );
        for entity in [
            "=IFCCURTAINWALL(",
            "=IFCMEMBER(",
            "=IFCPLATE(",
            "=IFCRELAGGREGATES(",
        ] {
            assert_eq!(text.matches(entity).count(), 1, "{entity}\n{text}");
        }
        assert!(
            text.contains("'STICK'") && text.contains(".USERDEFINED."),
            "{text}"
        );
    }
}
