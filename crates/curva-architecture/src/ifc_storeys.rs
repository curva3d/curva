//! The IFC file's storeys: one for each level, with the walls that stand on it (spec
//! `docs/specs/levels.md`).

use crate::walls::{self, Run};
use curva_document::levels::Levels;
use curva_ifc::{Building, Member, Slab, Space, Storey, Wall};

/// The storey of the walls that stand on no level.
const NO_LEVEL: &str = "Ground floor";

/// A storey being filled.
struct Level<'a> {
    id: Option<u64>,
    name: &'a str,
    elevation: f64,
    walls: Vec<Wall>,
    slabs: Vec<Slab>,
    members: Vec<Member>,
    spaces: Vec<Space>,
}

impl<'a> Level<'a> {
    fn new(id: Option<u64>, name: &'a str, elevation: f64) -> Self {
        Self {
            id,
            name,
            elevation,
            walls: Vec::new(),
            slabs: Vec::new(),
            members: Vec::new(),
            spaces: Vec::new(),
        }
    }
}

/// Where the storey of `level` is, adding the ground floor for what stands on no level.
fn storey_of(storeys: &mut Vec<Level<'_>>, level: Option<u64>) -> usize {
    let found = storeys.iter().position(|s| match level {
        Some(_) => s.id == level,
        None => s.name == NO_LEVEL && s.elevation == 0.0,
    });
    found.unwrap_or_else(|| {
        let at = storeys.partition_point(|s| s.elevation < 0.0);
        storeys.insert(at, Level::new(None, NO_LEVEL, 0.0));
        at
    })
}

/// The file of `built`, whose walls came from `runs`, each standing on the level `on` names.
/// `unit_mm` is the model's unit, in which the levels' heights are given. A model with no levels
/// is one storey, as `built` has it.
/// What stands on the storeys besides walls, each with the level it is on.
pub(crate) struct Others {
    /// The slabs.
    pub slabs: Vec<(Option<u64>, Slab)>,
    /// The columns and beams.
    pub members: Vec<(Option<u64>, Member)>,
    /// The spaces.
    pub spaces: Vec<(Option<u64>, Space)>,
    /// The own fields of the objects, by object id, given to their products.
    pub fields: curva_ifc::ObjectFields,
    /// The document's id, which its objects' IFC ids are made with.
    pub document: String,
}

pub(crate) fn file(
    levels: &Levels,
    unit_mm: f64,
    built: Building,
    runs: &[Run],
    on: &[Option<u64>],
    others: Others,
) -> String {
    let Others {
        slabs,
        members,
        spaces,
        fields,
        document,
    } = others;
    if levels.is_empty() {
        let storey = Storey {
            name: &built.storey,
            elevation: 0.0,
            walls: &built.walls,
        };
        let slabs: Vec<Slab> = slabs.into_iter().map(|(_, slab)| slab).collect();
        let members: Vec<Member> = members.into_iter().map(|(_, m)| m).collect();
        let spaces: Vec<Space> = spaces.into_iter().map(|(_, s)| s).collect();
        return curva_ifc::storeys_view_with_fields(
            &built.name,
            &built.time_stamp,
            &[storey],
            &[slabs],
            &[members],
            &[spaces],
            &fields,
            &document,
        );
    }
    // Each built wall's level: a run makes one wall for each of its straight pieces, in order.
    let of_wall = runs.iter().zip(on).flat_map(|(run, level)| {
        let pieces = walls::pieces(std::slice::from_ref(run)).2;
        std::iter::repeat_n(*level, pieces.iter().flatten().count())
    });
    let lowest_first = levels.highest_first().into_iter().rev();
    let mut storeys: Vec<Level<'_>> = lowest_first
        .map(|l| Level::new(Some(l.id), &l.name, l.elevation * unit_mm))
        .collect();
    for (mut wall, level) in built.walls.into_iter().zip(of_wall) {
        let at = storey_of(&mut storeys, level);
        wall.base -= storeys[at].elevation;
        storeys[at].walls.push(wall);
    }
    for (level, mut slab) in slabs {
        let at = storey_of(&mut storeys, level);
        slab.bottom -= storeys[at].elevation;
        storeys[at].slabs.push(slab);
    }
    let slabs: Vec<Vec<Slab>> = storeys
        .iter_mut()
        .map(|s| std::mem::take(&mut s.slabs))
        .collect();
    for (level, space) in spaces {
        let at = storey_of(&mut storeys, level);
        storeys[at].spaces.push(space);
    }
    let spaces_per: Vec<Vec<Space>> = storeys
        .iter_mut()
        .map(|s| std::mem::take(&mut s.spaces))
        .collect();
    for (level, mut member) in members {
        let at = storey_of(&mut storeys, level);
        let elevation = storeys[at].elevation;
        member.start[2] -= elevation;
        member.end[2] -= elevation;
        storeys[at].members.push(member);
    }
    let members_per: Vec<Vec<Member>> = storeys
        .iter_mut()
        .map(|s| std::mem::take(&mut s.members))
        .collect();
    let storeys: Vec<Storey<'_>> = storeys
        .iter()
        .map(|s| Storey {
            name: s.name,
            elevation: s.elevation,
            walls: &s.walls,
        })
        .collect();
    curva_ifc::storeys_view_with_fields(
        &built.name,
        &built.time_stamp,
        &storeys,
        &slabs,
        &members_per,
        &spaces_per,
        &fields,
        &document,
    )
}

#[cfg(test)]
mod tests {
    use crate::ifc::export;
    use crate::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::levels::OnLevel;
    use curva_document::opo::{OpoObject, PATH};

    fn wall(y: f64, z: f64, level: Option<u64>) -> OpoObject {
        let mut wall =
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, y, z], [5000.0, y, z]]);
        wall.level = level.map(|id| OnLevel {
            id,
            reaches_above: true,
        });
        wall
    }

    fn written(doc: &Document) -> String {
        let export = export(doc, "2026-12-15T00:00:00").expect("exports");
        String::from_utf8(export.bytes).expect("UTF-8 text")
    }

    /// The names of the storeys, and how many elements each contains.
    fn storeys(text: &str) -> Vec<(String, usize)> {
        let id = |l: &str| l.split('=').next().unwrap_or_default().to_owned();
        text.lines()
            .filter(|l| l.contains("=IFCBUILDINGSTOREY("))
            .map(|l| {
                let name = l.split('\'').nth(3).unwrap_or_default().to_owned();
                let this = format!(",{});", id(l));
                let holds = text
                    .lines()
                    .filter(|c| c.contains("=IFCRELCONTAINEDINSPATIALSTRUCTURE("))
                    .find(|c| c.ends_with(&this))
                    .map_or(0, |c| {
                        let list = c.split(['(', ')']).nth(2).unwrap_or_default();
                        list.split(',').count()
                    });
                (name, holds)
            })
            .collect()
    }

    #[test]
    fn each_level_is_a_storey_with_its_own_walls() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 2600.0).unwrap();
        doc.add_level("Roof", 5200.0).unwrap();
        doc.add_opo(wall(0.0, 2600.0, Some(first)));
        doc.add_opo(wall(3000.0, 0.0, Some(ground)));
        doc.add_opo(wall(6000.0, 0.0, None));
        let text = written(&doc);
        assert_eq!(
            storeys(&text),
            [
                ("Ground floor".to_owned(), 2),
                ("First floor".to_owned(), 1),
                ("Roof".to_owned(), 0)
            ],
            "{text}"
        );
        assert_eq!(text.matches("=IFCWALLTYPE(").count(), 1, "one type, shared");
        // The walls on levels reach the level above: 2.6 m, not the usual 3.
        assert!(text.contains(",2600.);"), "{text}");
    }

    #[test]
    fn walls_on_no_level_get_a_storey_of_their_own_when_none_is_the_ground() {
        let mut doc = Document::default();
        let basement = doc.add_level("Basement", -3000.0).unwrap();
        doc.add_opo(wall(0.0, -3000.0, Some(basement)));
        doc.add_opo(wall(3000.0, 0.0, None));
        let text = written(&doc);
        assert_eq!(
            storeys(&text),
            [("Basement".to_owned(), 1), ("Ground floor".to_owned(), 1)],
            "{text}"
        );
    }
}
