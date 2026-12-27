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

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::convert::MM;
use curva_architecture::dim_walls::{self, ChainPoint, Gap, Rows, Run};
use curva_architecture::doors::{DoorSize, FIT_WIDTH_MM};
use curva_architecture::walls::Alignment;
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

/// Where a wall's band lies across the side, from its location line: the wall's axis is its centre,
/// a finish face, or (for the cores) taken as the nearest face. `normal` is the path's left normal's
/// component across the side, so the band runs `[0, t]` for a left-face line and `[-t, 0]` for a
/// right-face one. Returns the band's end that is furthest out on the side.
#[must_use]
pub fn outer_face_across(
    axis: f64,
    normal: f64,
    thickness: f64,
    alignment: Alignment,
    outward: f64,
) -> f64 {
    let (lo, hi) = match alignment {
        Alignment::LeftFace | Alignment::LeftCore => (0.0, thickness),
        Alignment::RightFace | Alignment::RightCore => (-thickness, 0.0),
        Alignment::Centre | Alignment::CoreCentre => (-thickness / 2.0, thickness / 2.0),
    };
    let a = axis + normal * lo;
    let b = axis + normal * hi;
    if outward > 0.0 { a.max(b) } else { a.min(b) }
}

/// A wall's outer face across the side, in model units: its band, from its location line and
/// thickness, read from the wall's own values.
#[allow(clippy::too_many_arguments)]
fn outer_face(
    doc: &Document,
    wall: u64,
    a: Point,
    b: Point,
    cross: usize,
    side: Side,
    unit: f64,
) -> f64 {
    let axis = (a[cross] + b[cross]) / 2.0;
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    let normal = if length > 0.0 {
        // The left normal of the path (-dy, dx), read across the side.
        if cross == 1 {
            (b[0] - a[0]) / length
        } else {
            -(b[1] - a[1]) / length
        }
    } else {
        0.0
    };
    let alignment = doc
        .opo_object(wall)
        .and_then(|opo| opo.values.get("location_line"))
        .and_then(|v| v.as_str())
        .and_then(Alignment::from_opo)
        .unwrap_or(Alignment::Centre);
    outer_face_across(
        axis,
        normal,
        thickness_mm(doc, wall) / unit,
        alignment,
        side.outward(),
    )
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
    // Each wall's outer face, from its location line and thickness.
    let faces: Vec<(u64, f64)> = ends_of
        .iter()
        .map(|(w, a, b)| (*w, outer_face(doc, *w, *a, *b, cross, side, o.unit)))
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
    // The innermost row sits at the distance from the wall, and each row out from it a spacing
    // further: openings nearest the wall, then the walls, then the overall outermost.
    let last = kept.len().saturating_sub(1);
    for (k, row) in kept.iter().enumerate() {
        let step = (last - k) as f64;
        let across = edge + side.outward() * (o.distance + step * o.spacing);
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

#[cfg(test)]
mod face_tests {
    use super::*;

    #[test]
    fn a_centre_wall_reaches_half_its_thickness_out() {
        assert!(
            (outer_face_across(4000.0, 1.0, 400.0, Alignment::Centre, 1.0) - 4200.0).abs() < 1e-9
        );
    }

    /// A wall whose location line is its outer face: it lies inward from the line, so the line is
    /// the outer face.
    #[test]
    fn a_wall_whose_location_line_is_its_outer_face() {
        let face = outer_face_across(4200.0, -1.0, 400.0, Alignment::LeftFace, 1.0);
        assert!((face - 4200.0).abs() < 1e-9, "{face}");
    }

    /// The same left-face line with the wall lying outward: the outer face is a thickness beyond.
    #[test]
    fn a_wall_lying_outward_from_its_face_line_reaches_a_thickness_out() {
        let face = outer_face_across(4200.0, 1.0, 400.0, Alignment::LeftFace, 1.0);
        assert!((face - 4600.0).abs() < 1e-9, "{face}");
    }
}
