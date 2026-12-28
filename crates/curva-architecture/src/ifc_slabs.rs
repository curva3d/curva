//! The document's slabs as IFC (spec `docs/specs/slabs.md`): outline and holes, the layers OPO
//! gives them, and where their underside is.

use crate::convert::MM;
use crate::slabs::{self, BOUNDARY};
use crate::walls::WallError;
use curva_document::Shape;
use curva_document::loops::StoredEdge;
use curva_document::opo::{Edge, OpoObject};
use curva_ifc::{Layer, OutlineEdge, Slab};
use curva_kernel::Point;
use serde_json::{Map, Value};

/// The name of the slab type the model starts with.
const TYPE_NAME: &str = "Slab";

/// The slab `object` as IFC writes it, its `bottom` above the model's zero. `unit_mm` is the
/// model's unit, `number` counts the slabs from 1 and `own` collects the layer sets that are not
/// the type's own.
pub(crate) fn slab(
    object: &OpoObject,
    unit_mm: f64,
    number: usize,
    own: &mut Vec<Value>,
) -> Result<Slab, WallError> {
    let outline = object
        .slot_points(BOUNDARY)
        .filter(|outline| outline.len() >= 3)
        .ok_or_else(|| WallError("it has no outline".into()))?;
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.slot_points(&slabs::hole(n)))
        .collect();
    let loops = object.slot_edges(BOUNDARY, true);
    let inner: Vec<Vec<Edge>> = (0..)
        .map_while(|n| Some(object.slot_edges(&slabs::hole(n), true)).filter(|e| !e.is_empty()))
        .collect();
    let solids = slabs::solids_of_loops(&loops, &inner, &object.values, unit_mm)?;
    let bottom = solids
        .into_iter()
        .filter_map(|body| Shape::Body(body).bounds())
        .map(|bounds| bounds.0[2])
        .reduce(f64::min)
        .ok_or_else(|| WallError("it has no solid".into()))?;
    let plan = |ring: &[Point]| {
        let mut ring: Vec<[f64; 2]> = ring
            .iter()
            .map(|p| [p[0] * unit_mm, p[1] * unit_mm])
            .collect();
        if ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        ring
    };
    let flag = |name: &str| object.values.get(name).and_then(Value::as_bool);
    let outline_curve = object
        .curves
        .get(BOUNDARY)
        .and_then(|edges| ifc_edges(edges, unit_mm));
    let hole_curves = (0..holes.len())
        .map(|n| {
            object
                .curves
                .get(&slabs::hole(n))
                .and_then(|edges| ifc_edges(edges, unit_mm))
        })
        .collect();
    Ok(Slab {
        name: format!("Slab {number}"),
        type_name: type_name(&object.values, own),
        outline: plan(&outline),
        holes: holes.iter().map(|h| plan(h)).collect(),
        outline_curve,
        hole_curves,
        bottom: bottom * unit_mm,
        layers: layers(&outline, &object.values, unit_mm)?,
        predefined: object
            .values
            .get("predefined_type")
            .and_then(Value::as_str)
            .unwrap_or("FLOOR")
            .to_owned(),
        is_external: flag("is_external"),
        load_bearing: Some(flag("load_bearing").unwrap_or(true)),
    })
}

/// The slab's layers, top down, as OPO gives them for its settings.
fn layers(
    outline: &[Point],
    values: &Map<String, Value>,
    unit_mm: f64,
) -> Result<Vec<Layer>, WallError> {
    let layers = slabs::value(outline, values, unit_mm, "layers")?;
    layers
        .as_array()
        .into_iter()
        .flatten()
        .map(|layer| {
            let material = layer.get("material").and_then(Value::as_str);
            let thickness = layer.get("thickness").and_then(Value::as_f64);
            material
                .zip(thickness)
                .map(|(material, thickness)| Layer {
                    material: material.to_owned(),
                    thickness: thickness * MM,
                })
                .ok_or_else(|| WallError("a layer has no material or thickness".into()))
        })
        .collect()
}

/// The slab type's name: the model's own type, or one for each other set of layers.
fn type_name(values: &Map<String, Value>, own: &mut Vec<Value>) -> String {
    let Some(layers) = values.get("layers") else {
        return TYPE_NAME.into();
    };
    let n = own.iter().position(|l| l == layers).unwrap_or_else(|| {
        own.push(layers.clone());
        own.len() - 1
    });
    format!("{TYPE_NAME} (custom {})", n + 1)
}

#[cfg(test)]
mod tests {
    use crate::ifc::export;
    use crate::slabs::{BOUNDARY, SLAB_TYPE};
    use curva_document::Document;
    use curva_document::levels::OnLevel;
    use curva_document::opo::OpoObject;

    #[test]
    fn a_slab_is_written_on_its_levels_storey() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3000.0).unwrap();
        let outline = vec![
            [0.0, 0.0, 3000.0],
            [6000.0, 0.0, 3000.0],
            [6000.0, 4000.0, 3000.0],
        ];
        let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline);
        slab.level = Some(OnLevel {
            id: first,
            reaches_above: false,
        });
        doc.add_opo(slab);
        let export = export(&doc, "2026-12-15T00:00:00").expect("exports");
        assert!(export.left_out.is_empty(), "{:?}", export.left_out);
        let text = String::from_utf8(export.bytes).expect("UTF-8");
        assert_eq!(text.matches("=IFCSLAB(").count(), 1, "{text}");
        assert_eq!(text.matches("=IFCMATERIALLAYER(").count(), 3, "{text}");
        // The top is at the level: the underside 290 mm below the storey's height.
        assert!(text.contains(",-290.)"), "{text}");
        let id = |l: &str| l.split('=').next().unwrap_or_default().to_owned();
        let storey = text
            .lines()
            .find(|l| l.contains("=IFCBUILDINGSTOREY(") && l.contains("'First floor'"))
            .map(id)
            .expect("the storey");
        assert!(
            text.lines().any(|l| {
                l.contains("=IFCRELCONTAINEDINSPATIALSTRUCTURE(")
                    && l.ends_with(&format!(",{storey});"))
            }),
            "{text}"
        );
    }
}

/// A stored loop as the IFC outline it is written with: its arcs kept, a whole circle as two arcs.
/// `None` for an edge IFC cannot take exactly (a general curve, or a kind this version does not
/// know), so the outline is then written as its corners.
fn ifc_edges(edges: &[StoredEdge], unit_mm: f64) -> Option<Vec<OutlineEdge>> {
    let at = |p: Point| [p[0] * unit_mm, p[1] * unit_mm];
    let mut out = Vec::new();
    for edge in edges {
        match edge {
            StoredEdge::Line { start, end } => out.push(OutlineEdge::Line {
                start: at(*start),
                end: at(*end),
            }),
            StoredEdge::Arc {
                start,
                through,
                end,
            } => out.push(OutlineEdge::Arc {
                start: at(*start),
                through: at(*through),
                end: at(*end),
            }),
            StoredEdge::Circle {
                centre,
                radius,
                x,
                y,
            } => {
                let point = |t: f64| {
                    at([
                        centre[0] + radius * (t.cos() * x[0] + t.sin() * y[0]),
                        centre[1] + radius * (t.cos() * x[1] + t.sin() * y[1]),
                        0.0,
                    ])
                };
                let quarter = std::f64::consts::FRAC_PI_2;
                for half in [0.0, 2.0 * quarter] {
                    out.push(OutlineEdge::Arc {
                        start: point(half),
                        through: point(half + quarter),
                        end: point(half + 2.0 * quarter),
                    });
                }
            }
            StoredEdge::Curve { .. } | StoredEdge::Other(_) => return None,
        }
    }
    Some(out)
}
