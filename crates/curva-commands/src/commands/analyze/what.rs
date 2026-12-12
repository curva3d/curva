//! The `What` command, as Rhino 8 describes each object (#842): one block per selected object,
//! with its name, layer and geometry (the kind, the sizes, and for bodies the edge tally; for
//! curves their degree and control points, or the circle or arc's centre and radius). The window
//! Rhino opens for the text is a user-interface step, to confirm on screen.

use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_kernel::{Curve, Point};

/// `What`: what the chosen objects are, one description each.
#[derive(Default)]
pub struct What;

impl Recipe for What {
    const NAME: &'static str = "what";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.what.objects")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let described: Vec<String> = cx
            .doc
            .state()
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .map(|o| block(o, cx.doc))
            .collect();
        Ok(Made {
            message: Some(Message::with("done.what", vec![described.join("\n\n")])),
            ..Made::default()
        })
    }
}

/// One object's block: its name, its layer, then what it is.
fn block(o: &curva_document::Object, doc: &curva_document::Document) -> String {
    let name = if o.name.is_empty() {
        "(not named)"
    } else {
        o.name.as_str()
    };
    let layer = doc.state().layer(o.layer).map_or("?", |l| l.name.as_str());
    format!(
        "Object name: {name}\nLayer name: {layer}\n    {}",
        described(o, doc)
    )
}

/// A point written as its three coordinates.
fn point_text(p: Point) -> String {
    format!("({:.3}, {:.3}, {:.3})", p[0], p[1], p[2])
}

/// One object, as `What` describes it.
fn described(o: &curva_document::Object, doc: &curva_document::Document) -> String {
    match &o.shape {
        Shape::Annotation(a) => annotation_described(a, doc),
        Shape::Curve(curve) => curve_described(curve, doc),
        Shape::Body(body) => body_described(body, doc.state().unit),
        Shape::Instance(i) => {
            let name = doc
                .definitions()
                .iter()
                .find(|d| d.id == i.definition)
                .map_or("?", |d| d.name.as_str());
            format!("block instance of {name}")
        }
        Shape::Opo(opo) => format!(
            "OPO object of type {}{}",
            opo.opo_type,
            if opo.host.is_some() {
                ", in a wall"
            } else {
                ""
            }
        ),
        Shape::Mesh(mesh) => format!(
            "{}mesh of {} points and {} faces",
            if mesh.is_closed() { "closed " } else { "" },
            mesh.vertices().len(),
            mesh.faces().count()
        ),
        Shape::SubD(subd) => format!(
            "SubD of {} cage points and {} faces",
            subd.cage().vertices().len(),
            subd.cage().faces().count()
        ),
    }
}

/// An annotation: its kind and what it says or measures.
fn annotation_described(a: &Annotation, doc: &curva_document::Document) -> String {
    match a {
        Annotation::Text(text) => {
            format!("text \"{}\"", text.content.replace('\n', " "))
        }
        Annotation::Dimension(d) => {
            format!("dimension of {}", doc.length_text(d.value()))
        }
        Annotation::Radial(r) => {
            let kind = if r.diameter { "diameter" } else { "radius" };
            format!("{kind} dimension of {}", doc.length_text(r.value()))
        }
        Annotation::Angle(a) => {
            format!("angle dimension of {:.2}°", a.value())
        }
        Annotation::Ordinate(o) => {
            let axis = match o.axis {
                curva_document::annotation::OrdinateAxis::X => "X",
                curva_document::annotation::OrdinateAxis::Y => "Y",
            };
            format!(
                "ordinate dimension of {} in {axis}",
                doc.length_text(o.value())
            )
        }
        Annotation::ArcLength(a) => {
            format!("arc length dimension of {}", doc.length_text(a.value()))
        }
        Annotation::Leader(l) => {
            format!("leader \"{}\"", l.content.replace('\n', " "))
        }
        Annotation::Dot(d) => {
            format!("dot \"{}\"", d.content.replace('\n', " "))
        }
        Annotation::Hatch(h) => {
            format!("hatch of {} at scale {}", h.pattern, h.scale)
        }
        Annotation::ScaleBar(_) => "scale bar".to_owned(),
        Annotation::Table(t) => match t.kind {
            curva_document::sheet::TableKind::SheetIndex => "sheet index".to_owned(),
            curva_document::sheet::TableKind::Revisions(_) => "revision table".to_owned(),
        },
    }
}

/// A curve: its kind and length, or a point and where it is.
fn curve_described(curve: &Curve, doc: &curva_document::Document) -> String {
    let kind = match curve {
        Curve::Point { at } => {
            return format!("point at {:.3}, {:.3}, {:.3}", at[0], at[1], at[2]);
        }
        Curve::Line { .. } => "line",
        Curve::Polyline { closed: true, .. } => "closed polyline",
        Curve::Polyline { .. } => "polyline",
        Curve::Circle { .. } => "circle",
        Curve::Arc { .. } => "arc",
        Curve::Nurbs { .. } => "control-point curve",
        Curve::Compound { .. } => "joined curve",
        Curve::Interpolated { .. } => "interpolated curve",
    };
    let length = curve
        .length()
        .map(|l| format!(", {} long", doc.length_text(l)))
        .unwrap_or_default();
    match curve {
        Curve::Line { start, end } => format!(
            "line from {} to {}{length}",
            point_text(*start),
            point_text(*end)
        ),
        Curve::Circle { centre, radius, .. } => format!(
            "circle, centre {}, radius {}{length}",
            point_text(*centre),
            doc.length_text(*radius)
        ),
        Curve::Arc {
            centre,
            radius,
            sweep,
            ..
        } => format!(
            "arc, centre {}, radius {}, sweep {:.2}°{length}",
            point_text(*centre),
            doc.length_text(*radius),
            sweep.to_degrees()
        ),
        Curve::Nurbs {
            degree,
            points,
            weights,
            ..
        } => {
            let rational = weights.iter().any(|w| (w - 1.0).abs() > 1e-12);
            format!(
                "NURBS curve, degree {degree}, {} control points, {}{length}",
                points.len(),
                if rational { "rational" } else { "non-rational" }
            )
        }
        _ => format!("{kind}{length}"),
    }
}

/// A solid with its volume, or a surface with its area; then its faces and its edge tally.
fn body_described(body: &curva_kernel::Body, unit: curva_document::Unit) -> String {
    let faces = body.face_count().unwrap_or(0);
    let mut lines = Vec::new();
    if body.is_solid() {
        let volume = body
            .volume()
            .map(|v| format!(", volume {}", curva_document::units::format_volume(v, unit)))
            .unwrap_or_default();
        lines.push(format!(
            "closed solid polysurface with {faces} surfaces{volume}"
        ));
    } else {
        let area = body
            .area()
            .map(|a| format!(", area {}", curva_document::units::format_area(a, unit)))
            .unwrap_or_default();
        lines.push(if faces > 1 {
            format!("open polysurface with {faces} surfaces{area}")
        } else {
            format!("surface{area}")
        });
    }
    if let (Ok(edges), Ok(naked)) = (body.edge_curves(), body.naked_edges()) {
        let manifold = edges.len().saturating_sub(naked.len());
        lines.push(if naked.is_empty() {
            format!("Edge tally: {manifold} manifold edges")
        } else {
            format!(
                "Edge tally: {manifold} manifold edges, {} naked edges",
                naked.len()
            )
        });
    }
    lines.join("\n    ")
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    /// The lines Rhino 8's description gives for a 10 x 5 x 3 box (#842).
    #[test]
    fn a_box_is_a_closed_solid_with_its_edge_tally() {
        let mut doc = Document::default();
        let id = doc.add_body(Body::cuboid([0.0; 3], [10.0, 5.0, 3.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["what"]);
        let text = &processor.log()[0];
        assert!(text.contains("Layer name: Default"), "{text}");
        assert!(
            text.contains("closed solid polysurface with 6 surfaces"),
            "{text}"
        );
        assert!(text.contains("Edge tally: 12 manifold edges"), "{text}");
    }

    /// The circle's centre and radius, as Rhino 8 gives them for a circle of radius 5.
    #[test]
    fn a_circle_gives_its_centre_and_radius() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([20.0, 0.0, 0.0], 5.0).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["what"]);
        let text = &processor.log()[0];
        assert!(
            text.contains("circle, centre (20.000, 0.000, 0.000)"),
            "{text}"
        );
    }
}
