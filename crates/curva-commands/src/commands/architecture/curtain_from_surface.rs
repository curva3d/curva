//! `CurtainWall` in `FromSurfaces` mode (VisualARQ's "From surfaces"): each picked surface that is
//! one upright rectangle becomes one curtain wall. Its base is the surface's lower edge, its height
//! the surface's height, and its elevation the base's. A surface that is not one upright rectangle is
//! refused, with the reason. The surface stays, unless DeleteInput is on.

use super::curtain_wall::{DELETE_INPUT, settings};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made};
use curva_architecture::curtain_walls::{CURTAIN_TYPE, HEIGHT};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::{Curve, Point};
use serde_json::json;

/// Within this many millimetres, a line counts as horizontal, vertical or as a length of none.
const TOLERANCE_MM: f64 = 1.0;

/// The curtain wall an upright rectangle makes: its base from `start` to `end`, and its height in mm.
#[derive(Debug, PartialEq)]
pub(super) struct Upright {
    pub(super) start: Point,
    pub(super) end: Point,
    pub(super) height_mm: f64,
}

/// The upright rectangle that the surface's edges make, or the message key of why it is refused.
/// `unit` is millimetres per model unit.
pub(super) fn upright(edges: &[Curve], unit: f64) -> Result<Upright, &'static str> {
    if edges
        .iter()
        .any(|e| matches!(e, Curve::Arc { .. } | Curve::Circle { .. }))
    {
        return Err("error.curtainsurface.curved");
    }
    let lines: Vec<(Point, Point)> = edges
        .iter()
        .filter_map(|e| match e {
            Curve::Line { start, end } => Some((*start, *end)),
            _ => None,
        })
        .collect();
    if edges.len() != 4 || lines.len() != 4 {
        return Err("error.curtainsurface.outline");
    }
    let flat = |a: &Point, b: &Point| (a[2] - b[2]).abs() * unit < TOLERANCE_MM;
    let level_across =
        |a: &Point, b: &Point| (a[0] - b[0]).hypot(a[1] - b[1]) * unit < TOLERANCE_MM;
    let vertical: Vec<&(Point, Point)> = lines
        .iter()
        .filter(|(a, b)| level_across(a, b) && !flat(a, b))
        .collect();
    let horizontal: Vec<&(Point, Point)> = lines.iter().filter(|(a, b)| flat(a, b)).collect();
    if vertical.len() != 2 {
        return Err("error.curtainsurface.leans");
    }
    if horizontal.len() != 2 {
        return Err("error.curtainsurface.sloped");
    }
    let height = |edge: &(Point, Point)| (edge.0[2] + edge.1[2]) / 2.0;
    let (bottom, top) = if height(horizontal[0]) <= height(horizontal[1]) {
        (horizontal[0], horizontal[1])
    } else {
        (horizontal[1], horizontal[0])
    };
    let (a, b) = *bottom;
    let length_mm = (b[0] - a[0]).hypot(b[1] - a[1]) * unit;
    let height_mm = (height(top) - height(bottom)) * unit;
    if length_mm < TOLERANCE_MM || height_mm < TOLERANCE_MM {
        return Err("error.curtainsurface.short");
    }
    Ok(Upright {
        start: a,
        end: b,
        height_mm,
    })
}

/// The curtain walls of the picked surfaces, one for each upright rectangle; the others are refused,
/// and the first refusal's reason is shown when none is made.
pub(super) fn make(cx: &Context<'_>) -> Result<Made, Message> {
    let picked = objects(cx, 0);
    if picked.is_empty() || cx.previewing {
        return Ok(Made::default());
    }
    // Lengths are real in any unit: millimetres per model unit.
    let unit = cx.doc.state().unit.millimetres();
    let values = settings(cx, unit);
    // A surface stands where it is; the level's reach does not apply to it.
    let level = cx.doc.state().levels.current().map(|level| OnLevel {
        id: level.id,
        reaches_above: false,
    });
    let mut add = Vec::new();
    let mut made = Vec::new();
    let mut refused = 0;
    let mut reason: Option<&'static str> = None;
    for &id in picked {
        let Some(body) = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.body())
        else {
            continue;
        };
        // A surface whose edges cannot be read is refused with the others; the rest still make walls.
        let Ok(edges) = body.edge_curves() else {
            refused += 1;
            reason.get_or_insert("error.curtainsurface.outline");
            continue;
        };
        match upright(&edges, unit) {
            Ok(up) => {
                let mut wall =
                    OpoObject::new(CURTAIN_TYPE).with_input(PATH, vec![up.start, up.end]);
                wall.values.clone_from(&values);
                wall.values.insert(HEIGHT.to_owned(), json!(up.height_mm));
                wall.level = level;
                add.push(Shape::Opo(wall));
                made.push(id);
            }
            Err(key) => {
                refused += 1;
                reason.get_or_insert(key);
            }
        }
    }
    if add.is_empty() {
        return Err(Message::new(
            reason.unwrap_or("error.curtainsurface.outline"),
        ));
    }
    let message = (refused > 0)
        .then(|| Message::with("done.curtainsurface.skipped", vec![refused.to_string()]));
    let delete = cx.toggle(DELETE_INPUT);
    Ok(Made {
        add,
        remove: if delete { made } else { Vec::new() },
        message,
        ..Made::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;

    fn at(x: f64, y: f64, z: f64) -> Point {
        [x, y, z]
    }

    fn line(start: Point, end: Point) -> Curve {
        Curve::Line { start, end }
    }

    /// An upright rectangle along x, `width` long and `height` high, its base at `base`, in model units.
    fn rectangle(width: f64, height: f64, base: f64) -> Vec<Curve> {
        let a = at(0.0, 0.0, base);
        let b = at(width, 0.0, base);
        let c = at(width, 0.0, base + height);
        let d = at(0.0, 0.0, base + height);
        vec![line(a, b), line(b, c), line(c, d), line(d, a)]
    }

    #[test]
    fn a_flat_upright_surface_is_its_base_with_its_height_and_elevation() {
        let up = upright(&rectangle(4000.0, 2500.0, 1000.0), 1.0).expect("upright");
        assert_eq!(up.start, at(0.0, 0.0, 1000.0));
        assert_eq!(up.end, at(4000.0, 0.0, 1000.0));
        assert!((up.height_mm - 2500.0).abs() < 1e-6, "{}", up.height_mm);
    }

    #[test]
    fn in_a_metre_model_the_same_surface_is_the_same_wall() {
        // 4 m wide, 2.5 m high, standing on 1 m, in a model whose unit is the metre.
        let up = upright(&rectangle(4.0, 2.5, 1.0), 1000.0).expect("upright");
        assert!((up.height_mm - 2500.0).abs() < 1e-6, "{}", up.height_mm);
        assert_eq!(up.start, at(0.0, 0.0, 1.0));
        assert_eq!(up.end, at(4.0, 0.0, 1.0));
    }

    #[test]
    fn an_arc_base_is_refused_as_curved() {
        let arc = Curve::Arc {
            centre: at(0.0, 0.0, 0.0),
            radius: 2000.0,
            x: at(1.0, 0.0, 0.0),
            y: at(0.0, 1.0, 0.0),
            sweep: 1.0,
        };
        let mut edges = rectangle(4000.0, 2500.0, 0.0);
        edges[0] = arc;
        assert_eq!(upright(&edges, 1.0), Err("error.curtainsurface.curved"));
    }

    #[test]
    fn a_sloped_top_is_refused() {
        let edges = vec![
            line(at(0.0, 0.0, 1000.0), at(4000.0, 0.0, 1000.0)),
            line(at(4000.0, 0.0, 1000.0), at(4000.0, 0.0, 2000.0)),
            line(at(4000.0, 0.0, 2000.0), at(0.0, 0.0, 3500.0)),
            line(at(0.0, 0.0, 3500.0), at(0.0, 0.0, 1000.0)),
        ];
        assert_eq!(upright(&edges, 1.0), Err("error.curtainsurface.sloped"));
    }

    #[test]
    fn a_leaning_surface_is_refused() {
        let edges = vec![
            line(at(0.0, 0.0, 0.0), at(4000.0, 0.0, 0.0)),
            line(at(4000.0, 0.0, 0.0), at(3000.0, 0.0, 2500.0)),
            line(at(3000.0, 0.0, 2500.0), at(1000.0, 0.0, 2500.0)),
            line(at(1000.0, 0.0, 2500.0), at(0.0, 0.0, 0.0)),
        ];
        assert_eq!(upright(&edges, 1.0), Err("error.curtainsurface.leans"));
    }

    #[test]
    fn a_surface_with_a_hole_is_refused_as_another_outline() {
        let mut edges = rectangle(4000.0, 2500.0, 0.0);
        edges.extend(rectangle(1000.0, 1000.0, 500.0));
        assert_eq!(upright(&edges, 1.0), Err("error.curtainsurface.outline"));
    }

    #[test]
    fn a_surface_under_a_millimetre_across_is_refused() {
        assert_eq!(
            upright(&rectangle(0.5, 2500.0, 0.0), 1.0),
            Err("error.curtainsurface.short")
        );
    }

    #[test]
    fn a_picked_flat_upright_surface_makes_one_curtain_wall_on_its_base() {
        let mut doc = Document::default();
        crate::commands::run(
            &mut doc,
            &[
                "polyline",
                "0,0,0",
                "4000,0,0",
                "4000,0,2500",
                "0,0,2500",
                "0,0,0",
                "",
            ],
        );
        let outline = doc.state().objects.last().expect("the outline").id;
        doc.select(&[outline]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "planarsrf");
        processor.submit(&mut doc, "");
        let surface = doc.state().objects.last().expect("the surface").id;
        doc.select(&[]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "curtainwall");
        processor.submit(&mut doc, "fromsurfaces");
        doc.select(&[surface]);
        processor.submit(&mut doc, "");
        let made: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|w| w.opo_type == CURTAIN_TYPE)
            .collect();
        assert_eq!(
            made.len(),
            1,
            "one wall for the one surface: {:?} {:?} {:?}",
            processor.log(),
            doc.state()
                .objects
                .iter()
                .map(|o| (o.id, o.shape.body().is_some()))
                .collect::<Vec<_>>(),
            surface
        );
    }
}
