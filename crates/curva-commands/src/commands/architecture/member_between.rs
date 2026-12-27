//! `Beam` with `BetweenColumns`: a beam from column to column. Picked in order (the default), a beam
//! joins each column to the next. With `Neighbours` a set is picked instead, and a beam joins each
//! two picked columns that stand next to each other on a line along x or y, with no picked column
//! between them. Each beam's ends stop at the columns' centres, until OPO can stop them at the faces.

use super::member::{beam_path, beam_shapes};
use crate::Message;
use crate::recipe::{Context, Made, Value};
use curva_architecture::members::COLUMN_TYPE;
use curva_document::Shape;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// Two columns this close, in millimetres, stand on the same line.
const SAME_LINE_MM: f64 = 5.0;

/// The base point of a column, if the object is one.
fn column_base(cx: &Context<'_>, id: u64) -> Option<Point> {
    let object = cx.doc.opo_object(id)?;
    if object.opo_type != COLUMN_TYPE {
        return None;
    }
    object.inputs.get(PATH)?.first().copied()
}

/// The pairs of columns a beam joins, as indices into `bases`. In order: each to the next. As a
/// set: each two that are neighbours along x or along y, with no other between them.
fn pairs(bases: &[Point], neighbours: bool, tol: f64) -> Vec<(usize, usize)> {
    if !neighbours {
        return (1..bases.len()).map(|i| (i - 1, i)).collect();
    }
    let mut out = Vec::new();
    for i in 0..bases.len() {
        for j in i + 1..bases.len() {
            let (a, b) = (bases[i], bases[j]);
            let same_y = (a[1] - b[1]).abs() <= tol;
            let same_x = (a[0] - b[0]).abs() <= tol;
            if !same_x && !same_y {
                continue;
            }
            let between = |c: &Point| {
                if same_y {
                    (c[1] - a[1]).abs() <= tol
                        && c[0] > a[0].min(b[0]) + tol
                        && c[0] < a[0].max(b[0]) - tol
                } else {
                    (c[0] - a[0]).abs() <= tol
                        && c[1] > a[1].min(b[1]) + tol
                        && c[1] < a[1].max(b[1]) - tol
                }
            };
            if !bases.iter().any(between) {
                out.push((i, j));
            }
        }
    }
    out
}

/// The beams between the picked columns: one per pair, each on its columns' level and elevation.
pub(super) fn beams_between(cx: &Context<'_>) -> Result<Made, Message> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return Ok(Made::default());
    };
    let bases: Vec<Point> = ids.iter().filter_map(|&id| column_base(cx, id)).collect();
    let unit = cx.doc.state().unit.millimetres();
    let tol = SAME_LINE_MM / unit;
    let neighbours = cx.toggle(super::member::NEIGHBOURS);
    let mut add: Vec<Shape> = Vec::new();
    for (i, j) in pairs(&bases, neighbours, tol) {
        let (a, b) = (bases[i], bases[j]);
        // Both ends at the first column's height, so the beam is level as the columns stand.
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
    use super::pairs;
    use curva_kernel::Point;

    fn p(x: f64, y: f64) -> Point {
        [x, y, 0.0]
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

    use crate::commands::run;
    use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};

    fn members(doc: &Document, opo_type: &str) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == opo_type)
            .cloned()
            .collect()
    }

    /// Columns clicked at each spot, in order, and their object ids in that order.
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

    #[test]
    fn a_column_between_two_others_on_a_line_stops_the_join_across_it() {
        // Along x at y = 0: 0, 3000 and 6000. The beams are 0 to 3000 and 3000 to 6000, not 0 to 6000.
        let bases = [p(0.0, 0.0), p(3000.0, 0.0), p(6000.0, 0.0)];
        let found = pairs(&bases, true, 1.0);
        assert_eq!(found, vec![(0, 1), (1, 2)]);
    }
}
