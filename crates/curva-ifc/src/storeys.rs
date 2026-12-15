//! The spatial tree of a written building: project, site, building and its storeys.

use crate::step::{Arg, Writer};
use crate::{Ids, Wall, axis3, local_placement, relate, spatial};

/// One storey of a building that has several.
#[derive(Clone, Copy, Debug)]
pub struct Storey<'a> {
    /// Its name, such as "First floor".
    pub name: &'a str,
    /// Its height above the model's zero, in millimetres.
    pub elevation: f64,
    /// The walls on it, their bases measured from the storey's height.
    pub walls: &'a [Wall],
}

/// The project, its site, building and storeys, and what aggregates what. Returns each storey's
/// placement and the storey, in the order given.
pub(crate) fn spatial_tree(
    w: &mut Writer,
    ids: &mut Ids,
    name: &str,
    storeys: &[Storey<'_>],
    context: u32,
    world: u32,
    units: u32,
) -> Vec<(u32, u32)> {
    let project_id = ids.next();
    let project = w.add(
        "IFCPROJECT",
        &[
            Arg::Text(project_id),
            Arg::Nil,
            Arg::Text(name.into()),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(context)]),
            Arg::Ref(units),
        ],
    );
    let site_placement = local_placement(w, None, world);
    let site = spatial(w, ids, "IFCSITE", "Site", site_placement, &[]);
    let building_placement = local_placement(w, Some(site_placement), world);
    let building = spatial(w, ids, "IFCBUILDING", name, building_placement, &[]);
    let written: Vec<(u32, u32)> = storeys
        .iter()
        .map(|storey| {
            let at = if storey.elevation == 0.0 {
                world
            } else {
                axis3(w, [0.0, 0.0, storey.elevation], [1.0, 0.0, 0.0])
            };
            let placement = local_placement(w, Some(building_placement), at);
            let elevation = [Arg::Real(storey.elevation)];
            let id = spatial(
                w,
                ids,
                "IFCBUILDINGSTOREY",
                storey.name,
                placement,
                &elevation,
            );
            (placement, id)
        })
        .collect();
    relate(w, ids, "IFCRELAGGREGATES", project, &[site]);
    relate(w, ids, "IFCRELAGGREGATES", site, &[building]);
    let storey_ids: Vec<u32> = written.iter().map(|(_, id)| *id).collect();
    relate(w, ids, "IFCRELAGGREGATES", building, &storey_ids);
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storeys_view;

    #[test]
    fn each_storey_is_written_at_its_height() {
        let storey = |name, elevation| Storey {
            name,
            elevation,
            walls: &[],
        };
        let storeys = [storey("Ground floor", 0.0), storey("First floor", 3000.0)];
        let text = storeys_view("House", "2026-12-15T00:00:00", &storeys);
        let lines: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("=IFCBUILDINGSTOREY("))
            .collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].contains("'Ground floor'"), "{}", lines[0]);
        assert!(lines[1].contains("'First floor'"), "{}", lines[1]);
        assert!(lines[1].contains("3000."), "{}", lines[1]);
    }
}
