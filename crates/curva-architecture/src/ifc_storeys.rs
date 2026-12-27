//! The IFC file's storeys: one for each level, with the walls that stand on it (spec
//! `docs/specs/levels.md`).

use crate::walls::{self, Run};
use curva_document::levels::Levels;
use curva_ifc::{Building, Member, Proxy, Slab, Storey, Wall};

/// The storey of the walls that stand on no level.
const NO_LEVEL: &str = "Ground floor";

/// A storey being filled.
struct Level<'a> {
    id: Option<u64>,
    name: &'a str,
    elevation: f64,
    walls: Vec<Wall>,
    slabs: Vec<Slab>,
    proxies: Vec<Proxy>,
    members: Vec<Member>,
}

impl<'a> Level<'a> {
    fn new(id: Option<u64>, name: &'a str, elevation: f64) -> Self {
        Self {
            id,
            name,
            elevation,
            walls: Vec::new(),
            slabs: Vec::new(),
            proxies: Vec::new(),
            members: Vec::new(),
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
#[allow(clippy::too_many_arguments)]
pub(crate) fn file(
    levels: &Levels,
    unit_mm: f64,
    built: Building,
    runs: &[Run],
    on: &[Option<u64>],
    slabs: Vec<(Option<u64>, Slab)>,
    proxies: Vec<Proxy>,
    members: Vec<(Option<u64>, Member)>,
) -> String {
    if levels.is_empty() {
        let storey = Storey {
            name: &built.storey,
            elevation: 0.0,
            walls: &built.walls,
        };
        let slabs: Vec<Slab> = slabs.into_iter().map(|(_, slab)| slab).collect();
        let members: Vec<Member> = members.into_iter().map(|(_, m)| m).collect();
        return curva_ifc::storeys_view_with_solids(
            &built.name,
            &built.time_stamp,
            &[storey],
            &[slabs],
            &[proxies],
            &[members],
        );
    }
    let mut storeys: Vec<Level<'_>> = levels
        .highest_first()
        .into_iter()
        .rev()
        .map(|l| Level::new(Some(l.id), &l.name, l.elevation * unit_mm))
        .collect();
    place(&mut storeys, built.walls, runs, on, slabs, proxies, members);
    let proxies: Vec<Vec<Proxy>> = storeys
        .iter_mut()
        .map(|s| std::mem::take(&mut s.proxies))
        .collect();
    let members: Vec<Vec<Member>> = storeys
        .iter_mut()
        .map(|s| std::mem::take(&mut s.members))
        .collect();
    let slabs: Vec<Vec<Slab>> = storeys
        .iter_mut()
        .map(|s| std::mem::take(&mut s.slabs))
        .collect();
    let storeys: Vec<Storey<'_>> = storeys
        .iter()
        .map(|s| Storey {
            name: s.name,
            elevation: s.elevation,
            walls: &s.walls,
        })
        .collect();
    curva_ifc::storeys_view_with_solids(
        &built.name,
        &built.time_stamp,
        &storeys,
        &slabs,
        &proxies,
        &members,
    )
}

/// Puts each wall, slab, proxy and member on the storey of its level (a proxy with no level on the
/// first storey). Walls and slabs and members move down to their storey's level.
fn place(
    storeys: &mut Vec<Level<'_>>,
    walls: Vec<Wall>,
    runs: &[Run],
    on: &[Option<u64>],
    slabs: Vec<(Option<u64>, Slab)>,
    proxies: Vec<Proxy>,
    members: Vec<(Option<u64>, Member)>,
) {
    // Each built wall's level: a run makes one wall for each of its straight pieces, in order.
    let of_wall = runs.iter().zip(on).flat_map(|(run, level)| {
        let pieces = walls::pieces(std::slice::from_ref(run)).2;
        std::iter::repeat_n(*level, pieces.iter().flatten().count())
    });
    for (mut wall, level) in walls.into_iter().zip(of_wall) {
        let at = storey_of(storeys, level);
        wall.base -= storeys[at].elevation;
        storeys[at].walls.push(wall);
    }
    for (level, mut slab) in slabs {
        let at = storey_of(storeys, level);
        slab.bottom -= storeys[at].elevation;
        storeys[at].slabs.push(slab);
    }
    for proxy in proxies {
        let at = storey_of(storeys, None);
        storeys[at].proxies.push(proxy);
    }
    for (level, mut member) in members {
        let at = storey_of(storeys, level);
        member.start[2] -= storeys[at].elevation;
        member.end[2] -= storeys[at].elevation;
        storeys[at].members.push(member);
    }
}

#[cfg(test)]
mod tests {
    use crate::ifc::export;
    use crate::members::{BEAM_TYPE, COLUMN_TYPE};
    use crate::walls::WALL_TYPE;
    use curva_document::levels::OnLevel;
    use curva_document::opo::{OpoObject, PATH};
    use curva_document::{Document, Unit};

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

    /// A plain solid is written as a proxy with its name and its layer, not left out.
    #[test]
    fn a_plain_solid_is_written_as_a_proxy_with_its_name_and_layer() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let body = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap());
        doc.move_to_layer(&[body], walls);
        doc.rename(&[body], "Plinth");
        let text = written(&doc);
        assert_eq!(text.matches("=IFCBUILDINGELEMENTPROXY(").count(), 1);
        let line = text
            .lines()
            .find(|l| l.contains("=IFCBUILDINGELEMENTPROXY("))
            .expect("a proxy");
        assert!(line.contains("'Plinth'"), "{line}");
        assert!(line.contains("'Walls'"), "{line}");
        let export = export(&doc, "2026-12-15T00:00:00").expect("exports");
        assert_eq!(export.left_out.len(), 0, "{:?}", export.left_out);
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

    /// A column or a beam of 0.3 by 0.2 m (sizes are always metres), from `from` to `to`, on a level.
    fn member(kind: &str, from: [f64; 3], to: [f64; 3], level: Option<u64>) -> OpoObject {
        let mut object = OpoObject::new(kind)
            .with_input(PATH, vec![from, to])
            .with_value("profile_kind", serde_json::json!("rectangle"))
            .with_value("width", serde_json::json!(0.3))
            .with_value("depth", serde_json::json!(0.2));
        object.level = level.map(|id| OnLevel {
            id,
            reaches_above: true,
        });
        object
    }

    /// A column and a beam on the first floor, in whatever unit the model is in: the column
    /// rises the storey's height, the beam is 5 m long.
    fn column_and_beam_on_first_floor(doc: &mut Document, storey: f64) -> String {
        doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", storey).unwrap();
        let top = 2.0 * storey;
        let beam_length = 5.0 * storey / 2.6;
        doc.add_opo(member(
            COLUMN_TYPE,
            [0.0, 0.0, storey],
            [0.0, 0.0, top],
            Some(first),
        ));
        doc.add_opo(member(
            BEAM_TYPE,
            [0.0, 0.0, top],
            [beam_length, 0.0, top],
            Some(first),
        ));
        written(doc)
    }

    #[test]
    fn a_column_and_a_beam_on_level_two_are_in_that_storey_in_millimetres() {
        let mut doc = Document::default();
        let text = column_and_beam_on_first_floor(&mut doc, 2600.0);
        assert_eq!(
            storeys(&text),
            [
                ("Ground floor".to_owned(), 0),
                ("First floor".to_owned(), 2)
            ],
            "{text}"
        );
        assert_eq!(text.matches("=IFCCOLUMN(").count(), 1, "{text}");
        assert_eq!(text.matches("=IFCBEAM(").count(), 1, "{text}");
        // The section is 300 by 200 mm, the column 2600 mm high, the beam 5000 mm long.
        assert!(text.contains("300.") && text.contains("200."), "{text}");
        assert!(
            text.contains(",2600.)") && text.contains(",5000.)"),
            "{text}"
        );
    }

    #[test]
    fn a_column_and_a_beam_on_level_two_are_in_that_storey_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let text = column_and_beam_on_first_floor(&mut doc, 2.6);
        assert_eq!(
            storeys(&text),
            [
                ("Ground floor".to_owned(), 0),
                ("First floor".to_owned(), 2)
            ],
            "{text}"
        );
        assert_eq!(text.matches("=IFCCOLUMN(").count(), 1, "{text}");
        assert_eq!(text.matches("=IFCBEAM(").count(), 1, "{text}");
        assert!(text.contains("300.") && text.contains("200."), "{text}");
        assert!(
            text.contains(",2600.)") && text.contains(",5000.)"),
            "{text}"
        );
    }
}
