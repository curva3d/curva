//! `ArrayCrv`, as in Rhino: copies objects along a curve, each turned with the curve from its
//! start (Freeform, the default, #738). Options: `Roadlike` turns them about the vertical only,
//! so they stay upright; `NoRotation` only moves them; `Distance` takes a spacing along the path
//! instead of a number of items. Rules here follow the plain meaning, not yet confirmed in Rhino.

use crate::commands::{
    ask_objects, curve_at, geometry_failed, ghosts, objects_or_selection, unexpected,
};
use crate::recipe::on_curve;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_kernel::{Curve, KernelError, Point, Similarity, Spline, cross, dot, gap, sub, unit};

/// Most items along a curve.
const MOST_ITEMS: usize = 10_000;
/// Most items previewed, so that a large array does not stall the window.
const MOST_PREVIEWED: usize = 200;

const NO_ROTATION: &str = "NoRotation";
const ROADLIKE: &str = "Roadlike";
const DISTANCE: &str = "Distance";
const BASEPOINT: &str = "Basepoint";

/// How the copies turn along the path.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Orientation {
    /// Turned with the curve, all the way (Rhino's Freeform).
    #[default]
    Freeform,
    /// Turned about the vertical only, so they stay upright (Rhino's Roadlike).
    Roadlike,
    /// Only moved (Rhino's NoRotation).
    Still,
}

/// How the places along the path are chosen.
#[derive(Clone, Copy)]
enum Spacing {
    /// This many items, the first and last on the path's ends for an open path.
    Items(usize),
    /// A place every this length from the path's start; what is left over is at the end.
    Distance(f64),
}

/// The running command.
#[derive(Default)]
pub struct ArrayCrv {
    ids: Option<Vec<u64>>,
    path: Option<Curve>,
    orientation: Orientation,
    /// Whether the typed number is a distance rather than a count.
    distance: bool,
    /// The point that lands on each place, if one was picked; the first place's copies are then
    /// moved too, so that the original goes onto the first place.
    base: Option<Point>,
    /// Waiting for the base point to be picked.
    picking_base: bool,
}

fn valid_items(typed: f64) -> Option<usize> {
    (typed >= 2.0 && typed.fract() == 0.0 && typed <= MOST_ITEMS as f64).then_some(typed as usize)
}

fn valid_distance(typed: f64) -> Option<f64> {
    (typed.is_finite() && typed > 0.0).then_some(typed)
}

/// The places on the path, the first being where the originals are. The path is closed when its
/// two ends are nearer than `closed_gap`, the model unit's tolerance.
fn places(path: &Curve, spacing: Spacing, closed_gap: f64) -> Result<Vec<Point>, KernelError> {
    match spacing {
        Spacing::Items(items) => {
            let closed = {
                let samples = path.sample()?;
                gap(samples[0], samples[samples.len() - 1]) < closed_gap
            };
            // An open curve needs at least one item to take the place of its start; zero items
            // would underflow the count.
            let Some(segments) = (if closed {
                Some(items)
            } else {
                items.checked_sub(1)
            }) else {
                return Err(KernelError("an array needs at least one item".to_owned()));
            };
            path.divided(segments)
        }
        Spacing::Distance(by) => path.divided_by_length(by),
    }
}

/// The turn about the vertical through `first` that takes the horizontal part of `a` to that of
/// `b`, so that the copy follows the path's heading and stays upright.
fn upright_turn(first: Point, a: Point, b: Point) -> Option<Similarity> {
    let (a, b) = (unit([a[0], a[1], 0.0])?, unit([b[0], b[1], 0.0])?);
    let angle = cross(a, b)[2].atan2(dot(a, b));
    (angle.abs() > 1e-12).then(|| Similarity::rotation(first, [0.0, 0.0, 1.0], angle))
}

/// The move and turn for each place on the path. Without a base point, the first place is the
/// originals' own, so it is left out; with one, the first place is included, its move taking the
/// originals onto it. Each move is from the base point (the first place without one) to the
/// place, with the turn about that point, by the orientation chosen (none when only moving, or
/// where the direction is the same).
fn moves(
    path: &Curve,
    spacing: Spacing,
    orientation: Orientation,
    base: Option<Point>,
    closed_gap: f64,
) -> Result<Vec<(Point, Option<Similarity>)>, KernelError> {
    let places = places(path, spacing, closed_gap)?;
    let Some(&first) = places.first() else {
        return Ok(Vec::new());
    };
    let anchor = base.unwrap_or(first);
    let spline = Spline::of(path)?;
    let direction = |p: Point| unit(spline.derivative(spline.closest(p)));
    let start = direction(first);
    Ok(places
        .into_iter()
        .enumerate()
        .filter(|(index, _)| base.is_some() || *index > 0)
        .map(|(_, p)| {
            let turn = match (orientation, start, direction(p)) {
                (Orientation::Freeform, Some(a), Some(b)) => {
                    let axis = cross(a, b);
                    let angle = dot(axis, axis).sqrt().atan2(dot(a, b));
                    unit(axis).map(|axis| Similarity::rotation(anchor, axis, angle))
                }
                (Orientation::Roadlike, Some(a), Some(b)) => upright_turn(anchor, a, b),
                _ => None,
            };
            (sub(p, anchor), turn)
        })
        .collect())
}

impl ArrayCrv {
    /// How many items, or a distance, with the options offered.
    fn ask_items(&self) -> Step {
        Step::Ask(Request {
            options: vec![NO_ROTATION, ROADLIKE, DISTANCE, BASEPOINT],
            ..Request::new("prompt.arraycrv.items", Kind::Number)
        })
    }

    /// What a typed number means, given the options chosen.
    fn spacing(&self, typed: f64) -> Option<Spacing> {
        if self.distance {
            valid_distance(typed).map(Spacing::Distance)
        } else {
            valid_items(typed).map(Spacing::Items)
        }
    }
}

impl ArrayCrv {
    /// An option chosen by name: a toggle flips, and `Basepoint` asks for its point next.
    fn choose(&mut self, name: &str) -> Step {
        match name {
            BASEPOINT => {
                self.picking_base = true;
                return Step::Ask(Request::new("prompt.arraycrv.basepoint", Kind::Point));
            }
            NO_ROTATION => {
                self.orientation = if self.orientation == Orientation::Still {
                    Orientation::Freeform
                } else {
                    Orientation::Still
                };
            }
            ROADLIKE => {
                self.orientation = if self.orientation == Orientation::Roadlike {
                    Orientation::Freeform
                } else {
                    Orientation::Roadlike
                };
            }
            DISTANCE => self.distance = !self.distance,
            _ => {}
        }
        self.ask_items()
    }

    /// Makes the copies along the path, then moves the originals if a base point was picked.
    fn make(&self, doc: &mut Document, ids: &[u64], path: &Curve, spacing: Spacing) -> Step {
        let closed_gap = doc.state().unit.tolerance();
        match moves(path, spacing, self.orientation, self.base, closed_gap) {
            Ok(list) => {
                let mut made = 0;
                // With a base point, the first entry moves the originals onto the first place.
                // That is done last, so the copies are made from the originals as they were.
                let mut list = list.into_iter();
                let first = if self.base.is_some() {
                    list.next()
                } else {
                    None
                };
                for (by, turn) in list {
                    let copies = match turn {
                        Some(turn) => {
                            let turned = doc.copy_transformed(ids, &turn);
                            doc.translate(&turned, by);
                            turned
                        }
                        None => doc.copy(ids, by),
                    };
                    made += copies.len();
                }
                if let Some((by, turn)) = first {
                    if let Some(turn) = &turn {
                        doc.transform(ids, turn);
                    }
                    doc.translate(ids, by);
                }
                Step::Done(Some(Message::with("done.array", vec![made.to_string()])))
            }
            Err(error) => geometry_failed(&error),
        }
    }
}

impl Command for ArrayCrv {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.arraycrv.objects");
            };
            self.ids = Some(chosen);
            return Step::Ask(Request::new("prompt.arraycrv.path", Kind::PickPart));
        };
        match (&self.path, answer) {
            (None, Some(Answer::Point(at))) => {
                let on = curve_at(doc, at, on_curve(doc.state().unit)).ok().flatten();
                let Some((_, path)) = on else {
                    return Step::Ask(Request::new("prompt.arraycrv.path", Kind::PickPart));
                };
                self.path = Some(path);
                self.ask_items()
            }
            (Some(_), Some(Answer::Point(at))) if self.picking_base => {
                self.picking_base = false;
                self.base = Some(at);
                self.ask_items()
            }
            (Some(_), Some(Answer::Option(name))) => self.choose(name),
            (Some(path), Some(Answer::Number(typed))) => {
                let Some(spacing) = self.spacing(typed) else {
                    let key = if self.distance {
                        "error.bad_spacing"
                    } else {
                        "error.bad_items"
                    };
                    return Step::Failed(Message::new(key));
                };
                self.make(doc, &ids, path, spacing)
            }
            _ => unexpected(),
        }
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let (Some(ids), Some(path), Some(spacing)) = (
            &self.ids,
            &self.path,
            live.number.and_then(|typed| self.spacing(typed)),
        ) else {
            return Vec::new();
        };
        moves(
            path,
            spacing,
            self.orientation,
            self.base,
            doc.state().unit.tolerance(),
        )
        .unwrap_or_default()
        .into_iter()
        .take(MOST_PREVIEWED)
        .flat_map(|(by, turn)| {
            ghosts(doc, ids, |curve| match &turn {
                Some(turn) => curve.mapped(turn).translated(by),
                None => curve.translated(by),
            })
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::{Curve, Point};

    fn start() -> (Document, Processor) {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0, 5.0, 0.0], [1.0, 5.0, 0.0]).unwrap());
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "arraycrv");
        processor.click(&mut doc, [3.0, 0.0, 0.0]);
        (doc, processor)
    }

    fn starts(doc: &Document) -> Vec<Point> {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().sample().unwrap()[0])
            .collect()
    }

    /// Zero items on an open curve used to underflow the count and panic.
    #[test]
    fn zero_items_on_an_open_curve_is_an_error_not_a_crash() {
        let path = Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap();
        assert!(super::places(&path, super::Spacing::Items(0), 1e-3).is_err());
    }

    /// Four sides of `side`, then a last point `gap` from the start: closed when the gap is
    /// within the closed gap.
    fn square_path(side: f64, gap: f64) -> Curve {
        let points = vec![
            [0.0; 3],
            [side, 0.0, 0.0],
            [side, side, 0.0],
            [0.0, side, 0.0],
            [gap, 0.0, 0.0],
        ];
        Curve::polyline(points, false).unwrap()
    }

    /// Hand-worked, in millimetres: the sides are 1000 mm, so the path is 4000 mm long. With a
    /// gap of 0.005 mm the path is closed, and three items are at 0, 1/3 and 2/3 of it, so the
    /// second is at (1000 mm, 333.33 mm). With a gap of 5 mm it is open, and the three items are
    /// at 0, half and the end. The open path runs three sides of 1000 mm and then the last run
    /// from the corner (0, 1000) to the gap's end, which is √(5² + 1000²) = 1000.0125 mm long. Its
    /// length is 4000.0125 mm, so the middle item is at 2000.00625 mm: 0.00625 mm past the corner
    /// (1000, 1000) along the top side, at (999.99375 mm, 1000 mm). The unit's tolerance is
    /// 0.01 mm in mm, 1 mm in m, 0.0254 mm in in and 0.03048 mm in ft, so 0.005 mm closes in every
    /// unit and 5 mm opens in every unit. The check is the same in each unit, scaled.
    #[test]
    fn the_closed_gap_is_the_units_tolerance_in_every_unit() {
        use curva_document::Unit;
        for unit in [Unit::Millimetres, Unit::Metres, Unit::Feet, Unit::Inches] {
            let per_mm = 1.0 / unit.millimetres();
            let side = 1000.0 * per_mm;
            let tolerance = unit.tolerance();
            let closed = super::places(
                &square_path(side, 0.005 * per_mm),
                super::Spacing::Items(3),
                tolerance,
            )
            .expect("a closed path");
            let open = super::places(
                &square_path(side, 5.0 * per_mm),
                super::Spacing::Items(3),
                tolerance,
            )
            .expect("an open path");
            let near = |p: Point, want: [f64; 2]| {
                (p[0] - want[0]).abs() < 1e-6 * side && (p[1] - want[1]).abs() < 1e-6 * side
            };
            assert!(
                near(closed[1], [side, side / 3.0]),
                "{unit:?} closed: {:?}",
                closed[1]
            );
            // The last run is √(gap² + side²) long, so the middle item is (run - side) / 2 short
            // of the corner along the top side.
            let run = (side * side + (5.0 * per_mm).powi(2)).sqrt();
            let short = (run - side) / 2.0;
            assert!(
                near(open[1], [side - short, side]),
                "{unit:?} open: {:?}",
                open[1]
            );
        }
    }

    #[test]
    fn copies_spread_evenly_to_the_end_of_the_path() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "3");
        let found = starts(&doc);
        assert_eq!(found.len(), 4);
        assert!(found.contains(&[5.0, 5.0, 0.0]));
        assert!(found.contains(&[10.0, 5.0, 0.0]));
    }

    #[test]
    fn a_bad_count_makes_nothing() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "1");
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn the_preview_follows_a_typed_count() {
        let (doc, processor) = start();
        assert_eq!(processor.preview(&doc, None, "4").len(), 3);
    }
}

#[cfg(test)]
mod freeform {
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn copies_turn_with_the_curve_as_in_rhino() {
        let mut doc = Document::default();
        let cube = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.add(
            Curve::arc(
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [0.0, 10.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            )
            .unwrap(),
        );
        doc.select(&[cube]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "arraycrv");
        processor.click(&mut doc, [10.0, 0.0, 0.0]);
        processor.submit(&mut doc, "5");
        // Rhino 8: the copy at the arc's end is turned a quarter turn, at (-1, 0, 0)-(0, 1, 1).
        let (low, high) = doc
            .state()
            .objects
            .last()
            .unwrap()
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
        assert!(
            near(low, [-1.0, 0.0, 0.0]) && near(high, [0.0, 1.0, 1.0]),
            "{low:?} {high:?}"
        );
    }
}

#[cfg(test)]
mod options {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::{Body, Curve, Point};

    /// A short line at y 5, and a path along the x axis from 0 to 10.
    pub(super) fn start(path: Curve) -> (Document, Processor) {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0, 5.0, 0.0], [1.0, 5.0, 0.0]).unwrap());
        doc.add(path);
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "arraycrv");
        processor.click(&mut doc, [3.0, 0.0, 0.0]);
        (doc, processor)
    }

    pub(super) fn starts(doc: &Document) -> Vec<Point> {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().sample().unwrap()[0])
            .collect()
    }

    fn line_along_x() -> Curve {
        Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap()
    }

    #[test]
    fn distance_places_copies_from_the_start_with_the_rest_at_the_end() {
        let (mut doc, mut processor) = start(line_along_x());
        processor.submit(&mut doc, "Distance");
        processor.submit(&mut doc, "3");
        // Places at 0, 3, 6 and 9 along the 10-long path; the leftover 1 stays at the end.
        assert_eq!(doc.state().objects.len(), 2 + 3);
        let found = starts(&doc);
        assert!(found.contains(&[3.0, 5.0, 0.0]));
        assert!(found.contains(&[6.0, 5.0, 0.0]));
        assert!(found.contains(&[9.0, 5.0, 0.0]));
        assert!(!found.contains(&[10.0, 5.0, 0.0]));
    }

    #[test]
    fn distance_that_fits_exactly_lands_an_item_on_the_end() {
        let (mut doc, mut processor) = start(line_along_x());
        processor.submit(&mut doc, "Distance");
        processor.submit(&mut doc, "2.5");
        // 0, 2.5, 5, 7.5 and 10: four copies after the original.
        assert_eq!(doc.state().objects.len(), 2 + 4);
        assert!(starts(&doc).contains(&[10.0, 5.0, 0.0]));
    }

    #[test]
    fn a_bad_distance_makes_nothing() {
        let (mut doc, mut processor) = start(line_along_x());
        processor.submit(&mut doc, "Distance");
        processor.submit(&mut doc, "0");
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn roadlike_keeps_copies_upright_on_a_rising_path() {
        // The path climbs at 45 degrees along x; a Freeform copy would tilt, a Roadlike one only
        // moves. Its heading is the same horizontally, so it is not turned at all.
        let rising = Curve::line([0.0; 3], [10.0, 0.0, 10.0]).unwrap();
        let mut doc = Document::default();
        let cube = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.add(rising);
        doc.select(&[cube]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "arraycrv");
        processor.click(&mut doc, [5.0, 0.0, 5.0]);
        processor.submit(&mut doc, "Roadlike");
        processor.submit(&mut doc, "3");
        // Places at (0,0,0), (5,0,5) and (10,0,10): the last copy is the cube moved by (10,0,10).
        let (low, high) = doc
            .state()
            .objects
            .last()
            .unwrap()
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
        assert!(
            near(low, [10.0, 0.0, 10.0]) && near(high, [11.0, 1.0, 11.0]),
            "{low:?} {high:?}"
        );
    }
}

#[cfg(test)]
mod basepoint {
    use super::options::start as options_start;
    use curva_kernel::{Curve, Point};

    #[test]
    fn the_base_point_lands_on_each_place_including_the_first() {
        // The original's base point (0,5,0) is moved onto the path's start, then copies go on
        // every 3 along the 10-long path: each has its base point at 0, 3, 6 and 9.
        let (mut doc, mut processor) =
            options_start(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        processor.submit(&mut doc, "Basepoint");
        processor.click(&mut doc, [0.0, 5.0, 0.0]);
        processor.submit(&mut doc, "Distance");
        processor.submit(&mut doc, "3");
        assert_eq!(doc.state().objects.len(), 5);
        let found: Vec<Point> = super::options::starts(&doc);
        for x in [0.0, 3.0, 6.0, 9.0] {
            assert!(found.contains(&[x, 0.0, 0.0]), "{x}: {found:?}");
        }
    }
}
