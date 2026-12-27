//! Columns and beams as IFC: an IFCCOLUMN or an IFCBEAM, its section extruded along its own axis,
//! with its type, its material, its quantities and its LoadBearing flag.

use crate::contexts::Contexts;
use crate::psets::property_set;
use crate::step::{Arg, Writer};
use crate::{
    Ids, axis2, axis3, direction, local_placement, point, product_shape, relate_by_type,
    type_object,
};
use std::collections::BTreeMap;

/// A column or a beam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberKind {
    /// A column: an IFCCOLUMN.
    Column,
    /// A beam: an IFCBEAM.
    Beam,
}

/// A member's section, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub enum Section {
    /// Any closed outline: `outer` in order, with the holes `holes` cut out of it. Used for a
    /// profile that has no IFC shape of its own.
    Outline {
        /// The outer outline's corners, in order.
        outer: Vec<[f64; 2]>,
        /// Each hole's corners, in order.
        holes: Vec<Vec<[f64; 2]>>,
    },
    /// A solid rectangle, `width` across and `depth` deep.
    Rectangle {
        /// Across.
        width: f64,
        /// Deep.
        depth: f64,
    },
    /// A hollow rectangle with walls `wall` thick.
    RectangleHollow {
        /// Across.
        width: f64,
        /// Deep.
        depth: f64,
        /// The wall's thickness.
        wall: f64,
    },
    /// A solid circle.
    Circle {
        /// Its diameter.
        diameter: f64,
    },
    /// A hollow circle with walls `wall` thick.
    CircleHollow {
        /// Its outside diameter.
        diameter: f64,
        /// The wall's thickness.
        wall: f64,
    },
    /// An I section.
    IShape {
        /// Its overall width across the flanges.
        width: f64,
        /// Its overall depth.
        depth: f64,
        /// The web's thickness.
        web: f64,
        /// The flanges' thickness.
        flange: f64,
    },
}

/// A member's quantities, in metres, square metres and cubic metres. The length is written in
/// millimetres, the unit the file declares for lengths.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quantities {
    /// Its length along its axis, in metres.
    pub length_m: f64,
    /// The area of its section, in square metres.
    pub area_m2: f64,
    /// Its volume, in cubic metres.
    pub volume_m3: f64,
}

/// A column or a beam to write.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    /// Whether it is a column or a beam.
    pub kind: MemberKind,
    /// Its name.
    pub name: String,
    /// The type it is of, by its name; members with the same name share one type.
    pub type_name: String,
    /// Its start, in millimetres, measured from its storey.
    pub start: [f64; 3],
    /// Its end, in millimetres, measured from its storey.
    pub end: [f64; 3],
    /// Its section.
    pub section: Section,
    /// Its material's name, when it has one.
    pub material: Option<String>,
    /// Whether it is load bearing, when the model says.
    pub load_bearing: Option<bool>,
    /// Its quantities.
    pub quantities: Quantities,
}

/// The member types written so far, shared by every storey.
#[derive(Default)]
pub(crate) struct MemberTypes(BTreeMap<String, u32>);

/// Writes each member on a storey. Returns the ids of those written: a member of no length is not
/// written.
pub(crate) fn write_members(
    w: &mut Writer,
    ids: &mut Ids,
    types: &mut MemberTypes,
    members: &[Member],
    contexts: Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    members
        .iter()
        .filter_map(|m| write_member(w, ids, types, m, contexts, storey_placement))
        .collect()
}

/// The names the IFC classes of one kind use.
struct Names {
    entity: &'static str,
    type_entity: &'static str,
    predefined: &'static str,
    pset: &'static str,
    qset: &'static str,
}

fn names(kind: MemberKind) -> Names {
    match kind {
        MemberKind::Column => Names {
            entity: "IFCCOLUMN",
            type_entity: "IFCCOLUMNTYPE",
            predefined: "COLUMN",
            pset: "Pset_ColumnCommon",
            qset: "Qto_ColumnBaseQuantities",
        },
        MemberKind::Beam => Names {
            entity: "IFCBEAM",
            type_entity: "IFCBEAMTYPE",
            predefined: "BEAM",
            pset: "Pset_BeamCommon",
            qset: "Qto_BeamBaseQuantities",
        },
    }
}

fn write_member(
    w: &mut Writer,
    ids: &mut Ids,
    types: &mut MemberTypes,
    member: &Member,
    contexts: Contexts,
    storey_placement: u32,
) -> Option<u32> {
    let delta: [f64; 3] = std::array::from_fn(|i| member.end[i] - member.start[i]);
    let length = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
    if length <= 0.0 {
        return None;
    }
    let axis = delta.map(|d| d / length);
    let frame = axis_placement(w, member.start, axis, reference_of(axis));
    let placement = local_placement(w, Some(storey_placement), frame);
    let profile = section_profile(w, &member.section);
    let body = extrude(w, profile, length);
    let shape = product_shape(w, contexts.body, body);
    let n = names(member.kind);
    let guid = ids.next();
    let id = w.add(
        n.entity,
        &[
            Arg::Text(guid),
            Arg::Nil,
            Arg::Text(member.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Enum(n.predefined),
        ],
    );
    let key = format!("{}:{}", n.type_entity, member.type_name);
    let typ = *types.0.entry(key).or_insert_with(|| {
        type_object(
            w,
            ids,
            n.type_entity,
            &member.type_name,
            &[Arg::Enum(n.predefined)],
        )
    });
    relate_by_type(w, ids, &[id], typ);
    if let Some(material) = &member.material {
        relate_material(w, ids, material, id);
    }
    if let Some(flag) = member.load_bearing {
        property_set(w, ids, n.pset, &[("LoadBearing", flag)], &[id]);
    }
    quantity_set(w, ids, n.qset, &member.quantities, id);
    Some(id)
}

/// A reference direction perpendicular to `axis`: the horizontal one for a member that is not
/// vertical, and along x for one that is.
fn reference_of(axis: [f64; 3]) -> [f64; 3] {
    if axis[2].abs() > 0.999 {
        return [1.0, 0.0, 0.0];
    }
    let len = (axis[0] * axis[0] + axis[1] * axis[1]).sqrt();
    [axis[1] / len, -axis[0] / len, 0.0]
}

/// A placement at `origin` whose z axis is `axis` and whose x axis is `reference`.
fn axis_placement(w: &mut Writer, origin: [f64; 3], axis: [f64; 3], reference: [f64; 3]) -> u32 {
    let at = point(w, &origin);
    let z = direction(w, &axis);
    let x = direction(w, &reference);
    w.add(
        "IFCAXIS2PLACEMENT3D",
        &[Arg::Ref(at), Arg::Ref(z), Arg::Ref(x)],
    )
}

/// The section as an IFC profile, centred on the member's axis.
fn section_profile(w: &mut Writer, section: &Section) -> u32 {
    let at = axis2(w, [0.0, 0.0], [1.0, 0.0]);
    let area = || Arg::Enum("AREA");
    match section.clone() {
        Section::Outline { outer, holes } => outline_profile(w, &outer, &holes),
        Section::Rectangle { width, depth } => w.add(
            "IFCRECTANGLEPROFILEDEF",
            &[
                area(),
                Arg::Nil,
                Arg::Ref(at),
                Arg::Real(width),
                Arg::Real(depth),
            ],
        ),
        Section::RectangleHollow { width, depth, wall } => w.add(
            "IFCRECTANGLEHOLLOWPROFILEDEF",
            &[
                area(),
                Arg::Nil,
                Arg::Ref(at),
                Arg::Real(width),
                Arg::Real(depth),
                Arg::Real(wall),
                Arg::Nil,
                Arg::Nil,
            ],
        ),
        Section::Circle { diameter } => w.add(
            "IFCCIRCLEPROFILEDEF",
            &[area(), Arg::Nil, Arg::Ref(at), Arg::Real(diameter / 2.0)],
        ),
        Section::CircleHollow { diameter, wall } => w.add(
            "IFCCIRCLEHOLLOWPROFILEDEF",
            &[
                area(),
                Arg::Nil,
                Arg::Ref(at),
                Arg::Real(diameter / 2.0),
                Arg::Real(wall),
            ],
        ),
        Section::IShape {
            width,
            depth,
            web,
            flange,
        } => w.add(
            "IFCISHAPEPROFILEDEF",
            &[
                area(),
                Arg::Nil,
                Arg::Ref(at),
                Arg::Real(width),
                Arg::Real(depth),
                Arg::Real(web),
                Arg::Real(flange),
                Arg::Nil,
                Arg::Nil,
                Arg::Nil,
                Arg::Nil,
                Arg::Nil,
            ],
        ),
    }
}

/// The profile swept along the member's own z axis for its length.
pub(crate) fn extrude(w: &mut Writer, profile: u32, length: f64) -> u32 {
    let origin = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
    let up = direction(w, &[0.0, 0.0, 1.0]);
    w.add(
        "IFCEXTRUDEDAREASOLID",
        &[
            Arg::Ref(profile),
            Arg::Ref(origin),
            Arg::Ref(up),
            Arg::Real(length),
        ],
    )
}

/// The material of one member, given to it.
fn relate_material(w: &mut Writer, ids: &mut Ids, name: &str, member: u32) {
    let material = w.add(
        "IFCMATERIAL",
        &[Arg::Text(name.to_owned()), Arg::Nil, Arg::Nil],
    );
    let guid = ids.next();
    w.add(
        "IFCRELASSOCIATESMATERIAL",
        &[
            Arg::Text(guid),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(member)]),
            Arg::Ref(material),
        ],
    );
}

/// The quantities of a member, as one element quantity set given to it: its length, the area of
/// its section and its volume, all in SI units.
fn quantity_set(w: &mut Writer, ids: &mut Ids, name: &str, q: &Quantities, member: u32) {
    let quantity = |w: &mut Writer, entity: &str, label: &str, value: f64| {
        w.add(
            entity,
            &[
                Arg::Text(label.to_owned()),
                Arg::Nil,
                Arg::Nil,
                Arg::Real(value),
                Arg::Nil,
            ],
        )
    };
    let items = vec![
        // The file declares lengths in millimetres, so the length is written in millimetres.
        Arg::Ref(quantity(
            w,
            "IFCQUANTITYLENGTH",
            "Length",
            q.length_m * 1000.0,
        )),
        Arg::Ref(quantity(
            w,
            "IFCQUANTITYAREA",
            "CrossSectionArea",
            q.area_m2,
        )),
        Arg::Ref(quantity(w, "IFCQUANTITYVOLUME", "Volume", q.volume_m3)),
    ];
    let set_id = ids.next();
    let set = w.add(
        "IFCELEMENTQUANTITY",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::Nil,
            Arg::List(items),
        ],
    );
    let rel = ids.next();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(rel),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(member)]),
            Arg::Ref(set),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Storey, storeys_view_with_members};

    fn column(section: Section) -> Member {
        Member {
            kind: MemberKind::Column,
            name: "Column 1".into(),
            type_name: "Column".into(),
            start: [2000.0, 1000.0, 0.0],
            end: [2000.0, 1000.0, 2700.0],
            section,
            material: Some("Steel".into()),
            load_bearing: Some(true),
            quantities: Quantities {
                length_m: 2.7,
                area_m2: 0.09,
                volume_m3: 0.243,
            },
        }
    }

    fn beam(section: Section) -> Member {
        Member {
            kind: MemberKind::Beam,
            name: "Beam 1".into(),
            type_name: "Beam".into(),
            start: [0.0, 0.0, 2700.0],
            end: [6000.0, 0.0, 2700.0],
            section,
            material: None,
            load_bearing: Some(false),
            quantities: Quantities {
                length_m: 6.0,
                area_m2: 0.09,
                volume_m3: 0.54,
            },
        }
    }

    fn written(members: Vec<Member>) -> String {
        let storey = Storey {
            name: "Ground floor",
            elevation: 0.0,
            walls: &[],
        };
        storeys_view_with_members("Test", "2026-12-23T00:00:00", &[storey], &[], &[members])
    }

    /// The lines that start with `=ENTITY(`.
    fn lines_of<'a>(text: &'a str, entity: &str) -> Vec<&'a str> {
        let marker = format!("={entity}(");
        text.lines().filter(|l| l.contains(&marker)).collect()
    }

    /// The number that a quantity line holds, read back from its text.
    fn quantity(text: &str, entity: &str, label: &str) -> f64 {
        let line = lines_of(text, entity)
            .into_iter()
            .find(|l| l.contains(&format!("('{label}'")))
            .unwrap_or_else(|| panic!("no {entity} {label} in:\n{text}"));
        let after = line.split(&format!("('{label}',")).nth(1).unwrap();
        let value = after.split(',').nth(2).unwrap();
        value
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {value}"))
    }

    #[test]
    fn a_column_is_an_ifc_column_with_its_rectangle_section_and_its_name() {
        let text = written(vec![column(Section::Rectangle {
            width: 300.0,
            depth: 200.0,
        })]);
        let columns = lines_of(&text, "IFCCOLUMN");
        assert_eq!(columns.len(), 1, "{text}");
        assert!(columns[0].contains("'Column 1'"));
        assert!(columns[0].contains(",.COLUMN.);"));
        assert_eq!(lines_of(&text, "IFCRECTANGLEPROFILEDEF").len(), 1);
        assert_eq!(lines_of(&text, "IFCCOLUMNTYPE").len(), 1);
    }

    #[test]
    fn a_beam_is_an_ifc_beam_and_sits_in_its_storey() {
        let text = written(vec![beam(Section::Rectangle {
            width: 300.0,
            depth: 300.0,
        })]);
        assert_eq!(lines_of(&text, "IFCBEAM").len(), 1, "{text}");
        assert_eq!(
            lines_of(&text, "IFCRELCONTAINEDINSPATIALSTRUCTURE").len(),
            1
        );
    }

    #[test]
    fn each_section_is_its_real_ifc_profile() {
        let text = written(vec![
            column(Section::Circle { diameter: 300.0 }),
            beam(Section::IShape {
                width: 200.0,
                depth: 300.0,
                web: 10.0,
                flange: 20.0,
            }),
            beam(Section::CircleHollow {
                diameter: 200.0,
                wall: 10.0,
            }),
            beam(Section::RectangleHollow {
                width: 100.0,
                depth: 60.0,
                wall: 5.0,
            }),
        ]);
        assert_eq!(lines_of(&text, "IFCCIRCLEPROFILEDEF").len(), 1);
        assert_eq!(lines_of(&text, "IFCISHAPEPROFILEDEF").len(), 1);
        assert_eq!(lines_of(&text, "IFCCIRCLEHOLLOWPROFILEDEF").len(), 1);
        assert_eq!(lines_of(&text, "IFCRECTANGLEHOLLOWPROFILEDEF").len(), 1);
    }

    #[test]
    fn an_outline_section_is_written_as_an_arbitrary_closed_profile() {
        let square = vec![[0.0, 0.0], [300.0, 0.0], [300.0, 200.0], [0.0, 200.0]];
        let text = written(vec![column(Section::Outline {
            outer: square,
            holes: Vec::new(),
        })]);
        assert!(text.contains("=IFCARBITRARYCLOSEDPROFILEDEF("), "{text}");
        assert!(text.contains("=IFCCOLUMN("), "{text}");
    }

    #[test]
    fn the_quantities_read_back_in_si_units() {
        let text = written(vec![column(Section::Rectangle {
            width: 300.0,
            depth: 200.0,
        })]);
        // The file declares lengths in millimetres: 2.7 m is 2700 mm.
        assert!((quantity(&text, "IFCQUANTITYLENGTH", "Length") - 2700.0).abs() < 1e-9);
        assert!(text.contains(".MILLI.,.METRE."), "{text}");
        assert!((quantity(&text, "IFCQUANTITYAREA", "CrossSectionArea") - 0.09).abs() < 1e-9);
        assert!((quantity(&text, "IFCQUANTITYVOLUME", "Volume") - 0.243).abs() < 1e-9);
        assert_eq!(lines_of(&text, "IFCELEMENTQUANTITY").len(), 1);
    }

    #[test]
    fn the_material_and_the_load_bearing_flag_are_written() {
        let text = written(vec![column(Section::Rectangle {
            width: 300.0,
            depth: 200.0,
        })]);
        assert_eq!(lines_of(&text, "IFCMATERIAL").len(), 1);
        assert!(text.contains("'Steel'"));
        assert!(text.contains("'LoadBearing',$,IFCBOOLEAN(.T.)"), "{text}");
        assert!(text.contains("Pset_ColumnCommon"));
    }

    #[test]
    fn a_member_of_no_length_is_not_written() {
        let mut flat = beam(Section::Rectangle {
            width: 300.0,
            depth: 300.0,
        });
        flat.end = flat.start;
        let text = written(vec![flat]);
        assert!(lines_of(&text, "IFCBEAM").is_empty());
    }
}

/// A closed outline as an IFC arbitrary profile, with its holes as voids.
pub(crate) fn outline_profile(w: &mut Writer, outer: &[[f64; 2]], holes: &[Vec<[f64; 2]>]) -> u32 {
    let outer = closed_polyline(w, outer);
    if holes.is_empty() {
        return w.add(
            "IFCARBITRARYCLOSEDPROFILEDEF",
            &[Arg::Enum("AREA"), Arg::Nil, Arg::Ref(outer)],
        );
    }
    let inner: Vec<Arg> = holes
        .iter()
        .map(|hole| Arg::Ref(closed_polyline(w, hole)))
        .collect();
    w.add(
        "IFCARBITRARYPROFILEDEFWITHVOIDS",
        &[
            Arg::Enum("AREA"),
            Arg::Nil,
            Arg::Ref(outer),
            Arg::List(inner),
        ],
    )
}

/// A polyline through `points`, closed by returning to the first one.
fn closed_polyline(w: &mut Writer, points: &[[f64; 2]]) -> u32 {
    let mut list: Vec<Arg> = points.iter().map(|p| Arg::Ref(point(w, p))).collect();
    if let Some(first) = points.first() {
        list.push(Arg::Ref(point(w, first)));
    }
    w.add("IFCPOLYLINE", &[Arg::List(list)])
}
