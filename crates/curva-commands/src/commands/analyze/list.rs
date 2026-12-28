//! `List`: writes what each chosen object is into the command history: its kind, layer, id, size,
//! and whether it is closed or open. A built wall or door gives its type and path too.

use super::length::path_length;
use crate::commands::support::figures;
use crate::commands::{ask_objects, objects_or_selection};
use crate::{Answer, Command, Message, Step};
use curva_document::opo::PATH;
use curva_document::{Document, Object, Shape};

/// The running command.
#[derive(Default)]
pub struct List;

impl Command for List {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(chosen) = objects_or_selection(doc, answer) else {
            return ask_objects("prompt.list.objects");
        };
        let lines: Vec<String> = doc
            .state()
            .objects
            .iter()
            .filter(|object| chosen.contains(&object.id))
            .map(|object| describe(doc, object))
            .collect();
        Step::Done(Some(Message::with("done.list", vec![lines.join("\n")])))
    }
}

/// One object as one line: kind, layer, id, size, and closed or open where that means something.
fn describe(doc: &Document, object: &Object) -> String {
    let layer = doc
        .state()
        .layer(object.layer)
        .map_or_else(String::new, |layer| layer.name.clone());
    let unit = doc.state().unit.symbol();
    let (kind, size, closed): (String, String, Option<bool>) = match &object.shape {
        Shape::Curve(curve) => {
            let size = curve
                .length()
                .map_or_else(|_| String::new(), |length| doc.length_text(length));
            ("Curve".into(), size, curve.is_closed().ok())
        }
        Shape::Body(body) if body.is_solid() => {
            let size = body
                .volume()
                .map_or_else(|_| String::new(), |v| format!("{} {unit}³", figures(v)));
            ("Solid".into(), size, Some(true))
        }
        Shape::Body(body) => {
            let size = body
                .area()
                .map_or_else(|_| String::new(), |a| format!("{} {unit}²", figures(a)));
            let closed = body.naked_edges().ok().map(|naked| naked.is_empty());
            ("Surface".into(), size, closed)
        }
        Shape::Mesh(mesh) => {
            let size = format!("{} {unit}²", figures(mesh.area()));
            // Closed means watertight: no edge is left naked, as in Rhino.
            let closed = mesh.face_count() > 0 && mesh.naked_edges().is_empty();
            ("Mesh".into(), size, Some(closed))
        }
        _ => match doc.opo_object(object.id) {
            Some(item) => {
                let size = item
                    .inputs
                    .get(PATH)
                    .map_or_else(String::new, |path| doc.length_text(path_length(path)));
                (item.opo_type.to_string(), size, None)
            }
            None => ("Object".into(), String::new(), None),
        },
    };
    let state = match closed {
        Some(true) => "closed",
        Some(false) => "open",
        None => "",
    };
    [
        kind.to_owned(),
        format!("layer {layer}"),
        format!("id {}", object.id),
        size,
        state.to_owned(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(", ")
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn a_line_and_a_solid_are_listed_with_kind_id_size_and_state() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [3.0, 0.0, 0.0]).unwrap());
        let cube = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap());
        doc.select(&[line, cube]);
        let processor = run(&mut doc, &["list"]);
        let text = processor.log().join("\n");
        assert!(text.contains("Curve, layer"), "{text}");
        assert!(
            text.contains(&format!("id {line}, 3.000 mm, open")),
            "{text}"
        );
        assert!(text.contains("Solid, layer"), "{text}");
        assert!(
            text.contains(&format!("id {cube}, 1000 mm³, closed")),
            "{text}"
        );
    }
}
