//! The `What` command, as Rhino 8 describes each object (#842): one block per selected object,
//! with its name, layer and geometry (the kind, the number of surfaces, and for bodies the edge
//! tally; for curves their degree and control points, or a circle or arc's centre, radius, start
//! and end). It gives no volume, area or length: those are other commands' work. The window Rhino
//! opens for the text is a user-interface step, to confirm on screen.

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
        Shape::Body(body) => body_described(body),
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
        Annotation::Level(l) => {
            let places = curva_document::annotation::level_places(
                doc.state().unit,
                &curva_document::annotation::standard_styles(false)[1],
            );
            format!(
                "level {}",
                curva_document::annotation::level_text(l.height(), places)
            )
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
        Annotation::NorthArrow(_) => "north arrow".to_owned(),
        Annotation::RevisionCloud(c) => format!("revision cloud for revision {}", c.mark),
        Annotation::Table(t) => match t.kind {
            curva_document::sheet::TableKind::SheetIndex => "sheet index".to_owned(),
            curva_document::sheet::TableKind::Revisions(_) => "revision table".to_owned(),
        },
    }
}

/// A curve: its kind, and for a circle or an arc its centre, radius, start and end.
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
    match curve {
        Curve::Line { start, end } => {
            format!("line from {} to {}", point_text(*start), point_text(*end))
        }
        Curve::Circle {
            centre,
            radius,
            x,
            y,
        } => {
            let start = on_circle(*centre, *radius, *x, *y, 0.0);
            format!(
                "circle, centre {}, radius {}, start {}, end {}",
                point_text(*centre),
                doc.length_text(*radius),
                point_text(start),
                point_text(start)
            )
        }
        Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        } => format!(
            "arc, centre {}, radius {}, start {}, end {}, sweep {:.2}°",
            point_text(*centre),
            doc.length_text(*radius),
            point_text(on_circle(*centre, *radius, *x, *y, 0.0)),
            point_text(on_circle(*centre, *radius, *x, *y, *sweep)),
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
                "NURBS curve, degree {degree}, {} control points, {}",
                points.len(),
                if rational { "rational" } else { "non-rational" }
            )
        }
        _ => kind.to_owned(),
    }
}

/// A circle's or arc's point at `angle` radians from its start, which lies along `x`.
fn on_circle(centre: Point, radius: f64, x: Point, y: Point, angle: f64) -> Point {
    let (sin, cos) = angle.sin_cos();
    std::array::from_fn(|i| centre[i] + radius * (cos * x[i] + sin * y[i]))
}

/// A solid, or a surface or polysurface: its kind and face count; then its edge tally.
fn body_described(body: &curva_kernel::Body) -> String {
    let faces = body.face_count().unwrap_or(0);
    let mut lines = Vec::new();
    if body.is_solid() {
        lines.push(format!("closed solid polysurface with {faces} surfaces"));
    } else if faces > 1 {
        lines.push(format!("open polysurface with {faces} surfaces"));
    } else {
        lines.push("surface".to_owned());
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
        assert!(!text.contains("volume"), "{text}");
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
        assert!(
            text.contains("start (25.000, 0.000, 0.000), end (25.000, 0.000, 0.000)"),
            "{text}"
        );
        assert!(!text.contains("long"), "{text}");
    }

    /// An arc's start and end, from its centre and plane, as Rhino 8 gives them; no length.
    #[test]
    fn an_arc_gives_its_start_and_end_and_no_length() {
        let mut doc = Document::default();
        let arc = Curve::arc(
            [0.0; 3],
            [5.0, 0.0, 0.0],
            [0.0, 5.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .unwrap();
        let id = doc.add(arc);
        doc.select(&[id]);
        let processor = run(&mut doc, &["what"]);
        let text = &processor.log()[0];
        assert!(
            text.contains("start (5.000, 0.000, 0.000), end (0.000, 5.000, 0.000)"),
            "{text}"
        );
        assert!(!text.contains("long"), "{text}");
    }
}
