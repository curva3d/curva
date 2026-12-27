//! The floor areas a command draws: each building's outline measured to the chosen measure, with
//! its courtyards taken out, and the area text it keeps. The buildings themselves are in the parent.

use super::*;

/// The OPO type of a wall, as the wall command keeps it.
pub const WALL_TYPE: &str = "IfcWall";
/// The user text a floor area keeps: its record of walls and face, its pick, its courtyards, its
/// area and its level. Its label keeps the pick of the building it names.
pub const RECORD_KEY: &str = "follows_walls";
/// The pick key of a floor area: a point inside its building.
pub const PICK_KEY: &str = "floor_area.pick";
/// The courtyard key: the points inside each courtyard's opening.
pub const COURTYARDS_KEY: &str = "floor_area.courtyards";
/// The area key: the area in square metres, to two places.
pub const AREA_KEY: &str = "floor_area.area";
/// The level key: the id of the floor area's level, or nothing.
pub const LEVEL_KEY: &str = "floor_area.level";
/// The label key: the pick of the floor area the label belongs to.
pub const LABEL_KEY: &str = "floor_area.label";

/// One building's floor area, worked out from the walls of a level.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The outline, measured to the face chosen.
    pub outline: Vec<Point>,
    /// The area in square metres, with the courtyards taken out.
    pub area: f64,
    /// Where the area text goes: a point inside the outline.
    pub label_at: Point,
    /// A point inside the building: it names the building when the walls change.
    pub pick: Point,
    /// The points inside each courtyard's opening.
    pub courtyards: Vec<Point>,
    /// The walls and the face the outline is worked out from.
    pub record: crate::follows_walls::FollowsWalls,
    /// The level the walls are on.
    pub level: Option<u64>,
}

impl Draft {
    /// The user text the outline keeps.
    #[must_use]
    pub fn outline_text(&self) -> Vec<(String, String)> {
        vec![
            (
                RECORD_KEY.to_owned(),
                serde_json::to_string(&self.record).unwrap_or_default(),
            ),
            (
                PICK_KEY.to_owned(),
                serde_json::to_string(&self.pick).unwrap_or_default(),
            ),
            (
                COURTYARDS_KEY.to_owned(),
                serde_json::to_string(&self.courtyards).unwrap_or_default(),
            ),
            (AREA_KEY.to_owned(), format!("{:.2}", self.area)),
            (LEVEL_KEY.to_owned(), level_key(self.level)),
        ]
    }

    /// The user text the label keeps: the pick of the building it names.
    #[must_use]
    pub fn label_text(&self) -> Vec<(String, String)> {
        vec![(
            LABEL_KEY.to_owned(),
            serde_json::to_string(&self.pick).unwrap_or_default(),
        )]
    }
}

/// The level key a floor area keeps: its level's id, or nothing when it has none.
#[must_use]
pub fn level_key(level: Option<u64>) -> String {
    level.map(|id| id.to_string()).unwrap_or_default()
}

/// The courtyard a click lies in, if any: the smallest of the walls' courtyards and the picked plain
/// curves around `at`, as its ring and whether it is walls. `None` when the click is in no
/// courtyard.
///
/// # Errors
///
/// A message when the walls' outlines do not join into closed loops.
pub fn courtyard_hole(
    outlines: &[Curve],
    plain: &[Curve],
    at: Point,
) -> Result<Option<(Vec<Point>, bool)>, String> {
    let picks: Vec<Point> = outlines.iter().filter_map(stand_in).collect();
    let found = buildings(outlines, &picks)
        .map_err(|_| "the walls' outlines do not join into closed loops".to_owned())?;
    // The smallest closed boundary around `at`: a courtyard of the walls, or a plain curve the
    // user picked with them. Rooms are not courtyards, so a click in a room takes nothing out.
    let mut best: Option<(f64, Vec<Point>, bool)> = None;
    let candidates = found
        .iter()
        .flat_map(|building| building.courtyards.iter().map(|c| (c, true)))
        .chain(plain.iter().map(|c| (c, false)));
    for (curve, from_walls) in candidates {
        let ring = curve.sample().map_err(|e| format!("{e:?}"))?;
        if !inside(&ring, at) {
            continue;
        }
        let area = curve.area().map_err(|e| format!("{e:?}"))?.abs();
        if best
            .as_ref()
            .is_none_or(|(smallest, _, _)| area < *smallest)
        {
            best = Some((area, ring, from_walls));
        }
    }
    Ok(best.map(|(_, ring, from_walls)| (ring, from_walls)))
}

/// The outline and area of the building whose outer loop holds `pick`, measured to `measure` with the
/// courtyards taken out. The courtyards are out of the outer face already, and the measured loop loses
/// the same amount.
///
/// # Errors
///
/// A message when no building holds the pick, or the walls do not join.
pub fn outline_of(
    outlines: &[Curve],
    pick: Point,
    courtyards: &[Point],
    plain: &[Curve],
    measure: Measure,
    mm: f64,
) -> Result<(Vec<Point>, f64), String> {
    let footprint = all_footprints(outlines, courtyards, mm)?
        .into_iter()
        .find(|footprint| inside(&footprint.outline, pick))
        .ok_or_else(|| "no building at the pick".to_owned())?;
    let measured = measure_outline(outlines, &footprint.outline, measure)?;
    // Each courtyard of this building comes out at the same measure as the building: its opening
    // measured to its own walls.
    // Picked plain curves count only inside this building.
    let plain: Vec<Curve> = plain
        .iter()
        .filter(|curve| {
            curve
                .sample()
                .ok()
                .and_then(|ring| ring.first().copied())
                .is_some_and(|p| inside(&footprint.outline, p))
        })
        .cloned()
        .collect();
    let mut taken = 0.0;
    for at in courtyards
        .iter()
        .filter(|at| inside(&footprint.outline, **at))
    {
        if let Some((ring, from_walls)) = courtyard_hole(outlines, &plain, *at)? {
            let opening = if from_walls {
                measure_hole(outlines, &ring, measure)?
            } else {
                ring
            };
            taken += square_metres(&opening, mm);
        }
    }
    let area = square_metres(&measured, mm) - taken;
    Ok((measured, area))
}

/// The floor areas of a level, one per building: each outline measured to `measure` with the
/// courtyards taken out. A pick gives the one building holding it.
///
/// # Errors
///
/// The gap in the walls, by its place, when nothing on the level closes into a building; or why a
/// pick finds no building.
pub fn drafts(
    doc: &crate::Document,
    level: Option<u64>,
    measure: Measure,
    pick: Option<Point>,
    courtyards: &[Point],
    plain: &[Curve],
) -> Result<Vec<Draft>, String> {
    let mm = doc.state().unit.millimetres();
    let lines = crate::rooms::level_walls(doc, level);
    let outlines = wall_outlines(&lines)?;
    let picks: Vec<Point> = match pick {
        Some(at) => vec![at],
        None => {
            let found = all_footprints(&outlines, courtyards, mm)?;
            if found.is_empty() {
                let ends = free_ends(&lines);
                if !ends.is_empty() {
                    return Err(gap_message(&ends));
                }
            }
            found
                .iter()
                .filter_map(|footprint| interior_point(&footprint.outline))
                .collect()
        }
    };
    let walls: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter(|object| {
            matches!(&object.shape, crate::Shape::Opo(opo)
                if opo.opo_type == WALL_TYPE && opo.level.as_ref().map(|on| on.id) == level)
        })
        .map(|object| object.id)
        .collect();
    let record = crate::follows_walls::FollowsWalls {
        walls,
        measure,
        offset: 0.0,
    };
    let mut made = Vec::new();
    for at in picks {
        let (outline, area) = outline_of(&outlines, at, courtyards, plain, measure, mm)?;
        let label_at = interior_point(&outline).unwrap_or(at);
        made.push(Draft {
            outline,
            area,
            label_at,
            pick: at,
            courtyards: courtyards.to_vec(),
            record: record.clone(),
            level,
        });
    }
    Ok(made)
}

/// The area of the buildings on a level, in square metres, as the areas table gives it: the floor
/// areas on the level when it has any, else the outer face of its walls. None where the walls do not
/// close.
#[must_use]
pub fn level_area(doc: &crate::Document, level: Option<u64>) -> Option<f64> {
    let key = level_key(level);
    let floor: Vec<f64> = doc
        .state()
        .objects
        .iter()
        .filter(|object| object.user_text.get(LEVEL_KEY) == Some(&key))
        .filter_map(|object| object.user_text.get(AREA_KEY)?.parse().ok())
        .collect();
    if !floor.is_empty() {
        return Some(floor.iter().sum());
    }
    let mm = doc.state().unit.millimetres();
    let lines = crate::rooms::level_walls(doc, level);
    let Ok(outlines) = wall_outlines(&lines) else {
        return None;
    };
    match all_footprints(&outlines, &[], mm) {
        Ok(found) if !found.is_empty() => {
            Some(found.iter().map(|footprint| footprint.area_m2).sum())
        }
        _ => free_ends(&lines).is_empty().then_some(0.0),
    }
}
