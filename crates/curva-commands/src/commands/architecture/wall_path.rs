//! `WallSetPath` (spec `docs/specs/opo-walls-and-doors.md` §3, after VisualARQ's): pick a wall,
//! then a line or polyline, and the wall follows the curve. Its path becomes the curve's straight
//! run, and the wall rebuilds from it as a grip move does.

use super::wall_shapes::straight_run;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::doors::doors_not_fitting;
use curva_architecture::walls::WALL_TYPE;
use curva_kernel::Point;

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
        // A door keeps its distance along the path; one whose width no longer fits within the
        // new length is taken away, and the command line says how many (never silently).
        // The same rule as the drag warning (`doors_not_fitting`), so the two agree.
        let unit = cx.doc.state().unit.millimetres();
        let gone = doors_not_fitting(cx.doc, wall, &run, unit);
        // A solid the wall keeps stays where it was drawn when only the path changes: the line says
        // which ones no longer touch the wall, and they have no effect until it reaches them again.
        let off = curva_architecture::solids::added_off_path(cx.doc, wall, &run, unit);
        let message = if !gone.is_empty() {
            Some(Message::with(
                "done.wallsetpath.removed",
                vec![gone.len().to_string()],
            ))
        } else if off > 0 {
            Some(Message::with(
                "done.wallsetpath.solids_off",
                vec![off.to_string()],
            ))
        } else {
            None
        };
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

#[cfg(test)]
mod tests {
    use curva_architecture::doors::{DOOR_TYPE, doors_not_fitting};
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::{Host, OpoObject, PATH};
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
        walls_of(&doc)
            .into_iter()
            .map(|wall| wall_volume(&doc, wall))
            .sum()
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
        // A volume cannot show a mitre: the corner takes off as much as it adds. The bounding box
        // can: joined, A reaches half a thickness (115 mm) past its centre-line end.
        let joined_end = max_x(&doc, a);
        assert!(
            (joined_end - 5115.0).abs() < 1.0,
            "joined A ends at {joined_end}"
        );
        move_wall_to(
            &mut doc,
            b,
            Curve::Line {
                start: [7000.0, 0.0, 0.0],
                end: [7000.0, 4000.0, 0.0],
            },
        );
        // Moved away, A ends square on its centre line.
        let square_end = max_x(&doc, a);
        assert!((square_end - 5000.0).abs() < 1.0, "A ends at {square_end}");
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
        // A reaches its corner again, half a thickness past its centre-line end.
        assert!(
            (max_x(&doc, a) - 5115.0).abs() < 1.0,
            "neighbour A is joined again: {}",
            max_x(&doc, a)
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

    /// The furthest x of a wall's built solids, in mm.
    fn max_x(doc: &Document, wall: u64) -> f64 {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == wall)
            .and_then(|o| o.shape.as_instance())
            .map_or(f64::NAN, |i| {
                doc.instance_shapes(&i)
                    .iter()
                    .filter_map(|(s, _)| s.body().map(|b| b.bounds().unwrap().1[0]))
                    .fold(f64::MIN, f64::max)
            })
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
    fn the_fit_check_places_a_door_at_the_nearest_point_of_the_path() {
        let mut doc = Document::default();
        let path = vec![[0.0, 0.0, 0.0], [8000.0, 0.0, 0.0]];
        let wall = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, path.clone()));
        // Both doors keep a stale distance of 2 m; their places are where they stand.
        let near_far_end = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2000.0)));
        doc.edit_opo(near_far_end, |o| o.placement[3] = [7000.0, 300.0, 0.0, 1.0]);
        let beyond_end = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2000.0)));
        doc.edit_opo(beyond_end, |o| o.placement[3] = [9000.0, 300.0, 0.0, 1.0]);
        let unit = doc.state().unit.millimetres();
        // 7 m is 450 mm short of the 8 m end, so the door fits; 9 m is past it, so it does not.
        assert_eq!(doors_not_fitting(&doc, wall, &path, unit), vec![beyond_end]);
    }

    #[test]
    fn a_door_moves_to_the_nearest_point_of_the_new_path() {
        let mut doc = Document::default();
        crate::commands::run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = walls_of(&doc)[0];
        // A door 4 m along the wall, moved onto a line that crosses it 5 m along its own length:
        // its distance from the line's start is 5 m, not the 4 m it had along the wall.
        crate::commands::run(&mut doc, &["door", "4000,300"]);
        let door = doc.hosted_by(wall)[0];
        move_wall_to(
            &mut doc,
            wall,
            Curve::Line {
                start: [4000.0, -5000.0, 0.0],
                end: [4000.0, 5000.0, 0.0],
            },
        );
        assert_eq!(doc.hosted_by(wall), vec![door], "the door stays");
        let host = doc.opo_object(door).and_then(|d| d.host).unwrap();
        assert!((host.distance - 5000.0).abs() < 1e-6, "{}", host.distance);
        let origin = doc.opo_object(door).unwrap().placement[3];
        assert!(
            (origin[0] - 4000.0).abs() < 1.0 && origin[1].abs() < 1.0,
            "{origin:?}"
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
