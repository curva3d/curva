//! `Beam` with `BetweenColumns`: a beam from column to column. Picked in order (the default), a beam
//! joins each column to the next. With `Neighbours` a set is picked instead, and a beam joins each
//! two picked columns that stand next to each other along one of the grid's two directions, with no
//! picked column between them. The grid's directions come from the columns themselves, so a grid
//! turned by any angle works. Each beam's ends stop at the columns' centres, until OPO can stop them
//! at the faces.

use super::member::{beam_path, beam_shapes};
use crate::Message;
use crate::recipe::{Context, Made, Value};
use curva_architecture::members::COLUMN_TYPE;
use curva_document::Shape;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// Columns count as on one line when they are off by less than a hundredth of their distance, but
/// never by less than this many millimetres or more than the most below.
const SAME_LINE_MIN_MM: f64 = 5.0;
const SAME_LINE_MAX_MM: f64 = 100.0;

/// The distance, in model units, within which two columns `distance` apart count as on one line.
fn same_line_tolerance(distance: f64, unit: f64) -> f64 {
    (distance * unit / 100.0).clamp(SAME_LINE_MIN_MM, SAME_LINE_MAX_MM) / unit
}

/// The base point of a column, if the object is one.
fn column_base(cx: &Context<'_>, id: u64) -> Option<Point> {
    let object = cx.doc.opo_object(id)?;
    if object.opo_type != COLUMN_TYPE {
        return None;
    }
    object.inputs.get(PATH)?.first().copied()
}

fn dist2(a: &Point, b: &Point) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

/// The turn of the grid the columns make, in radians, in (-45°, 45°]. Each column's nearest other
/// column gives a direction; a grid's directions are a quarter turn apart, so each direction is
/// taken four times over and the average is read back as the one turn. Plan only.
fn grid_turn(bases: &[Point]) -> f64 {
    let (mut sin, mut cos) = (0.0, 0.0);
    for (i, a) in bases.iter().enumerate() {
        let nearest = bases
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .min_by(|(_, p), (_, q)| dist2(a, p).total_cmp(&dist2(a, q)));
        if let Some((_, b)) = nearest {
            let four = (b[1] - a[1]).atan2(b[0] - a[0]) * 4.0;
            sin += four.sin();
            cos += four.cos();
        }
    }
    sin.atan2(cos) / 4.0
}

/// The pairs of columns a beam joins, as indices into `bases`. In order: each to the next. As a
/// set: each two that are neighbours along one of the grid's directions, with no other between.
fn pairs(bases: &[Point], neighbours: bool, unit: f64) -> Vec<(usize, usize)> {
    if !neighbours {
        return (1..bases.len()).map(|i| (i - 1, i)).collect();
    }
    // The columns in the grid's own axes: u along its first direction, v across it.
    let turn = grid_turn(bases);
    let (cos, sin) = (turn.cos(), turn.sin());
    let local: Vec<[f64; 2]> = bases
        .iter()
        .map(|p| [p[0] * cos + p[1] * sin, -p[0] * sin + p[1] * cos])
        .collect();
    let mut out = Vec::new();
    for i in 0..local.len() {
        for j in i + 1..local.len() {
            let (a, b) = (local[i], local[j]);
            let span = (a[0] - b[0]).hypot(a[1] - b[1]);
            let tol = same_line_tolerance(span, unit);
            let same_v = (a[1] - b[1]).abs() <= tol;
            let same_u = (a[0] - b[0]).abs() <= tol;
            if !same_u && !same_v {
                continue;
            }
            let between = |c: &[f64; 2]| {
                if same_v {
                    (c[1] - a[1]).abs() <= tol
                        && c[0] > a[0].min(b[0]) + tol
                        && c[0] < a[0].max(b[0]) - tol
                } else {
                    (c[0] - a[0]).abs() <= tol
                        && c[1] > a[1].min(b[1]) + tol
                        && c[1] < a[1].max(b[1]) - tol
                }
            };
            if !local.iter().any(between) {
                out.push((i, j));
            }
        }
    }
    out
}

/// The beams between the picked columns: one per pair, each on the current level plus the elevation.
pub(super) fn beams_between(cx: &Context<'_>) -> Result<Made, Message> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return Ok(Made::default());
    };
    let bases: Vec<Point> = ids.iter().filter_map(|&id| column_base(cx, id)).collect();
    let unit = cx.doc.state().unit.millimetres();
    let neighbours = cx.toggle(super::member::NEIGHBOURS);
    let mut add: Vec<Shape> = Vec::new();
    for (i, j) in pairs(&bases, neighbours, unit) {
        let (a, b) = (bases[i], bases[j]);
        // Both ends share a height (beam_path sets it from the current level), so the beam is level.
        let path = beam_path(cx, a, [b[0], b[1], a[2]]);
        add.extend(beam_shapes(cx, path)?);
    }
    if add.is_empty() {
        return Err(Message::new("error.beam.nopair"));
    }
    let made = add.len();
    Ok(Made {
        add,
        message: Some(Message::with("done.beam.between", vec![made.to_string()])),
        ..Made::default()
    })
}

#[cfg(test)]
mod tests {
    use super::{grid_turn, pairs};
    use crate::commands::run;
    use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};
    use curva_kernel::Point;

    fn p(x: f64, y: f64) -> Point {
        [x, y, 0.0]
    }

    /// The points turned about the origin by `degrees`.
    fn turned(points: &[Point], degrees: f64) -> Vec<Point> {
        let (c, s) = (degrees.to_radians().cos(), degrees.to_radians().sin());
        points
            .iter()
            .map(|q| [q[0] * c - q[1] * s, q[0] * s + q[1] * c, 0.0])
            .collect()
    }

    #[test]
    fn in_order_each_column_joins_the_next() {
        let bases = [p(0.0, 0.0), p(6000.0, 0.0), p(6000.0, 4000.0)];
        assert_eq!(pairs(&bases, false, 1.0), vec![(0, 1), (1, 2)]);
    }

    #[test]
    fn a_two_by_two_set_joins_its_four_neighbours_and_no_diagonal() {
        let bases = [
            p(0.0, 0.0),
            p(6000.0, 0.0),
            p(0.0, 4000.0),
            p(6000.0, 4000.0),
        ];
        let found = pairs(&bases, true, 1.0);
        assert_eq!(found.len(), 4, "{found:?}");
        assert!(!found.contains(&(0, 3)), "the diagonal is not joined");
    }

    #[test]
    fn a_two_by_two_grid_turned_thirty_degrees_joins_its_four_sides_and_no_diagonal() {
        // The same 6000 by 4000 grid, turned 30 degrees: the grid's turn is found from the columns.
        let base = [
            p(0.0, 0.0),
            p(6000.0, 0.0),
            p(0.0, 4000.0),
            p(6000.0, 4000.0),
        ];
        let bases = turned(&base, 30.0);
        assert!((grid_turn(&bases) - 30f64.to_radians()).abs() < 1e-9);
        let found = pairs(&bases, true, 1.0);
        assert_eq!(found.len(), 4, "{found:?}");
        assert!(!found.contains(&(0, 3)) && !found.contains(&(1, 2)));
    }

    #[test]
    fn columns_a_few_millimetres_off_a_straight_grid_keep_it_straight() {
        // The 6000 by 4000 grid with each column 2 to 3 mm off: the turn is 0.036 degrees, not 45.
        // Turned back, the bottom pair sits 5.75 mm apart across the grid; the tolerance is a hundredth of
        // the 6000 mm span, 60 mm, so that offset counts as straight.
        let bases = [
            p(0.0, 0.0),
            p(6003.0, -2.0),
            p(-2.0, 4000.0),
            p(6000.0, 4001.0),
        ];
        assert!(grid_turn(&bases).to_degrees().abs() < 0.1);
        assert_eq!(pairs(&bases, true, 1.0).len(), 4);
    }

    #[test]
    fn a_grid_turned_89_9_degrees_is_the_same_as_turned_minus_a_tenth_of_a_degree() {
        // Averaging the folded angles would call 0.1 and 89.9 degrees 45; a grid at 89.9 is one
        // a tenth of a degree back from straight, so its turn is -0.1 degrees.
        let base = [
            p(0.0, 0.0),
            p(6000.0, 0.0),
            p(0.0, 4000.0),
            p(6000.0, 4000.0),
        ];
        let bases = turned(&base, 89.9);
        assert!((grid_turn(&bases).to_degrees() + 0.1).abs() < 1e-6);
        assert_eq!(pairs(&bases, true, 1.0).len(), 4);
    }

    #[test]
    fn a_column_between_two_others_on_a_line_stops_the_join_across_it() {
        // Along x at y = 0: 0, 3000 and 6000. The beams are 0 to 3000 and 3000 to 6000, not 0 to 6000.
        let bases = [p(0.0, 0.0), p(3000.0, 0.0), p(6000.0, 0.0)];
        assert_eq!(pairs(&bases, true, 1.0), vec![(0, 1), (1, 2)]);
    }

    fn members(doc: &Document, opo_type: &str) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == opo_type)
            .cloned()
            .collect()
    }

    /// Columns clicked at each spot, in order, and their object ids in creation order.
    fn columns_at(doc: &mut Document, spots: &[&str]) -> Vec<u64> {
        for spot in spots {
            run(doc, &["column", spot]);
        }
        let mut ids: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == COLUMN_TYPE)
            })
            .collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn picked_in_order_three_columns_give_two_beams_from_each_to_the_next() {
        let mut doc = Document::default();
        let ids = columns_at(&mut doc, &["0,0", "6000,0", "6000,4000"]);
        doc.select(&ids);
        run(&mut doc, &["beam", "betweencolumns"]);
        let beams = members(&doc, BEAM_TYPE);
        assert_eq!(beams.len(), 2);
        assert_eq!(beams[0].inputs[PATH][0], [0.0, 0.0, 0.0]);
        assert_eq!(beams[0].inputs[PATH][1], [6000.0, 0.0, 0.0]);
        assert_eq!(beams[1].inputs[PATH][0], [6000.0, 0.0, 0.0]);
        assert_eq!(beams[1].inputs[PATH][1], [6000.0, 4000.0, 0.0]);
    }

    #[test]
    fn a_set_of_a_two_by_two_grid_with_neighbours_gives_its_four_sides() {
        let mut doc = Document::default();
        let ids = columns_at(&mut doc, &["0,0", "6000,0", "0,4000", "6000,4000"]);
        doc.select(&ids);
        run(&mut doc, &["beam", "betweencolumns", "neighbours"]);
        assert_eq!(members(&doc, BEAM_TYPE).len(), 4);
    }
}
