//! `WallSetPath` (spec `docs/specs/opo-walls-and-doors.md` §3, after VisualARQ's): pick a wall,
//! then a line or polyline, and the wall follows the curve. Its path becomes the curve's straight
//! run, and the wall rebuilds from it as a grip move does.

use super::wall_shapes::straight_run;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::doors::{DOOR_TYPE, DoorSize};
use curva_architecture::walls::{Detail, WALL_TYPE, WallSettings, build_walls};
use curva_document::Shape;
use curva_kernel::Point;

/// A door's nominal width when its object gives none: the door type's 900 mm.
const DEFAULT_DOOR_WIDTH_MM: f64 = 900.0;
/// Slack, in the model's unit, when a door's end meets the end of the path.
const FIT_TOLERANCE: f64 = 1e-6;

/// The recipe.
#[derive(Default)]
pub struct WallSetPath;

impl Recipe for WallSetPath {
    const NAME: &'static str = "wallsetpath";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.wallsetpath.wall").one(),
            StepDef::objects("prompt.wallsetpath.curve").curves().one(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&wall) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let is_wall = cx
            .doc
            .opo_object(wall)
            .is_some_and(|object| object.opo_type == WALL_TYPE);
        if !is_wall {
            return Err(Message::new("error.wallsetpath.not_wall"));
        }
        let Some(&curve_id) = objects(cx, 1).first() else {
            return Ok(Made::default());
        };
        let run = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == curve_id)
            .and_then(|o| o.shape.curve())
            .and_then(straight_run)
            .ok_or_else(|| Message::new("error.wallsetpath.straight"))?;
        // Repeated points are no corners; a path with no length at all is no path.
        let run = without_repeats(&run);
        if run.len() < 2 {
            return Err(Message::new("error.wallsetpath.short"));
        }
        if cx.previewing {
            return preview(cx, wall, &run);
        }
        // A door keeps its distance along the path; one whose width no longer fits within the
        // new length is taken away, and the command line says how many (never silently).
        let unit = cx.doc.state().unit.millimetres();
        let length: f64 = run
            .windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum();
        let mut gone = Vec::new();
        for door in cx.doc.hosted_by(wall) {
            let Some(object) = cx.doc.opo_object(door).filter(|o| o.opo_type == DOOR_TYPE) else {
                continue;
            };
            let Some(host) = object.host.as_ref() else {
                continue;
            };
            let width = DoorSize::from_values(&object.values)
                .width
                .unwrap_or(DEFAULT_DOOR_WIDTH_MM)
                / unit;
            let half = width / 2.0;
            if host.distance - half < -FIT_TOLERANCE
                || host.distance + half > length + FIT_TOLERANCE
            {
                gone.push(door);
            }
        }
        let message = (!gone.is_empty())
            .then(|| Message::with("done.wallsetpath.removed", vec![gone.len().to_string()]));
        Ok(Made {
            edits: vec![Edit::WallPath(wall, run)],
            remove: gone,
            message,
            ..Made::default()
        })
    }
}

/// The run without points that repeat the one before, so no zero-length piece is left.
fn without_repeats(run: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(run.len());
    for &p in run {
        if out.last().is_none_or(|q| curva_kernel::gap(*q, p) > 1e-9) {
            out.push(p);
        }
    }
    out
}

/// While the command runs: the wall on its new path, built as plain solids as `Wall`'s preview
/// is, with the wall's own height and alignment. The wall it replaces is still there until the
/// command ends.
fn preview(cx: &Context<'_>, wall: u64, run: &[Point]) -> Result<Made, Message> {
    let unit = cx.doc.state().unit.millimetres();
    let settings = cx
        .doc
        .opo_object(wall)
        .map(|o| WallSettings::from_values(&o.values))
        .unwrap_or_default();
    let mm: Vec<Point> = run.iter().map(|p| p.map(|c| c * unit)).collect();
    let failed = |e: &dyn std::fmt::Display| Message::with("error.geometry", vec![e.to_string()]);
    let built = build_walls(&[mm], &settings, Detail::Medium).map_err(|e| failed(&e))?;
    let back = 1.0 / unit;
    let scale = [
        [back, 0.0, 0.0, 0.0],
        [0.0, back, 0.0, 0.0],
        [0.0, 0.0, back, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut add = Vec::new();
    for body in built.solids {
        add.push(Shape::Body(if (unit - 1.0).abs() < f64::EPSILON {
            body
        } else {
            body.transformed(scale).map_err(|e| failed(&e))?
        }));
    }
    Ok(Made {
        add,
        ..Made::default()
    })
}

#[cfg(test)]
mod tests {
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};
    use curva_kernel::Curve;

    fn wall_path(doc: &Document, wall: u64) -> Vec<[f64; 3]> {
        doc.opo_object(wall)
            .and_then(|o| o.inputs.get(PATH).cloned())
            .expect("a path")
    }

    #[test]
    fn a_wall_follows_the_picked_line() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let line = doc.add(Curve::Line {
            start: [0.0, 3000.0, 0.0],
            end: [4000.0, 3000.0, 0.0],
        });
        // The wall, then the line, then Enter.
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsetpath");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        assert_eq!(
            wall_path(&doc, wall),
            vec![[0.0, 3000.0, 0.0], [4000.0, 3000.0, 0.0]]
        );
    }

    #[test]
    fn a_curved_curve_leaves_the_wall_as_it_was() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let arc = doc.add(Curve::circle([0.0, -9000.0, 0.0], 1000.0).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsetpath");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        doc.select(&[arc]);
        processor.submit(&mut doc, "");
        assert_eq!(
            wall_path(&doc, wall),
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]
        );
    }

    /// The volume of a wall object's built solid, in mm³.
    fn wall_volume(doc: &Document, wall: u64) -> f64 {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == wall)
            .and_then(|o| o.shape.as_instance())
            .map(|i| {
                doc.instance_shapes(&i)
                    .iter()
                    .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
                    .sum()
            })
            .unwrap_or(0.0)
    }

    /// A door of 900 × 2100 cut through a 230 mm wall, in mm³.
    const DOOR_CUT: f64 = 900.0 * 2100.0 * 230.0;
    /// Tolerance on a volume, in mm³: far below one door's cut.
    const TOL: f64 = 5e5;

    /// A wall drawn fresh along `points` with the wall command, with no door, its volume.
    fn fresh_volume(points: &[&str]) -> f64 {
        let mut doc = Document::default();
        let mut args = vec!["wall"];
        args.extend_from_slice(points);
        args.push("");
        crate::commands::run(&mut doc, &args);
        let wall = walls_of(&doc)[0];
        wall_volume(&doc, wall)
    }

    /// Two walls drawn as the wall command draws them, A along x then B up from its end: the
    /// two ids.
    fn two_joined_walls() -> (Document, u64, u64) {
        let mut doc = Document::default();
        crate::commands::run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        crate::commands::run(&mut doc, &["wall", "5000,0", "5000,4000", ""]);
        let walls = walls_of(&doc);
        (doc, walls[0], walls[1])
    }

    fn move_wall_to(doc: &mut Document, wall: u64, line: Curve) -> crate::Processor {
        let line = doc.add(line);
        let mut processor = crate::Processor::default();
        processor.submit(doc, "wallsetpath");
        doc.select(&[wall]);
        processor.submit(doc, "");
        doc.select(&[line]);
        processor.submit(doc, "");
        processor
    }

    #[test]
    fn a_door_at_2_m_moved_to_a_longer_line_keeps_its_place_and_volume() {
        let (doc, wall, _) = set_path_over_a_door(2000.0, 8000.0);
        let doors = doc.hosted_by(wall);
        assert_eq!(doors.len(), 1);
        let host = doc.opo_object(doors[0]).and_then(|d| d.host).unwrap();
        assert!((host.distance - 2000.0).abs() < 1e-6);
        let expected = fresh_volume(&["0,0", "8000,0"]) - DOOR_CUT;
        assert!(
            (wall_volume(&doc, wall) - expected).abs() < TOL,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn a_door_at_2_m_moved_onto_a_path_with_a_corner_keeps_its_place_and_volume() {
        let (mut doc, wall, _) = set_path_over_a_door(2000.0, 5000.0);
        // Reset the wall to a corner: the same door, the same distance.
        let corner = Curve::Polyline {
            points: vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 4000.0, 0.0]],
            closed: false,
        };
        move_wall_to(&mut doc, wall, corner);
        let doors = doc.hosted_by(wall);
        assert_eq!(doors.len(), 1, "the door stays");
        let host = doc.opo_object(doors[0]).and_then(|d| d.host).unwrap();
        assert!((host.distance - 2000.0).abs() < 1e-6);
        let expected = fresh_volume(&["0,0", "3000,0", "3000,4000"]) - DOOR_CUT;
        assert!(
            (wall_volume(&doc, wall) - expected).abs() < TOL,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn two_joined_walls_both_rebuild_when_one_is_moved_away() {
        let (mut doc, a, b) = two_joined_walls();
        let joined_a = wall_volume(&doc, a);
        let square_a = 5000.0 * 230.0 * 2700.0;
        // Finding: per-wall volume does not show a join. Joined and square-ended walls differ by
        // about 150 mm³ of 3.1e9, so the volumes below check the rebuild, not the mitre.
        assert!((joined_a - square_a).abs() < TOL, "{joined_a}");
        move_wall_to(
            &mut doc,
            b,
            Curve::Line {
                start: [7000.0, 0.0, 0.0],
                end: [7000.0, 4000.0, 0.0],
            },
        );
        assert!(
            (wall_volume(&doc, a) - square_a).abs() < TOL,
            "A {}",
            wall_volume(&doc, a)
        );
        let expected_b = fresh_volume(&["7000,0", "7000,4000"]);
        assert!(
            (wall_volume(&doc, b) - expected_b).abs() < TOL,
            "B {}",
            wall_volume(&doc, b)
        );
    }

    #[test]
    fn one_undo_brings_back_the_path_the_door_and_the_neighbour() {
        let (mut doc, a, b) = two_joined_walls();
        crate::commands::run(&mut doc, &["door", "5000,2000"]);
        assert_eq!(doc.hosted_by(b).len(), 1, "a door on B");
        let joined_a = wall_volume(&doc, a);
        let joined_b = wall_volume(&doc, b);
        move_wall_to(
            &mut doc,
            b,
            Curve::Line {
                start: [7000.0, 0.0, 0.0],
                end: [7000.0, 4000.0, 0.0],
            },
        );
        assert!(doc.undo(), "one undo");
        let path = doc
            .opo_object(b)
            .and_then(|o| o.inputs.get(PATH).cloned())
            .unwrap();
        assert_eq!(path, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]);
        assert_eq!(doc.hosted_by(b).len(), 1, "the door is back");
        assert!(
            (wall_volume(&doc, a) - joined_a).abs() < TOL,
            "neighbour A is back"
        );
        assert!((wall_volume(&doc, b) - joined_b).abs() < TOL, "B is back");
    }

    #[test]
    fn a_zero_length_line_says_so_and_leaves_the_wall() {
        let mut doc = Document::default();
        crate::commands::run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = walls_of(&doc)[0];
        let before = doc
            .opo_object(wall)
            .and_then(|o| o.inputs.get(PATH).cloned());
        let processor = move_wall_to(
            &mut doc,
            wall,
            Curve::Line {
                start: [1000.0, 0.0, 0.0],
                end: [1000.0, 0.0, 0.0],
            },
        );
        assert!(
            processor.log().iter().any(|l| l.contains("too short")),
            "{:?}",
            processor.log()
        );
        assert_eq!(
            doc.opo_object(wall)
                .and_then(|o| o.inputs.get(PATH).cloned()),
            before
        );
    }

    #[test]
    fn repeated_points_are_no_corners() {
        let mut doc = Document::default();
        crate::commands::run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = walls_of(&doc)[0];
        move_wall_to(
            &mut doc,
            wall,
            Curve::Polyline {
                points: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]],
                closed: false,
            },
        );
        let path = doc
            .opo_object(wall)
            .and_then(|o| o.inputs.get(PATH).cloned())
            .unwrap();
        assert_eq!(path, vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]);
    }

    fn walls_of(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|w| w.opo_type == WALL_TYPE)
            })
            .map(|o| o.id)
            .collect()
    }

    /// A 5 m wall along x with its door at `at` (mm along it), and a new 8 m line for it to
    /// follow. Returns the document, the wall and the processor after WallSetPath.
    fn set_path_over_a_door(at: f64, length: f64) -> (Document, u64, crate::Processor) {
        let mut doc = Document::default();
        crate::commands::run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = walls_of(&doc)[0];
        crate::commands::run(&mut doc, &["door", &format!("{at},300")]);
        let line = doc.add(Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [length, 0.0, 0.0],
        });
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsetpath");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        (doc, wall, processor)
    }

    #[test]
    fn a_door_that_fits_keeps_its_distance_along_the_new_path() {
        let (doc, wall, processor) = set_path_over_a_door(2000.0, 8000.0);
        let doors = doc.hosted_by(wall);
        assert_eq!(doors.len(), 1, "the door stays");
        let host = doc.opo_object(doors[0]).and_then(|d| d.host).unwrap();
        assert!((host.distance - 2000.0).abs() < 1e-6, "{}", host.distance);
        assert!(!processor.log().iter().any(|l| l.contains("did not fit")));
    }

    #[test]
    fn a_door_that_no_longer_fits_is_taken_away_and_said_so() {
        // The door's middle is 4000 mm along, its 900 mm width ends past a 3000 mm path.
        let (doc, wall, processor) = set_path_over_a_door(4000.0, 3000.0);
        assert!(doc.hosted_by(wall).is_empty());
        assert!(
            processor.log().iter().any(|l| l.contains("did not fit")),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn undo_takes_back_the_path_and_the_doors_in_one_step() {
        let (mut doc, wall, _) = set_path_over_a_door(4000.0, 3000.0);
        assert!(doc.undo());
        assert_eq!(doc.hosted_by(wall).len(), 1, "the door is back");
        let path = doc
            .opo_object(wall)
            .and_then(|o| o.inputs.get(PATH).cloned())
            .unwrap();
        assert_eq!(path, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
    }
}
