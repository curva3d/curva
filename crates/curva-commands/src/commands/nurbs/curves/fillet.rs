//! `Fillet`, as in Rhino: rounds the corner between two curves, NURBS curves included, keeping
//! the sides clicked. A number typed at either prompt sets `Radius`. `Join`, `Trim`,
//! `ExtendArcsBy`, `ExtendOtherCurvesBy` and `Dynamic` are Rhino's (#845).

use super::corner::{EXTEND_ARCS, EXTEND_OTHERS, JOIN, TRIM, corner_made, offered, reach};
use crate::Message;
use crate::commands::architecture::wall_fillet::{WALL_REACH, join_walls};
use crate::commands::curve_at;
use crate::recipe::{Context, Made, ON_CURVE, OptionDef, Recipe, StepDef, Value};
use curva_architecture::builder::wall_near;
use curva_document::Shape;
use curva_kernel::{Point, fillet_reaching, gap};

const RADIUS: &str = "Radius";
/// Whether the radius is asked for once the curves are picked; for one run only, as Rhino goes
/// back to `Dynamic=No` after each.
const DYNAMIC: &str = "Dynamic";

/// With `Dynamic`, once both curves are picked: Rhino's "Radius or set first distance point",
/// asked again after each radius given until Enter rounds the corner with the last (#845). A
/// number typed there sets `Radius`; a point asks for a second, and the distance between the two
/// becomes `Radius`.
fn dynamic_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let radius = || {
        let step = StepDef::point_or_number("prompt.fillet.radius").number_sets(RADIUS);
        offered(cx, step.remembered(RADIUS, 1.0), None, &[])
    };
    let second = |from: Point| {
        let step = StepDef::number("prompt.fillet.second_distance").from(from);
        offered(cx, step.remembered(RADIUS, 1.0), None, &[])
    };
    let mut steps = Vec::new();
    let mut first_point = None;
    for value in &cx.values[2..] {
        match (first_point.take(), value) {
            // The distance from the first point, remembered as the radius.
            (Some(from), _) => steps.push(second(from)),
            (None, Value::Point(at)) => {
                steps.push(radius());
                first_point = Some(*at);
            }
            // Enter: the radius as it stands.
            (None, _) => {
                steps.push(radius());
                return steps;
            }
        }
    }
    steps.push(first_point.map_or_else(radius, second));
    steps
}

/// The radius to round with: `Radius`, which the `Dynamic` steps set as they are answered, or in
/// the preview a radius being typed or measured at them.
fn radius_of(cx: &Context<'_>) -> f64 {
    match cx.values.get(cx.answered) {
        Some(Value::Number(given)) if cx.previewing && cx.answered >= 2 => *given,
        _ => cx.number(RADIUS),
    }
}

/// The recipe.
#[derive(Default)]
pub struct Fillet;

impl Recipe for Fillet {
    const NAME: &'static str = "fillet";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(RADIUS, 1.0, true),
        OptionDef::toggle(JOIN, false),
        OptionDef::toggle(TRIM, true),
        EXTEND_ARCS,
        EXTEND_OTHERS,
        OptionDef::this_run(DYNAMIC, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let pick = |prompt| {
            let step = StepDef::pick(prompt).number_sets(RADIUS);
            offered(cx, step, Some(RADIUS), &[DYNAMIC])
        };
        let mut steps = vec![pick("prompt.fillet.first")];
        if !cx.values.is_empty() {
            // A first pick on a wall asks for a wall as the second.
            let first_on_wall = cx
                .values
                .first()
                .and_then(Value::point)
                .is_some_and(|p| wall_at(cx.doc, p).is_some());
            steps.push(pick(if first_on_wall {
                "prompt.fillet.second_wall"
            } else {
                "prompt.fillet.second"
            }));
        }
        if cx.toggle(DYNAMIC) && cx.values.len() >= 2 {
            steps.extend(dynamic_steps(cx));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        let failed =
            |e: curva_kernel::KernelError| Message::with("error.geometry", vec![e.to_string()]);
        let (first_hit, second_hit) = (
            curve_at(cx.doc, a, ON_CURVE).map_err(failed)?,
            curve_at(cx.doc, b, ON_CURVE).map_err(failed)?,
        );
        let (Some((first_id, first)), Some((second_id, second))) = (first_hit, second_hit) else {
            // Not both on curves: when both are on walls, the walls are filleted at radius 0.
            return fillet_walls(cx, a, b);
        };
        let same = first_id == second_id;
        if same && gap(a, b) <= ON_CURVE {
            return Ok(Made::default());
        }
        let radius = radius_of(cx);
        let mut parts = fillet_reaching((&first, a), (&second, b), radius, same, reach(cx))
            .map_err(failed)?
            .into_iter();
        let made = match (parts.next(), parts.next()) {
            (Some(one), Some(two)) => {
                corner_made(cx, (first_id, one), (second_id, two), parts.next())?
            }
            // Two segments of one polyline: it is rounded in place.
            (one, _) => Made {
                replace: one
                    .map(|c| (first_id, Shape::Curve(c)))
                    .into_iter()
                    .collect(),
                ..Made::default()
            },
        };
        Ok(Made {
            message: Some(Message::new("done.fillet")),
            ..made
        })
    }
}

/// Whether a point is on a wall, within the reach that picks a wall.
fn wall_at(doc: &curva_document::Document, p: Point) -> Option<u64> {
    let reach = WALL_REACH / doc.state().unit.millimetres();
    wall_near(doc, p, reach).map(|pick| pick.wall)
}

/// The fillet of two walls: they join where their lines cross, whatever the radius, which is left
/// as it is for curves. A wall and a curve do not fillet together, and nothing changes when the
/// points are on neither.
fn fillet_walls(cx: &Context<'_>, a: Point, b: Point) -> Result<Made, Message> {
    match (wall_at(cx.doc, a), wall_at(cx.doc, b)) {
        (None, None) => Ok(Made::default()),
        (Some(first), Some(second)) => join_walls(cx.doc, first, second),
        _ => Err(Message::new("error.wallfillet.mixed")),
    }
}

#[cfg(test)]
mod wall_tests {
    use super::*;
    use crate::Processor;
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::PATH;
    use curva_kernel::Curve;

    fn walls(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|id| doc.opo_object(*id).is_some_and(|w| w.opo_type == WALL_TYPE))
            .collect()
    }

    #[test]
    fn filleting_two_walls_at_radius_zero_meets_them_at_their_crossing() {
        // A runs from 0,0 to 4000,0 and stops short of the wall at x = 5000, which runs across it.
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        run(&mut doc, &["wall", "5000,-2000", "5000,2000", ""]);
        let ids = walls(&doc);
        assert_eq!(ids.len(), 2);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
        processor.submit(&mut doc, "0");
        // Pick one point on each wall, near its middle.
        processor.click(&mut doc, [2000.0, 0.0, 0.0]);
        processor.click(&mut doc, [5000.0, 1000.0, 0.0]);
        let end = |id: u64| {
            let path = doc.opo_object(id).and_then(|w| w.inputs.get(PATH)).cloned();
            path.and_then(|p| p.last().copied())
        };
        assert_eq!(end(ids[0]), Some([5000.0, 0.0, 0.0]));
    }

    #[test]
    fn walls_join_at_any_radius_and_a_wall_with_a_curve_is_refused() {
        // The radius is 2 here, the default is not 0: walls still join, and the radius stays 2.
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        run(&mut doc, &["wall", "5000,-2000", "5000,2000", ""]);
        doc.add(Curve::line([0.0, 9000.0, 0.0], [9000.0, 9000.0, 0.0]).unwrap());
        let ids = walls(&doc);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
        processor.submit(&mut doc, "2");
        processor.click(&mut doc, [2000.0, 0.0, 0.0]);
        processor.click(&mut doc, [5000.0, 1000.0, 0.0]);
        let end = doc
            .opo_object(ids[0])
            .and_then(|w| w.inputs.get(PATH))
            .and_then(|p| p.last().copied());
        assert_eq!(end, Some([5000.0, 0.0, 0.0]));
        // A wall and a curve: refused, and the wall stays as it was.
        let before = doc.opo_object(ids[0]).cloned();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
        processor.submit(&mut doc, "0");
        processor.click(&mut doc, [2000.0, 0.0, 0.0]);
        processor.click(&mut doc, [4500.0, 9000.0, 0.0]);
        assert_eq!(doc.opo_object(ids[0]).cloned(), before);
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn two_segments_of_a_drawn_polyline_and_of_a_rectangle_are_filleted() {
        for drawn in [
            &["polyline", "0,0", "10,0", "10,10", ""][..],
            &["rectangle", "0,0", "10,10"][..],
        ] {
            let mut doc = Document::default();
            let mut processor = Processor::default();
            for typed in drawn {
                processor.submit(&mut doc, typed);
            }
            for typed in ["fillet", "2"] {
                processor.submit(&mut doc, typed);
            }
            processor.click(&mut doc, [5.0, 0.0, 0.0]);
            processor.click(&mut doc, [10.0, 5.0, 0.0]);
            let lengths: Vec<f64> = doc
                .state()
                .objects
                .iter()
                .map(|o| o.curve().unwrap().length().unwrap())
                .collect();
            let corner = 2.0 * 2.0 - std::f64::consts::PI;
            let expected = if drawn[0] == "polyline" { 20.0 } else { 40.0 } - corner;
            assert_eq!(lengths.len(), 1, "{drawn:?}: one curve, {lengths:?}");
            assert!(
                (lengths[0] - expected).abs() < 1e-6,
                "{drawn:?}: {lengths:?}"
            );
        }
    }

    /// The issue's line and arc, drawn as the testing stream drew them (#845), and the lengths
    /// left after `command` with its defaults and the two clicks.
    fn line_and_arc_after(command: &str) -> Vec<f64> {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        // Through the exact point at 135 degrees on the circle round 5,0,0 of radius 5.
        let through = format!("{},{}", 5.0 - 5.0 * 0.5_f64.sqrt(), 5.0 * 0.5_f64.sqrt());
        for typed in [
            "line",
            "-10,0",
            "0,0",
            "arc",
            "startpoint",
            "0,0",
            "5,5",
            &through,
            command,
        ] {
            processor.submit(&mut doc, typed);
        }
        processor.click(&mut doc, [-5.0, 0.0, 0.0]);
        let on_arc = [5.0 - 5.0 * 0.5_f64.sqrt(), 5.0 * 0.5_f64.sqrt(), 0.0];
        processor.click(&mut doc, on_arc);
        doc.state()
            .objects
            .iter()
            .map(|o| o.curve().unwrap().length().unwrap())
            .collect()
    }

    #[test]
    fn a_line_and_an_arc_are_filleted_and_chamfered_as_in_rhino() {
        // Rhino 8 (#845). Fillet, Radius=1: the line left 9.083920, the arc 7.016741, the
        // fillet 1.403348. Chamfer, Distances=1,1: the line left 9, the arc 6.852307, the
        // chamfer 1.483240.
        for (command, want) in [
            ("fillet", [1.403_348, 7.016_741, 9.083_920]),
            ("chamfer", [1.483_240, 6.852_307, 9.0]),
        ] {
            let mut lengths = line_and_arc_after(command);
            lengths.sort_by(f64::total_cmp);
            assert_eq!(lengths.len(), 3, "{command}: {lengths:?}");
            for (got, want) in lengths.iter().zip(want) {
                assert!((got - want).abs() < 1e-5, "{command}: {lengths:?}");
            }
        }
    }

    /// A line and Rhino's example cubic (control points 0,0 1,3 4,5 8,6) as drawn, then `typed`
    /// and clicks on the line at -5,0 and half way along the cubic.
    fn clicked_after(typed: &[&str]) -> (Document, Processor) {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        let drawn = [
            "line", "-10,0", "0,0", "curve", "0,0", "1,3", "4,5", "8,6", "",
        ];
        for word in drawn.iter().chain(typed) {
            processor.submit(&mut doc, word);
        }
        processor.click(&mut doc, [-5.0, 0.0, 0.0]);
        processor.click(&mut doc, [2.875, 3.75, 0.0]);
        (doc, processor)
    }

    #[test]
    fn a_line_and_a_nurbs_curve_are_filleted_and_chamfered_as_in_rhino() {
        // Rhino 8 (#845). Fillet, Radius=1: the line left 9.315729, the cubic 9.795852, the
        // fillet 1.154574. Chamfer, Distances=1,1: 9, 9.433858 and 1.664607. With Join, one
        // curve of 20.266155.
        for (typed, want) in [
            (&["fillet"][..], &[1.154_574, 9.315_729, 9.795_852][..]),
            (&["chamfer"], &[1.664_607, 9.0, 9.433_858]),
            (&["fillet", "join"], &[20.266_155]),
        ] {
            assert_near(&sorted_lengths(&clicked_after(typed).0), want);
        }
    }

    /// How the option `name` reads at the current prompt.
    fn label(processor: &Processor, name: &str) -> String {
        let options = processor.options();
        let found = options.iter().find(|(n, _)| *n == name);
        found.map(|(_, l)| l.clone()).unwrap_or_default()
    }

    fn sorted_lengths(doc: &Document) -> Vec<f64> {
        let mut lengths: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.curve().unwrap().length().unwrap())
            .collect();
        lengths.sort_by(f64::total_cmp);
        lengths
    }

    fn assert_near(got: &[f64], want: &[f64]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-5, "{got:?} against {want:?}");
        }
    }

    #[test]
    fn dynamic_asks_for_the_radius_until_enter_as_in_rhino() {
        // Rhino 8 (#845): with Dynamic=Yes, "Radius or set first distance point" once both are
        // picked. A 2 typed there is remembered and asked again; Enter rounds with it.
        let (mut doc, mut processor) = clicked_after(&["fillet", "dynamic"]);
        assert!(processor.is_running());
        assert_eq!(doc.state().objects.len(), 2);
        assert!(!processor.options().iter().any(|(n, _)| *n == "Radius"));
        processor.submit(&mut doc, "2");
        assert!(processor.is_running());
        assert_eq!(doc.remembered("fillet.radius"), Some(2.0));
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_near(&sorted_lengths(&doc), &[2.158_859, 8.691_709, 9.283_189]);
        // Dynamic is for that run only; the radius stays.
        processor.submit(&mut doc, "fillet");
        assert_eq!(label(&processor, "Dynamic"), "Dynamic=No");
        assert_eq!(label(&processor, "Radius"), "Radius=2");
    }

    #[test]
    fn two_points_at_the_dynamic_step_give_the_radius_as_in_rhino() {
        let (mut doc, mut processor) = clicked_after(&["fillet", "dynamic"]);
        processor.click(&mut doc, [-6.0, -3.0, 0.0]);
        processor.click(&mut doc, [-6.0, -1.0, 0.0]);
        assert!(processor.is_running());
        assert_eq!(doc.remembered("fillet.radius"), Some(2.0));
        processor.submit(&mut doc, "");
        assert_near(&sorted_lengths(&doc), &[2.158_859, 8.691_709, 9.283_189]);
        // Enter at once rounds with the radius as it stands.
        let (mut doc, mut processor) = clicked_after(&["fillet", "dynamic"]);
        processor.submit(&mut doc, "");
        assert_near(&sorted_lengths(&doc), &[1.154_574, 9.315_729, 9.795_852]);
    }

    #[test]
    fn the_extend_options_flip_when_typed_as_in_rhino() {
        let (mut doc, mut processor) = start();
        assert_eq!(label(&processor, "ExtendArcsBy"), "ExtendArcsBy=Arc");
        assert_eq!(
            label(&processor, "ExtendOtherCurvesBy"),
            "ExtendOtherCurvesBy=Line"
        );
        processor.submit(&mut doc, "extendarcsby");
        processor.submit(&mut doc, "extendothercurvesby");
        assert_eq!(label(&processor, "ExtendArcsBy"), "ExtendArcsBy=Line");
        assert_eq!(
            label(&processor, "ExtendOtherCurvesBy"),
            "ExtendOtherCurvesBy=Smooth"
        );
        // Set in one go, and a name it does not take refused, as for any option.
        processor.submit(&mut doc, "ExtendArcsBy=Arc");
        processor.submit(&mut doc, "ExtendOtherCurvesBy=Circle");
        assert_eq!(label(&processor, "ExtendArcsBy"), "ExtendArcsBy=Arc");
        assert_eq!(
            label(&processor, "ExtendOtherCurvesBy"),
            "ExtendOtherCurvesBy=Smooth"
        );
        assert!(processor.is_running());
        assert_eq!(doc.state().objects.len(), 2);
    }

    fn start() -> (Document, Processor) {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.add(Curve::line([10.0, 0.0, 0.0], [10.0, 10.0, 0.0]).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
        (doc, processor)
    }

    fn total(doc: &Document) -> f64 {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().length().unwrap())
            .sum()
    }

    #[test]
    fn two_clicks_round_the_corner_at_the_current_radius() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 3);
        let expected = 18.0 + std::f64::consts::FRAC_PI_2;
        assert!((total(&doc) - expected).abs() < 1e-6);
    }

    #[test]
    fn a_typed_radius_is_used_and_remembered() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "3");
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        let expected = 14.0 + 3.0 * std::f64::consts::FRAC_PI_2;
        assert!((total(&doc) - expected).abs() < 1e-6);
        assert_eq!(doc.remembered("fillet.radius"), Some(3.0));
    }

    #[test]
    fn it_is_one_undo_step() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn two_segments_of_one_polyline_round_into_one_curve() {
        let mut doc = Document::default();
        let path = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        doc.add(Curve::polyline(path, false).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 1);
        let expected = 18.0 + std::f64::consts::FRAC_PI_2;
        assert!((total(&doc) - expected).abs() < 1e-6);
    }

    #[test]
    fn a_line_and_an_arc_round_together() {
        let mut doc = Document::default();
        doc.add(Curve::line([30.0, 0.0, 0.0], [10.0, 0.0, 0.0]).unwrap());
        let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        doc.add(Curve::arc([0.0; 3], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0], x, y).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "fillet");
        processor.click(&mut doc, [28.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0 * 0.5_f64.cos(), 10.0 * 0.5_f64.sin(), 0.0]);
        assert_eq!(doc.state().objects.len(), 3);
    }
    #[test]
    fn a_click_on_nothing_keeps_asking() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [50.0, 50.0, 0.0]);
        assert!(processor.is_running());
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn a_radius_too_large_changes_nothing() {
        let (mut doc, mut processor) = start();
        processor.submit(&mut doc, "50");
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        processor.click(&mut doc, [10.0, 9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 2);
        assert!((total(&doc) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn the_preview_shows_the_rounded_corner_before_the_second_click() {
        let (mut doc, mut processor) = start();
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        let shown = processor.preview(&doc, Some([10.0, 9.0, 0.0]), "");
        assert_eq!(shown.len(), 3);
        assert_eq!(doc.state().objects.len(), 2);
    }
}
