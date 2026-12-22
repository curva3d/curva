//! The document's roofs as IFC (spec `docs/specs/roofs.md`, "Files"): each roof's type with its
//! layer set, and one styled body for each layer, its faces read from the triangle mesh OPO builds
//! the layer from.

use crate::convert::MM;
use crate::roofs;
use crate::slabs;
use crate::walls::WallError;
use curva_document::ObjectStyle;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_ifc::{Layer, Roof, RoofBody};
use curva_kernel::Point;
use serde_json::{Map, Value};

/// The roof `object` as IFC, its bodies in millimetres from the model's zero. `unit_mm` is the
/// model's unit, `number` counts the roofs from 1, and `styles` are the document's, for the roof's
/// layers.
pub(crate) fn roof(
    object: &OpoObject,
    unit_mm: f64,
    number: usize,
    styles: &[ObjectStyle],
) -> Result<Roof, WallError> {
    let outline = object
        .inputs
        .get(BOUNDARY)
        .ok_or_else(|| WallError("it has no outline".into()))?;
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.inputs.get(&slabs::hole(n)).cloned())
        .collect();
    let style = object.style.as_ref().map(|s| s.name.as_str());
    let built = roofs::built_values(styles, &object.values, style)?;
    let colours = roofs::material_colours();
    let mut bodies = Vec::new();
    for part in roofs::parts(outline, &holes, &built, unit_mm)? {
        let mesh = part
            .body
            .mesh()
            .map_err(|_| WallError("a solid cannot be meshed".into()))?;
        let positions: Vec<Point> = mesh
            .positions
            .iter()
            .map(|p| p.map(|c| c * unit_mm))
            .collect();
        let material = part.material.unwrap_or_else(|| "roof".to_owned());
        let colour = colours
            .iter()
            .find(|(key, _)| *key == material)
            .and_then(|(_, colour)| colour.as_deref())
            .and_then(colour_of);
        bodies.push(RoofBody {
            material,
            colour,
            faces: curva_ifc::faces_of_mesh(&positions, &mesh.triangles),
        });
    }
    let type_name = object
        .values
        .style
        .as_ref()
        .map_or(roofs::DEFAULT_STYLE, |s| s.name.as_str())
        .to_owned();
    Ok(Roof {
        name: format!("Roof {number}"),
        type_name,
        form: object
            .values
            .get("form")
            .and_then(Value::as_str)
            .unwrap_or("gable")
            .to_owned(),
        layers: layers_of(&built),
        bodies,
    })
}

/// The roof's layers, top down, from its built values (OPO gives them in metres).
fn layers_of(built: &Map<String, Value>) -> Vec<Layer> {
    built
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|layer| {
            let material = layer.get("material").and_then(Value::as_str)?;
            let thickness = layer.get("thickness").and_then(Value::as_f64)?;
            Some(Layer {
                material: material.to_owned(),
                thickness: thickness * MM,
            })
        })
        .collect()
}

/// A `#rrggbb` colour as three channels from 0 to 1.
fn colour_of(hex: &str) -> Option<[f64; 3]> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    let channel = |at: usize| {
        u8::from_str_radix(&digits[at..at + 2], 16)
            .ok()
            .map(|v| f64::from(v) / 255.0)
    };
    Some([channel(0)?, channel(2)?, channel(4)?])
}

#[cfg(test)]
mod tests {
    use super::{colour_of, roof};
    use crate::ifc::export;
    use crate::roofs::{self, ROOF_TYPE};
    use crate::slabs::hole;
    use curva_document::Document;
    use curva_document::opo::{BOUNDARY, OpoObject};
    use curva_ifc::Face;

    /// The corners of an axis-aligned rectangle of `w` by `d` millimetres, at the zero.
    fn rectangle(w: f64, d: f64) -> Vec<[f64; 3]> {
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, d, 0.0], [0.0, d, 0.0]]
    }

    /// Whether every directed edge of the faces has its opposite edge once, and whether their
    /// volume, by the divergence theorem with holes taken out, is `volume`.
    fn closed_and_volume(faces: &[Face]) -> (bool, f64) {
        let key = |p: &[f64; 3]| p.map(f64::to_bits);
        let mut edges = std::collections::HashMap::new();
        let mut volume = 0.0;
        for face in faces {
            for corners in std::iter::once(&face.outer).chain(&face.holes) {
                for (i, a) in corners.iter().enumerate() {
                    let b = &corners[(i + 1) % corners.len()];
                    *edges.entry((key(a), key(b))).or_insert(0usize) += 1;
                }
            }
            let n = newell(&face.outer);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let area = |corners: &[[f64; 3]]| {
                let m = newell(corners);
                (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt() / 2.0
            };
            let holes: f64 = face.holes.iter().map(|h| area(h)).sum();
            let unit = n.map(|x| x / len);
            let d = unit[0] * face.outer[0][0]
                + unit[1] * face.outer[0][1]
                + unit[2] * face.outer[0][2];
            volume += d * (len / 2.0 - holes) / 3.0;
        }
        let closed = edges
            .iter()
            .all(|(&(a, b), &count)| count == 1 && edges.get(&(b, a)) == Some(&1));
        (closed, volume)
    }

    /// Twice the area of a loop, as a vector.
    fn newell(corners: &[[f64; 3]]) -> [f64; 3] {
        let mut n = [0.0; 3];
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        n
    }

    /// The roof's object in `doc`, and the volume of the solids OPO builds it from, in millimetres
    /// cubed (the test's unit is the millimetre).
    fn built_roof(doc: &Document) -> (OpoObject, f64) {
        let id = doc.state().objects[0].id;
        let object = doc.opo_object(id).expect("the roof").clone();
        let style = object.style.as_ref().map(|s| s.name.as_str());
        let built =
            roofs::built_values(doc.object_styles(), &object.values, style).expect("builds");
        let outline = object.inputs[BOUNDARY].clone();
        let holes: Vec<Vec<[f64; 3]>> = (0..)
            .map_while(|n| object.inputs.get(&hole(n)).cloned())
            .collect();
        let volume = roofs::solids(&outline, &holes, &built, 1.0)
            .expect("solids")
            .iter()
            .map(|body| body.volume().expect("a volume"))
            .sum();
        (object, volume)
    }

    #[test]
    fn a_gable_roof_is_written_as_closed_faces_with_the_volume_of_its_body() {
        let mut doc = Document::default();
        doc.add_opo(OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, rectangle(6000.0, 4000.0)));
        let (object, body_volume) = built_roof(&doc);
        let roof = roof(&object, 1.0, 1, doc.object_styles()).expect("a roof");
        assert_eq!(roof.form, "gable");
        assert!(!roof.bodies.is_empty(), "the roof has no bodies");
        // The body is the filled solid the Roof command builds, with its thickness, so it has more
        // faces than a plain block of five; the count is not fixed here.
        assert!(!roof.bodies[0].faces.is_empty());
        let (closed, volume) = closed_and_volume(&roof.bodies[0].faces);
        assert!(closed, "the shell is not closed");
        assert!(
            (volume - body_volume).abs() < body_volume * 1e-6,
            "{volume} != {body_volume}"
        );
    }

    #[test]
    fn a_roof_with_an_opening_is_written_with_its_hole_and_the_volume_of_its_body() {
        let mut doc = Document::default();
        doc.add_opo(
            OpoObject::new(ROOF_TYPE)
                .with_input(BOUNDARY, rectangle(6000.0, 4000.0))
                .with_input(
                    &hole(0),
                    vec![
                        [2000.0, 1500.0, 0.0],
                        [3000.0, 1500.0, 0.0],
                        [3000.0, 2500.0, 0.0],
                        [2000.0, 2500.0, 0.0],
                    ],
                ),
        );
        let (object, body_volume) = built_roof(&doc);
        let roof = roof(&object, 1.0, 1, doc.object_styles()).expect("a roof");
        let faces = &roof.bodies[0].faces;
        assert!(
            faces.iter().any(|f| !f.holes.is_empty()),
            "a face with the opening"
        );
        let (closed, volume) = closed_and_volume(faces);
        assert!(closed, "the shell is not closed");
        assert!(
            (volume - body_volume).abs() < body_volume * 1e-6,
            "{volume} != {body_volume}"
        );
    }

    #[test]
    fn a_roof_is_written_on_its_storey_as_an_ifcroof_of_its_form() {
        let mut doc = Document::default();
        doc.add_opo(OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, rectangle(6000.0, 4000.0)));
        let export = export(&doc, "2026-12-22T00:00:00").expect("exports");
        assert!(export.left_out.is_empty(), "{:?}", export.left_out);
        let text = String::from_utf8(export.bytes).expect("UTF-8");
        assert_eq!(text.matches("=IFCROOF(").count(), 1, "{text}");
        assert!(text.contains("GABLE_ROOF"), "{text}");
        assert!(text.matches("=IFCFACETEDBREP(").count() >= 1, "{text}");
    }

    #[test]
    fn a_roof_writes_its_type_with_its_layer_set_and_a_coloured_body_per_layer() {
        let mut doc = Document::default();
        doc.add_opo(OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, rectangle(6000.0, 4000.0)));
        let export = export(&doc, "2026-12-22T00:00:00").expect("exports");
        let text = String::from_utf8(export.bytes).expect("UTF-8");
        assert_eq!(text.matches("=IFCROOFTYPE(").count(), 1, "{text}");
        assert!(text.contains("=IFCMATERIALLAYERSET("), "{text}");
        assert!(text.contains("=IFCMATERIALLAYER("), "{text}");
        assert!(text.contains("=IFCSTYLEDITEM("), "{text}");
        assert!(text.contains("=IFCCOLOURRGB("), "{text}");
    }

    #[test]
    fn a_colour_is_read_from_its_hex_form() {
        assert_eq!(colour_of("#ffffff"), Some([1.0, 1.0, 1.0]));
        assert_eq!(colour_of("#000000"), Some([0.0, 0.0, 0.0]));
        assert_eq!(colour_of("ffffff"), None);
        assert_eq!(colour_of("#fff"), None);
    }
}
