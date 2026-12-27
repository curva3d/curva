//! `DimWalls` (draft `docs/drafts/dim-walls.md`): the chains an architect puts around a plan, outside
//! in. Pick walls (or press Enter for every wall on the current level), then the side (North, East,
//! South, West or All). The distance, spacing and rows are options. The rows come from the pure part,
//! `curva_architecture::dim_walls`: overall length, the walls, then every opening's edges. A row that
//! repeats the one before is left out. The dimensions are plain linear ones: the ties that follow the
//! walls come with check/dimension-links.
//!
//! Limits for now: a wall's runs are its path's ends, so the walls row is on the axes; a curved or
//! multi-segment wall is measured along the line from its first point to its last. The Axes option
//! is left out until it measures something different.
//! line from its first point to its last.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::convert::MM;
use curva_architecture::dim_walls::{self, ChainPoint, Gap, Rows, Run};
use curva_architecture::doors::{DoorSize, FIT_WIDTH_MM};
use curva_architecture::windows::{FIT_WIDTH_MM as WINDOW_FIT_WIDTH_MM, WINDOW_TYPE};
use curva_document::annotation::{Annotation, Dimension, DimensionKind};
use curva_document::opo::PATH;
use curva_document::{Document, Shape};
use curva_kernel::Point;

const WALLS: &str = "prompt.dimwalls.walls";
const SIDE: &str = "prompt.dimwalls.side";
const SIDE_OPTION: &str = "Side";
const SIDES: &[&str] = &["North", "East", "South", "West", "All"];
const OVERALL: &str = "Overall";
const WALL_ROW: &str = "Walls";
const OPENING_ROW: &str = "Openings";
const DISTANCE: &str = "Distance";
const SPACING: &str = "Spacing";
/// A wall whose outer face lies within this many millimetres of the side's outer face stands on
/// that side: the join tolerance.
const JOIN_TOLERANCE_MM: f64 = 1.0;

/// The recipe.
#[derive(Default)]
pub struct DimWalls;

/// One side of the outline: which way it faces, and whether its dimensions are horizontal.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    North,
    East,
    South,
    West,
}

impl Side {
    fn all() -> [Side; 4] {
        [Side::North, Side::East, Side::South, Side::West]
    }

    fn named(word: &str) -> Vec<Side> {
        match word {
            "North" => vec![Side::North],
            "East" => vec![Side::East],
            "South" => vec![Side::South],
            "West" => vec![Side::West],
            _ => Side::all().to_vec(),
        }
    }

    /// Whether the side runs along X (its dimensions are horizontal).
    fn horizontal(self) -> bool {
        matches!(self, Side::North | Side::South)
    }

    /// Which way the side's chains step out from the plan: +1 or -1 on the perpendicular axis.
    fn outward(self) -> f64 {
        match self {
            Side::North | Side::East => 1.0,
            Side::South | Side::West => -1.0,
        }
    }
}

impl Recipe for DimWalls {
    const NAME: &'static str = "dimwalls";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(OVERALL, true),
        OptionDef::toggle(WALL_ROW, true),
        OptionDef::toggle(OPENING_ROW, true),
        OptionDef::size(DISTANCE, 1000.0, false),
        OptionDef::size(SPACING, 700.0, false),
        OptionDef::undo(),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects(WALLS).optional(),
            StepDef::choice(SIDE, SIDE_OPTION, SIDES),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let doc = cx.doc;
        let unit = doc.state().unit.millimetres();
        let level = doc.state().levels.current();
        let elevation = level.map_or(0.0, |l| l.elevation);
        let walls = chosen_walls(doc, cx.values);
        if walls.is_empty() {
            return Err(Message::new("error.dimwalls.walls"));
        }
        let word = cx
            .values
            .iter()
            .find_map(|v| match v {
                Value::Word(w) => Some(*w),
                _ => None,
            })
            .unwrap_or("All");
        let distance = cx.number(DISTANCE) / unit;
        let spacing = cx.number(SPACING) / unit;
        let mut add = Vec::new();
        for side in Side::named(word) {
            add.extend(side_dimensions(
                doc,
                &walls,
                side,
                SideOptions {
                    unit,
                    elevation,
                    distance,
                    spacing,
                    overall: cx.toggle(OVERALL),
                    walls: cx.toggle(WALL_ROW),
                    openings: cx.toggle(OPENING_ROW),
                },
            ));
        }
        if add.is_empty() {
            return Err(Message::new("error.dimwalls.walls"));
        }
        let count = add.len();
        if cx.previewing {
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        Ok(Made {
            add,
            message: Some(Message::with("done.dimwalls", vec![count.to_string()])),
            ..Made::default()
        })
    }
}

/// The options a side's rows are drawn with.
#[derive(Clone, Copy)]
struct SideOptions {
    unit: f64,
    elevation: f64,
    distance: f64,
    spacing: f64,
    overall: bool,
    walls: bool,
    openings: bool,
}

/// The walls the step chose, or every wall on the current level when Enter was pressed.
fn chosen_walls(doc: &Document, values: &[Value]) -> Vec<u64> {
    let level = doc.state().levels.current().map(|l| l.id);
    let picked = values.iter().find_map(|v| match v {
        Value::Objects(ids) => Some(ids.clone()),
        _ => None,
    });
    let candidates = picked.unwrap_or_else(|| {
        doc.state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id).is_some_and(|opo| {
                    opo.opo_type.starts_with("IfcWall") && opo.level.map(|l| l.id) == level
                })
            })
            .map(|o| o.id)
            .collect()
    });
    candidates
        .into_iter()
        .filter(|id| {
            doc.opo_object(*id)
                .is_some_and(|opo| opo.opo_type.starts_with("IfcWall"))
        })
        .collect()
}

/// A wall's thickness in millimetres: the sum of its layers' thicknesses, which the wall keeps as
/// its `layers` values in metres. Zero when it keeps none.
fn thickness_mm(doc: &Document, wall: u64) -> f64 {
    doc.opo_object(wall)
        .and_then(|opo| opo.values.get("layers"))
        .and_then(|layers| layers.as_array())
        .map_or(0.0, |layers| {
            layers
                .iter()
                .filter_map(|layer| layer["thickness"].as_f64())
                .sum::<f64>()
                * MM
        })
}

/// The side's outer edge: the furthest outer face of the walls, out on that side.
fn outer_edge(faces: &[(u64, f64)], side: Side) -> Option<f64> {
    faces.iter().map(|(_, face)| *face).reduce(|a, b| {
        if side.outward() > 0.0 {
            a.max(b)
        } else {
            a.min(b)
        }
    })
}

/// The walls whose outer face lies on the side's outer edge, within `tolerance`.
fn standing_walls(faces: &[(u64, f64)], side: Side, tolerance: f64) -> Vec<u64> {
    let Some(edge) = outer_edge(faces, side) else {
        return Vec::new();
    };
    faces
        .iter()
        .filter(|(_, face)| (face - edge).abs() <= tolerance)
        .map(|(wall, _)| *wall)
        .collect()
}

/// A wall's path as its first and last point, if it has a path.
fn ends(doc: &Document, wall: u64) -> Option<(Point, Point)> {
    let path = doc.opo_object(wall)?.inputs.get(PATH)?;
    Some((*path.first()?, *path.last()?))
}

/// The rows of one side, as dimensions.
fn side_dimensions(doc: &Document, walls: &[u64], side: Side, o: SideOptions) -> Vec<Shape> {
    let axis = if side.horizontal() { 1 } else { 0 };
    let cross = 1 - axis;
    let ends_of: Vec<(u64, Point, Point)> = walls
        .iter()
        .filter_map(|&w| ends(doc, w).map(|(a, b)| (w, a, b)))
        .collect();
    // Each wall's outer face: its axis moved out by half its thickness, on the side it faces.
    let faces: Vec<(u64, f64)> = ends_of
        .iter()
        .map(|(w, a, b)| {
            let axis_at = (a[cross] + b[cross]) / 2.0;
            (
                *w,
                axis_at + side.outward() * thickness_mm(doc, *w) / o.unit / 2.0,
            )
        })
        .collect();
    let standing = standing_walls(&faces, side, JOIN_TOLERANCE_MM / o.unit);
    let on_side: Vec<(u64, Point, Point)> = ends_of
        .into_iter()
        .filter(|(w, _, _)| standing.contains(w))
        .collect();
    let Some(edge) = outer_edge(&faces, side) else {
        return Vec::new();
    };
    if on_side.is_empty() {
        return Vec::new();
    }
    let runs: Vec<Run> = on_side
        .iter()
        .map(|(w, a, b)| Run {
            wall: *w,
            start: a[axis].min(b[axis]),
            end: a[axis].max(b[axis]),
        })
        .collect();
    let gaps = openings_of(doc, &on_side, axis, o.unit);
    let rows = dim_walls::chain_rows(&runs, &gaps);
    let kept = kept_rows(rows, o);
    let mut shapes = Vec::new();
    for (k, row) in kept.iter().enumerate() {
        let across = edge + side.outward() * (o.distance + k as f64 * o.spacing);
        for pair in row.windows(2) {
            let (from, to) = (pair[0].at, pair[1].at);
            shapes.push(dimension(
                doc,
                side,
                axis,
                from,
                to,
                edge,
                across,
                o.elevation,
            ));
        }
    }
    shapes
}

/// The openings on the side's walls, as gaps along the side's axis.
fn openings_of(
    doc: &Document,
    on_side: &[(u64, Point, Point)],
    axis: usize,
    unit: f64,
) -> Vec<Gap> {
    let mut gaps = Vec::new();
    for (wall, a, b) in on_side {
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        if length <= 0.0 {
            continue;
        }
        let direction = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        let at = |d: f64| a[axis] + direction[axis] * d;
        for opening in doc.hosted_by(*wall) {
            let Some(object) = doc.opo_object(opening) else {
                continue;
            };
            let Some(host) = object.host else {
                continue;
            };
            let fallback = if object.opo_type == WINDOW_TYPE {
                WINDOW_FIT_WIDTH_MM
            } else {
                FIT_WIDTH_MM
            };
            let width = DoorSize::of(&object.opo_type, &object.values)
                .width
                .unwrap_or(fallback)
                / unit;
            gaps.push(Gap {
                opening,
                start: at(host.distance - width / 2.0),
                end: at(host.distance + width / 2.0),
            });
        }
    }
    gaps
}

/// The rows the options keep, outside in. A row that repeats the one before is left out.
fn kept_rows(rows: Rows, o: SideOptions) -> Vec<Vec<ChainPoint>> {
    let candidates = [
        (o.overall, rows.overall),
        (o.walls, rows.walls),
        (o.openings, rows.openings),
    ];
    let mut kept: Vec<Vec<ChainPoint>> = Vec::new();
    for (on, row) in candidates {
        if !on || row.len() < 2 {
            continue;
        }
        let repeats = kept.last().is_some_and(|last| {
            last.len() == row.len()
                && last
                    .iter()
                    .zip(&row)
                    .all(|(p, q)| (p.at - q.at).abs() < 1e-9)
        });
        if !repeats {
            kept.push(row);
        }
    }
    kept
}

/// One linear dimension from `from` to `to` along the side, with its line across at `across`.
#[allow(clippy::too_many_arguments)]
fn dimension(
    doc: &Document,
    side: Side,
    axis: usize,
    from: f64,
    to: f64,
    edge: f64,
    across: f64,
    elevation: f64,
) -> Shape {
    let at = |along: f64, across: f64| -> Point {
        let mut p = [0.0; 3];
        p[axis] = along;
        p[1 - axis] = across;
        p[2] = elevation;
        p
    };
    let kind = if side.horizontal() {
        DimensionKind::Horizontal
    } else {
        DimensionKind::Vertical
    };
    Shape::Annotation(Annotation::Dimension(Dimension {
        kind,
        first: at(from, edge),
        second: at(to, edge),
        line: at(from, across),
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: doc.current_annotation_style(),
        text: None,
        text_offset: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 400 wall's outer face (4200) is the north edge; a 250 wall 250 behind that face has its
    /// face at 3950. Only the first stands on the side.
    #[test]
    fn a_wall_on_the_side_counts_and_one_behind_it_does_not() {
        let faces = [(1, 4200.0), (2, 3950.0)];
        assert_eq!(standing_walls(&faces, Side::North, 1.0), vec![1]);
    }

    /// The south side takes the outermost face the other way: the lowest one.
    #[test]
    fn the_south_side_takes_the_lowest_face() {
        let faces = [(1, 4200.0), (2, 3950.0)];
        assert_eq!(standing_walls(&faces, Side::South, 1.0), vec![2]);
    }
}
