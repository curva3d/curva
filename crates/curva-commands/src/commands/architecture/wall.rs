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
use curva_architecture::wall_types::{DEFAULT_NAME, wall_type_values, wall_types};
use curva_architecture::walls::{Alignment, Detail, Run, WALL_TYPE, WallSettings, build_runs};
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

const CLOSE: &str = "Close";
pub(super) const HEIGHT: &str = "Height";
pub(super) const ALIGNMENT: &str = "Alignment";
pub(super) const FLIP: &str = "Flip";
pub(super) const TYPE: &str = "Type";

/// The names of the wall types the Type option offers, the default first.
pub(super) fn type_names() -> Vec<String> {
    wall_types().into_iter().map(|t| t.name).collect()
}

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
        OptionDef::name(TYPE, DEFAULT_NAME),
        OptionDef::finish(CLOSE),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        if option == TYPE {
            return Some(type_names());
        }
        (option == ALIGNMENT).then(|| Alignment::ALL.iter().map(|a| a.name().to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run(cx, "prompt.wall.start", "prompt.wall.next", 2);
        if closes_on_start(&run_points(cx)) {
            steps.pop();
            return steps;
        }
        let offered: &[&'static str] = match run_points(cx).len() {
            0 => &[HEIGHT, ALIGNMENT, FLIP, TYPE],
            1 | 2 => &[HEIGHT, ALIGNMENT, FLIP, TYPE, "Undo"],
            _ => &[HEIGHT, ALIGNMENT, FLIP, TYPE, CLOSE, "Undo"],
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
        walls_made(cx, vec![points])
    }
}

/// Walls along `runs` (in the model's unit) with the command's `Height`, `Alignment` and `Flip`:
/// one wall object for each run, or for the preview the same walls built here as plain solids,
/// before there are objects. Shared by `Wall`, `WallRectangle` and `WallFromCurves`.
/// Each run with the command's settings and the values its wall object keeps: the wall type's
/// (its layers and others) with the command's own on top. The type's location line applies
/// unless an alignment has been typed; a typed alignment wins.
fn with_type(cx: &Context<'_>, flip: bool, unit: f64, runs: Vec<Vec<Point>>) -> Vec<Run> {
    let mut values = wall_type_values(&cx.name(TYPE)).unwrap_or_default();
    let mut alignment = Alignment::named(&cx.name(ALIGNMENT)).unwrap_or_default();
    if !cx.typed(ALIGNMENT) {
        let line = values
            .get("location_line")
            .and_then(|v| v.as_str())
            .and_then(Alignment::from_opo);
        if let Some(line) = line {
            alignment = line;
        }
    }
    let settings = WallSettings {
        height: cx.number(HEIGHT) * unit,
        alignment,
        flip,
    };
    values.extend(settings.values());
    runs.into_iter()
        .map(|run| (run, settings, values.clone()))
        .collect()
}

/// Walls along `runs` (in the model's unit) with the command's `Height`, `Alignment`, `Flip` and
/// `Type`: one wall object for each run, or for the preview the same walls built here as plain
/// solids, before there are objects. Shared by `Wall`, `WallRectangle` and `WallFromCurves`.
pub(super) fn walls_made(cx: &Context<'_>, runs: Vec<Vec<Point>>) -> Result<Made, Message> {
    // OPO and the building model work in millimetres; the model may not.
    let unit = cx.doc.state().unit.millimetres();
    let flip = cx.toggle(FLIP);
    let pieces: usize = runs.iter().map(|r| r.len().saturating_sub(1)).sum();
    let key = if pieces == 1 {
        "done.wall.one"
    } else {
        "done.wall"
    };
    let message = Some(Message::with(key, vec![pieces.to_string()]));
    let failed = |e: &dyn std::fmt::Display| Message::with("error.geometry", vec![e.to_string()]);
    let typed = with_type(cx, flip, unit, runs);
    if !cx.previewing {
        // Built by the document from each path and the values. A path runs the way the
        // build-up lies, so flipping is drawing the other way.
        let add = typed
            .into_iter()
            .map(|(mut run, _, values)| {
                if flip {
                    run.reverse();
                }
                let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, run);
                wall.values = values;
                Shape::Opo(wall)
            })
            .collect();
        return Ok(Made {
            add,
            message,
            ..Made::default()
        });
    }
    let built_runs: Vec<Run> = typed
        .into_iter()
        .map(|(run, settings, values)| {
            let mm: Vec<Point> = run.iter().map(|p| p.map(|c| c * unit)).collect();
            (mm, settings, values)
        })
        .collect();
    let built = build_runs(&built_runs, &[], Detail::Medium).map_err(|e| failed(&e))?;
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
        message,
        ..Made::default()
    })
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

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
        assert!(
            processor.log().iter().any(|l| l.contains("Made 1 wall.")),
            "{:?}",
            processor.log()
        );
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

    /// The values of the wall object stored in the document.
    fn wall_object(doc: &Document) -> &OpoObject {
        doc.state()
            .objects
            .iter()
            .find_map(|o| doc.opo_object(o.id).filter(|w| w.opo_type == WALL_TYPE))
            .expect("a wall")
    }

    #[test]
    fn a_type_sets_the_layers_of_the_wall() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "type", "Concrete 200", "0,0", "5000,0", ""],
        );
        let layers = wall_object(&doc).values["layers"]
            .as_array()
            .expect("layers")
            .len();
        assert_eq!(layers, 1, "Concrete 200 is one layer");
        // 200 mm thick, 2700 high, 5 m long: the type's layers are the wall.
        let v = volumes(&doc);
        assert!((v[0] - 5000.0 * 200.0 * 2700.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn a_type_location_line_applies_unless_an_alignment_is_typed() {
        let ext = "External, concrete 200 + 120 insulation and render";
        let mut untyped = Document::default();
        run(&mut untyped, &["wall", "type", ext, "0,0", "5000,0", ""]);
        assert_eq!(wall_object(&untyped).values["location_line"], "core_centre");
        let mut typed = Document::default();
        run(
            &mut typed,
            &[
                "wall",
                "alignment",
                "Centre",
                "type",
                ext,
                "0,0",
                "5000,0",
                "",
            ],
        );
        assert_eq!(
            wall_object(&typed).values["location_line"],
            "wall_centre",
            "a typed alignment wins"
        );
    }
}
