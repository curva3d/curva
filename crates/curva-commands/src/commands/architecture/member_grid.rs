//! `Grid` for `Column` and `Beam`. The guides are the picked lines and polylines (a box round
//! them is picked by selecting them first). `Column`: one column at each crossing of the guides.
//! `Beam`: a beam along each guide between neighbouring crossings, its ends at the columns' top
//! where a column stands, and at the level plus the elevation where none does. A crossing counts
//! only inside both guides' lengths. A crossing that already has a column of the same level is
//! skipped, and the number skipped is reported. One run is one undo step.

use super::beam_curves::beam_segments;
use super::member::{ELEVATION, beam_shapes, column_object, column_path, section};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made};
use curva_architecture::members::COLUMN_TYPE;
use curva_document::opo::{OpoObject, PATH};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

/// Two plan points closer than this, in millimetres, are one point.
const SAME_MM: f64 = 1.0;
/// Below this, two guides are parallel and cross nowhere.
const PARALLEL: f64 = 1e-12;
/// How far past a guide's end, as a fraction of its length, a crossing may lie and still count.
const ENDS: f64 = 1e-9;

/// A guide's piece: one straight segment, in plan.
type Piece = (Point, Point);

/// The pieces of the picked guides, and how many picked curves are not lines or polylines (or
/// have no length).
fn pieces(cx: &Context<'_>) -> (Vec<Piece>, usize) {
    let mut out = Vec::new();
    let mut left_out = 0;
    for &id in objects(cx, 0) {
        let segments = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .and_then(beam_segments);
        match segments {
            Some(segments) if !segments.is_empty() => out.extend(segments),
            _ => left_out += 1,
        }
    }
    (out, left_out)
}

fn sub(a: Point, b: Point) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// Where two pieces cross in plan, inside both: the point, and the place along each piece (0 at
/// its start, 1 at its end). None when they are parallel or cross outside either.
fn crossing(a: Piece, b: Piece) -> Option<(Point, f64, f64)> {
    let r = sub(a.1, a.0);
    let s = sub(b.1, b.0);
    let d = sub(b.0, a.0);
    let denom = cross(r, s);
    if denom.abs() < PARALLEL {
        return None;
    }
    let t = cross(d, s) / denom;
    let u = cross(d, r) / denom;
    if t < -ENDS || t > 1.0 + ENDS || u < -ENDS || u > 1.0 + ENDS {
        return None;
    }
    let t = t.clamp(0.0, 1.0);
    let u = u.clamp(0.0, 1.0);
    Some(([a.0[0] + t * r[0], a.0[1] + t * r[1], 0.0], t, u))
}

/// The distance between two points in plan.
fn plan_distance(a: Point, b: Point) -> f64 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

/// The tolerance for two plan points to be one, in the model's unit.
fn tolerance(cx: &Context<'_>) -> f64 {
    SAME_MM / cx.doc.state().unit.millimetres()
}

/// The column of the current level standing at a plan point, if one does.
fn column_at<'a>(doc: &'a Document, at: Point, level: Option<u64>, tol: f64) -> Option<&'a OpoObject> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .find(|o| {
            o.opo_type == COLUMN_TYPE
                && o.level.map(|l| l.id) == level
                && o.inputs
                    .get(PATH)
                    .and_then(|p| p.first())
                    .is_some_and(|base| plan_distance(*base, at) <= tol)
        })
}

/// Where a beam's end at a plan point stands: at the top of the column there, else at the level
/// plus the elevation.
fn top_at(cx: &Context<'_>, at: Point, level: Option<u64>, tol: f64, elevation: f64) -> Point {
    let z = column_at(cx.doc, at, level, tol)
        .and_then(|c| c.inputs.get(PATH))
        .and_then(|p| p.last())
        .map_or(elevation, |top| top[2]);
    [at[0], at[1], z]
}

/// The distinct points of a list, in order; a point within `tol` of an earlier one is dropped.
fn distinct(points: impl IntoIterator<Item = Point>, tol: f64) -> Vec<Point> {
    let mut kept: Vec<Point> = Vec::new();
    for p in points {
        if !kept.iter().any(|k| plan_distance(*k, p) <= tol) {
            kept.push(p);
        }
    }
    kept
}

/// Every crossing of the pieces, each once.
fn crossings(pieces: &[Piece], tol: f64) -> Vec<Point> {
    let mut found = Vec::new();
    for i in 0..pieces.len() {
        for j in i + 1..pieces.len() {
            if let Some((p, _, _)) = crossing(pieces[i], pieces[j]) {
                found.push(p);
            }
        }
    }
    distinct(found, tol)
}

/// The outline in plan of a column at a crossing, for the preview: its section's rectangle.
fn column_outline(cx: &Context<'_>, at: Point) -> Option<Shape> {
    let unit = cx.doc.state().unit.millimetres();
    let sec = section(cx, unit, "Centre");
    let (w, d) = (sec.width / unit / 2.0, sec.depth / unit / 2.0);
    let z = column_path(cx, at)[0][2];
    let corners = vec![
        [at[0] - w, at[1] - d, z],
        [at[0] + w, at[1] - d, z],
        [at[0] + w, at[1] + d, z],
        [at[0] - w, at[1] + d, z],
    ];
    Curve::polyline(corners, true).ok().map(Shape::Curve)
}

/// `Grid` for `Column`: a column at each crossing of the picked guides that has none yet.
pub(super) fn grid_columns(cx: &Context<'_>) -> Result<Made, Message> {
    if objects(cx, 0).is_empty() {
        if cx.previewing {
            return Ok(Made::default());
        }
        return Err(Message::new("error.grid.pick"));
    }
    let (pieces, _) = pieces(cx);
    let tol = tolerance(cx);
    let found = crossings(&pieces, tol);
    if found.is_empty() && !cx.previewing {
        return Err(Message::new("error.grid.none"));
    }
    let level = cx.doc.state().levels.current().map(|l| l.id);
    let mut add = Vec::new();
    let mut skipped = 0;
    for at in found {
        if column_at(cx.doc, at, level, tol).is_some() {
            skipped += 1;
        } else if cx.previewing {
            add.extend(column_outline(cx, at));
        } else {
            add.push(Shape::Opo(column_object(cx, column_path(cx, at))));
        }
    }
    if cx.previewing {
        return Ok(Made {
            add,
            ..Made::default()
        });
    }
    let made = add.len();
    Ok(Made {
        add,
        message: Some(Message::with(
            "done.column.grid",
            vec![made.to_string(), skipped.to_string()],
        )),
        ..Made::default()
    })
}

/// `Grid` for `Beam`: a beam along each guide between each pair of neighbouring crossings.
pub(super) fn grid_beams(cx: &Context<'_>) -> Result<Made, Message> {
    if objects(cx, 0).is_empty() {
        if cx.previewing {
            return Ok(Made::default());
        }
        return Err(Message::new("error.grid.pick"));
    }
    let (pieces, left_out) = pieces(cx);
    let tol = tolerance(cx);
    let level_id = cx.doc.state().levels.current().map(|l| l.id);
    let elevation = cx.doc.state().levels.current().map_or(0.0, |l| l.elevation)
        + cx.number(ELEVATION);
    let mut paths: Vec<[Point; 2]> = Vec::new();
    for (i, &piece) in pieces.iter().enumerate() {
        // The crossings on this guide, by their place along it.
        let mut marks: Vec<(f64, Point)> = Vec::new();
        for (j, &other) in pieces.iter().enumerate() {
            if i != j
                && let Some((p, t, _)) = crossing(piece, other)
            {
                marks.push((t, p));
            }
        }
        marks.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ordered = distinct(marks.into_iter().map(|(_, p)| p), tol);
        for pair in ordered.windows(2) {
            paths.push([
                top_at(cx, pair[0], level_id, tol, elevation),
                top_at(cx, pair[1], level_id, tol, elevation),
            ]);
        }
    }
    if cx.previewing {
        // The preview shows each beam as its line, which is quick for a whole grid.
        let add = paths
            .iter()
            .filter_map(|p| Curve::line(p[0], p[1]).ok().map(Shape::Curve))
            .collect();
        return Ok(Made {
            add,
            ..Made::default()
        });
    }
    if paths.is_empty() {
        return Err(Message::new("error.grid.none"));
    }
    let mut add = Vec::new();
    for path in &paths {
        add.extend(beam_shapes(cx, *path)?);
    }
    Ok(Made {
        add,
        message: Some(Message::with(
            "done.beam.grid",
            vec![paths.len().to_string(), left_out.to_string()],
        )),
        ..Made::default()
    })
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
    use curva_document::opo::{OpoObject, PATH};
    use curva_document::{Document, Unit};

    fn members(doc: &Document, opo_type: &str) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == opo_type)
            .cloned()
            .collect()
    }

    /// The ids of every object now in the model: the guides, once they are all drawn.
    fn all_ids(doc: &Document) -> Vec<u64> {
        doc.state().objects.iter().map(|o| o.id).collect()
    }

    /// A 3 by 4 grid of guides: three across, four down, `spacing` mm apart.
    fn grid_guides(doc: &mut Document, spacing: f64, angle: f64) {
        let (s, c) = angle.to_radians().sin_cos();
        let at = |x: f64, y: f64| format!("{},{}", x * c - y * s, x * s + y * c);
        let span = 4.0 * spacing;
        for i in 0..3 {
            let x = i as f64 * spacing;
            let (a, b) = (at(x, -spacing), at(x, span));
            run(doc, &["line", a.as_str(), b.as_str()]);
        }
        for j in 0..4 {
            let y = j as f64 * spacing;
            let (a, b) = (at(-spacing, y), at(span - spacing, y));
            run(doc, &["line", a.as_str(), b.as_str()]);
        }
    }

    fn guide_count(doc: &Document) -> usize {
        doc.state().objects.iter().filter(|o| matches!(o.shape, curva_document::Shape::Curve(_))).count()
    }

    #[test]
    fn a_three_by_four_grid_gives_twelve_columns() {
        let mut doc = Document::default();
        grid_guides(&mut doc, 3000.0, 0.0);
        assert_eq!(guide_count(&doc), 7);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["column", "grid"]);
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 12);
    }

    #[test]
    fn a_tilted_grid_gives_twelve_columns_at_its_crossings() {
        let mut doc = Document::default();
        grid_guides(&mut doc, 3000.0, 30.0);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["column", "grid"]);
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 12);
    }

    #[test]
    fn a_second_run_on_the_same_grid_adds_no_columns() {
        let mut doc = Document::default();
        grid_guides(&mut doc, 3000.0, 0.0);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["column", "grid"]);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["column", "grid"]);
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 12);
    }

    #[test]
    fn a_grid_run_is_one_undo_step() {
        let mut doc = Document::default();
        grid_guides(&mut doc, 3000.0, 0.0);
        let guides = guide_count(&doc);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["column", "grid"]);
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 12);
        assert!(doc.undo());
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 0);
        assert_eq!(guide_count(&doc), guides, "the guides stay");
    }

    #[test]
    fn in_a_metre_model_the_columns_stand_at_the_crossings_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        grid_guides(&mut doc, 3.0, 0.0);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["column", "grid"]);
        let columns = members(&doc, COLUMN_TYPE);
        assert_eq!(columns.len(), 12);
        let far = columns
            .iter()
            .any(|c| (c.inputs[PATH][0][0] - 6.0).abs() < 1e-9 && (c.inputs[PATH][0][1] - 9.0).abs() < 1e-9);
        assert!(far, "a column at (6, 9) m");
    }

    #[test]
    fn a_crossing_outside_a_guide_does_not_count() {
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "0,3000"]);
        run(&mut doc, &["line", "-1000,5000", "1000,5000"]);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["column", "grid"]);
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 0);
    }

    #[test]
    fn a_column_already_at_a_crossing_is_skipped() {
        let mut doc = Document::default();
        grid_guides(&mut doc, 3000.0, 0.0);
        run(&mut doc, &["column", "0,0"]);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["column", "grid"]);
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 12, "one already there and eleven new");
    }

    #[test]
    fn a_beam_grid_runs_along_each_guide_between_neighbouring_crossings() {
        let mut doc = Document::default();
        grid_guides(&mut doc, 3000.0, 0.0);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["beam", "grid"]);
        // Each of three across guides crosses four down guides: three beams; each of four down
        // guides crosses three across guides: two beams. Nine plus eight.
        assert_eq!(members(&doc, BEAM_TYPE).len(), 17);
    }

    #[test]
    fn a_beam_grid_is_one_undo_step() {
        let mut doc = Document::default();
        grid_guides(&mut doc, 3000.0, 0.0);
        doc.select(&all_ids(&doc));
        run(&mut doc, &["beam", "grid"]);
        assert!(doc.undo());
        assert_eq!(members(&doc, BEAM_TYPE).len(), 0);
    }
}
