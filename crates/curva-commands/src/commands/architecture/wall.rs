//! `Wall` (spec `docs/specs/opo-walls-and-doors.md` §3): drawn like a polyline, one wall for each
//! straight piece, joined at the corners by OPO. The preview is the real wall. Options: `Height`,
//! `Alignment` (which line of the build-up follows the clicks), `Flip` (which side the build-up
//! lies), `Close` and `Undo`.
//!
//! It adds one wall object for the run (#988), which the document builds with
//! `curva_architecture::builder`; the layer hatches wait for plans that show them (#987). Walls
//! stand upright on the height of the first point.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::walls::{Alignment, Detail, WALL_TYPE, WallSettings, build_walls};
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

const CLOSE: &str = "Close";
const HEIGHT: &str = "Height";
const ALIGNMENT: &str = "Alignment";
const FLIP: &str = "Flip";

/// The recipe.
#[derive(Default)]
pub struct Wall;

/// Whether the last point is back on the first, after at least two others.
fn closes_on_start(points: &[Point]) -> bool {
    points.len() >= 4 && curva_kernel::gap(points[0], points[points.len() - 1]) < 1e-9
}

impl Recipe for Wall {
    const NAME: &'static str = "wall";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(HEIGHT, 2700.0, false),
        OptionDef::name(ALIGNMENT, "Centre"),
        OptionDef::toggle(FLIP, false),
        OptionDef::finish(CLOSE),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == ALIGNMENT).then(|| Alignment::ALL.iter().map(|a| a.name().to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run(cx, "prompt.wall.start", "prompt.wall.next", 2);
        if closes_on_start(&run_points(cx)) {
            steps.pop();
            return steps;
        }
        let offered: &[&'static str] = match run_points(cx).len() {
            0 => &[HEIGHT, ALIGNMENT, FLIP],
            1 | 2 => &[HEIGHT, ALIGNMENT, FLIP, "Undo"],
            _ => &[HEIGHT, ALIGNMENT, FLIP, CLOSE, "Undo"],
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut points = run_points(cx);
        if cx.mode == Some(CLOSE) && points.len() >= 3 {
            points.push(points[0]);
        }
        if points.len() < 2 {
            return Ok(Made::default());
        }
        // OPO and the building model work in millimetres; the model may not.
        let unit = cx.doc.state().unit.millimetres();
        let corners: Vec<Point> = points
            .iter()
            .map(|p| [p[0] * unit, p[1] * unit, p[2] * unit])
            .collect();
        let flip = cx.toggle(FLIP);
        let settings = WallSettings {
            height: cx.number(HEIGHT) * unit,
            alignment: Alignment::named(&cx.name(ALIGNMENT)).unwrap_or_default(),
            flip,
        };
        let pieces = points.len() - 1;
        let message = Some(Message::with("done.wall", vec![pieces.to_string()]));
        if !cx.previewing {
            // One wall object for the run, built by the document from its path and values. Its
            // path runs the way the build-up lies, so flipping is drawing the other way.
            if flip {
                points.reverse();
            }
            let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, points);
            wall.values = settings.values();
            return Ok(Made {
                add: vec![Shape::Opo(wall)],
                message,
                ..Made::default()
            });
        }
        // The preview: the same walls built here as plain solids, before there is an object.
        let built = build_walls(&[corners], &settings, Detail::Medium)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        let back = 1.0 / unit;
        let scale = [
            [back, 0.0, 0.0, 0.0],
            [0.0, back, 0.0, 0.0],
            [0.0, 0.0, back, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut add = Vec::new();
        for body in built.solids {
            let body = if (unit - 1.0).abs() < f64::EPSILON {
                body
            } else {
                body.transformed(scale)
                    .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?
            };
            add.push(Shape::Body(body));
        }
        Ok(Made {
            add,
            message,
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    /// The volumes of the solids the wall objects are built of.
    fn volumes(doc: &Document) -> Vec<f64> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| o.shape.as_instance())
            .flat_map(|i| doc.instance_shapes(&i))
            .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
            .collect()
    }

    #[test]
    fn two_clicks_make_one_wall() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        assert!(!processor.is_running());
        // One wall object, kept with its path and values.
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 1);
        assert!(doc.opo_object(objects[0].id).is_some());
        let v = volumes(&doc);
        assert_eq!(v.len(), 1);
        // The library wall is 230 mm thick; 2.7 m high by default.
        assert!((v[0] - 5000.0 * 230.0 * 2700.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn a_closed_run_makes_four_joined_walls() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "0,0", "4000,0", "4000,3000", "0,3000", "close"],
        );
        let v = volumes(&doc);
        assert_eq!(v.len(), 4);
        // Mitred corners: the walls fill the centreline length once, 14 m.
        let total: f64 = v.iter().sum();
        assert!((total - 14000.0 * 230.0 * 2700.0).abs() < 2e6, "{total}");
    }

    #[test]
    fn height_is_an_option() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "2000,0", ""]);
        let v = volumes(&doc);
        assert!((v[0] - 2000.0 * 230.0 * 3000.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn typed_lengths_work_and_undo_takes_back_a_point() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "900,900", "undo", "3000<0", ""]);
        let v = volumes(&doc);
        assert_eq!(v.len(), 1);
        assert!((v[0] - 3000.0 * 230.0 * 2700.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn the_preview_is_the_wall() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wall", "0,0", "5000,0"]);
        assert!(processor.is_running());
        assert!(doc.state().objects.is_empty());
    }
}
