//! IFC on Curva's list of formats (#990): the model's walls, slabs, doors and windows written as an IFC file, as
//! `Export` offers it. Each thing the file does not hold is listed in the command bar, as DXF
//! lists what it leaves out. `Import` reads an `.ifc` file's products in: exact solids and meshes (see [`import`]).

use crate::ifc;
use curva_document::Document;
use curva_document::Shape;
use curva_document::formats::{Done, Format as Listed};
use std::path::Path;
use std::time::SystemTime;

/// `.ifc` files, as the list holds them: written from the model, and read into it by `Import`.
#[must_use]
pub fn ifc() -> Listed {
    Listed {
        import: Some(import),
        export: Some(export),
        ..Listed::new("files.ifc", &["ifc"])
    }
}

/// An `.ifc` file read into the open model. Each product's extrusions become solids, and its face sets
/// meshes, on a layer named for its class under `IFC`, with its name and colour, and its GlobalId,
/// class, storey and property sets as user text. What was left out is named in the message, with its
/// count.
///
/// # Errors
///
/// When the file cannot be read or parsed, has no length unit, or a mesh is not valid.
fn import(doc: &mut Document, path: &Path, shown: &str) -> Result<Done, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let text = decode(bytes);
    let file =
        curva_ifc::read::read(&text).map_err(|e| format!("line {}: {}", e.line, e.message))?;
    let found = curva_ifc::import::products(&file)?;
    // The file's geometry is in millimetres; the model takes its own unit.
    let model_mm = doc.state().unit.millimetres();
    let per_mm = 1.0 / model_mm;
    let mut simplified = found.simplified.clone();
    let made = crate::ifc_objects::build(doc, &found.imported, &mut simplified, per_mm);
    let as_objects: std::collections::BTreeSet<usize> = made.iter().map(|(i, _)| *i).collect();
    for (i, id) in made {
        label(doc, id, &found.imported[i]);
    }
    // Each product is built whole before anything is added for it: one that cannot be read is
    // left out and named, and the rest of the file still comes in.
    let mut uncut = 0;
    let mut unread: Vec<String> = Vec::new();
    for (i, item) in found.imported.iter().enumerate() {
        if as_objects.contains(&i) {
            continue;
        }
        match item_shapes(item, model_mm) {
            Ok((shapes, cut_short)) => {
                uncut += cut_short;
                let layer = doc.layer_at_path(&format!("IFC::{}", item.class));
                let ids: Vec<u64> = shapes
                    .into_iter()
                    .map(|shape| doc.add_shape_on(shape, Some(layer)))
                    .collect();
                for id in ids {
                    label(doc, id, item);
                }
            }
            Err(reason) => unread.push(format!("{} #{} ({reason})", item.class, item.id)),
        }
    }
    let left: u32 = found.left_out.values().sum();
    let named: u32 = simplified.values().sum();
    let mut summary = format!(
        "{} objects in, {} left out ({}), {} in no storey, {} solids drawn with a named simplification ({}), {} solids came in without an opening cut",
        found.imported.len(),
        left,
        top_reasons(&found.left_out),
        found.without_storey,
        named,
        top_reasons(&simplified),
        uncut
    );
    if !unread.is_empty() {
        let first: Vec<&str> = unread.iter().take(5).map(String::as_str).collect();
        summary.push_str(&format!(
            "; {} products could not be read and were left out: {}",
            unread.len(),
            first.join("; ")
        ));
    }
    Ok(Done {
        key: "done.import",
        args: vec![shown.to_owned(), summary],
    })
}

/// The shapes of one product that is not a Curva object, scaled to the model's unit, and how many
/// of its solids came in without an opening cut. Fails, with the reason, when any part cannot be
/// read: then none of its parts is added.
fn item_shapes(
    item: &curva_ifc::import::Imported,
    model_mm: f64,
) -> Result<(Vec<Shape>, u32), String> {
    let to_model = curva_kernel::Similarity::scaling([0.0; 3], 1.0 / model_mm);
    let mut shapes = Vec::new();
    let mut uncut = 0;
    for prism in &item.prisms {
        let (body, cut_short) = prism_body(prism)?;
        uncut += u32::from(cut_short);
        let body = if model_mm == 1.0 {
            body
        } else {
            body.mapped(&to_model)
        };
        shapes.push(Shape::Body(body));
    }
    if !item.faces.is_empty() {
        let mesh = crate::ifc_faces::mesh_of(&item.faces)?;
        let mesh = if model_mm == 1.0 {
            mesh
        } else {
            mesh.mapped(&to_model)
        };
        shapes.push(Shape::Mesh(mesh));
    }
    Ok((shapes, uncut))
}

/// The exact solid of an extrusion: its outline and holes, swept along its direction by its depth, then
/// cut by each of its clips in turn.
fn prism_body(prism: &curva_ifc::import::Prism) -> Result<(curva_kernel::Body, bool), String> {
    let mut curves = vec![curve_of(&prism.outer)?];
    for hole in &prism.holes {
        curves.push(curve_of(hole)?);
    }
    let mut body = curva_kernel::Body::extruded(&curves, prism.direction, prism.depth, true)
        .map_err(|e| e.to_string())?;
    // An opening is a box taken out by the kernel. One that cannot be cut leaves the solid whole, and
    // the solid is counted as coming in without it.
    let mut cut_short = false;
    for cut in &prism.cuts {
        let taken = curva_kernel::Body::cuboid_on(cut.corner, cut.x, cut.y, cut.size)
            .ok()
            .and_then(|tool| {
                body.combined(&tool, curva_kernel::Combine::Difference)
                    .ok()
                    .flatten()
            });
        match taken {
            Some(next) => body = next,
            None => cut_short = true,
        }
    }
    for clip in &prism.clips {
        let how = if clip.remove {
            curva_kernel::Combine::Difference
        } else {
            curva_kernel::Combine::Intersection
        };
        let reach = reach_of(prism, clip.origin);
        body = body
            .combined(&half_space(clip, reach)?, how)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "a clipping leaves nothing".to_owned())?;
    }
    Ok((body, cut_short))
}

/// How far a clip's slab must reach from its plane, in millimetres: far enough to hold the whole solid,
/// measured from the clip's origin, with its depth.
fn reach_of(prism: &curva_ifc::import::Prism, origin: [f64; 3]) -> f64 {
    use curva_ifc::import::Outline;
    let distance = |p: [f64; 3]| {
        (0..3)
            .map(|i| (p[i] - origin[i]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let far = std::iter::once(&prism.outer)
        .chain(prism.holes.iter())
        .map(|outline| match outline {
            Outline::Polygon(points) => points.iter().map(|p| distance(*p)).fold(0.0, f64::max),
            Outline::Circle { centre, radius, .. } => distance(*centre) + radius,
        })
        .fold(0.0, f64::max);
    2.0 * (far + prism.depth) + 1.0
}

/// A half-space as a slab: its bound (the plane's square, or a bounded half-space's boundary), pushed
/// along the clip's normal by `reach`.
fn half_space(clip: &curva_ifc::import::Clip, reach: f64) -> Result<curva_kernel::Body, String> {
    let n = clip.normal;
    let mut bound = match &clip.boundary {
        Some(points) => points.clone(),
        None => {
            // Two unit axes across the plane: the first is the normal crossed with the axis it is least
            // like, and the second is the normal crossed with the first.
            let helper = if n[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let u = cross_unit(n, helper);
            let v = cross_unit(n, u);
            let at = |a: f64, b: f64| -> [f64; 3] {
                std::array::from_fn(|i| clip.origin[i] + u[i] * a + v[i] * b)
            };
            vec![
                at(-reach, -reach),
                at(reach, -reach),
                at(reach, reach),
                at(-reach, reach),
            ]
        }
    };
    // An IFC polyline repeats its first point at its end; a closed polyline must not.
    if bound.len() > 1 && bound.first() == bound.last() {
        bound.pop();
    }
    let outline = curva_kernel::Curve::polyline(bound, true).map_err(|e| e.to_string())?;
    curva_kernel::Body::extruded(&[outline], n, reach, true).map_err(|e| e.to_string())
}

/// The largest entries of a count by class and reason, as text: at most three, then how many more.
fn top_reasons(counts: &std::collections::BTreeMap<(String, String), u32>) -> String {
    if counts.is_empty() {
        return "none".to_owned();
    }
    let mut rows: Vec<(&(String, String), &u32)> = counts.iter().collect();
    rows.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let mut parts: Vec<String> = rows
        .iter()
        .take(3)
        .map(|((class, reason), n)| format!("{n} {class}: {reason}"))
        .collect();
    if rows.len() > 3 {
        parts.push(format!("and {} more", rows.len() - 3));
    }
    parts.join("; ")
}

/// The unit vector of `a × b`.
fn cross_unit(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    let c = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let length = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    c.map(|x| x / length)
}

/// A profile's curve: a closed polyline, or a circle.
fn curve_of(outline: &curva_ifc::import::Outline) -> Result<curva_kernel::Curve, String> {
    use curva_ifc::import::Outline;
    let curve = match outline {
        Outline::Polygon(points) => curva_kernel::Curve::polyline(points.clone(), true),
        Outline::Circle {
            centre,
            radius,
            x,
            y,
        } => curva_kernel::Curve::circle_on(*centre, *radius, *x, *y),
    };
    curve.map_err(|e| e.to_string())
}

/// The name, colour and IFC facts of an imported object, as user text.
fn label(doc: &mut Document, id: u64, item: &curva_ifc::import::Imported) {
    if !item.name.is_empty() {
        doc.set_object_name(id, &item.name);
    }
    if let Some(colour) = item.colour {
        doc.set_colour(&[id], Some(colour));
    }
    doc.set_user_text(&[id], "IFC GlobalId", &item.global_id);
    doc.set_user_text(&[id], "IFC class", &item.class);
    if let Some(storey) = &item.storey {
        doc.set_user_text(&[id], "IFC storey", storey);
    }
    for (key, value) in &item.properties {
        doc.set_user_text(&[id], key, value);
    }
}

/// A file's text: UTF-8 as it is, and any other bytes read as Latin-1 (each byte one character),
/// so that an older or other program's file still comes in rather than failing.
fn decode(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => e.into_bytes().into_iter().map(char::from).collect(),
    }
}

/// The model's walls, slabs, doors and windows written to `path` as an IFC file, through a partial file so a
/// failed write never leaves half a building. The file's time stamp is the time of this call.
fn export(doc: &Document, only: Option<&[u64]>, path: &Path, shown: &str) -> Result<Done, String> {
    if only.is_some() {
        return Err(
            "an IFC file holds the whole model, so use Export, not ExportSelected".to_owned(),
        );
    }
    let exported = ifc::export(doc, &iso_utc(SystemTime::now())).map_err(|e| e.to_string())?;
    let partial = path.with_extension("partial");
    std::fs::write(&partial, &exported.bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, path).map_err(|e| e.to_string())?;
    Ok(Done {
        key: "done.export_ifc",
        args: vec![shown.to_owned(), summary(&exported.left_out)],
    })
}

/// What the file leaves out, for the command bar: the first few things by name, then how many
/// more. A drawing can leave out hundreds of lines, so the bar never lists them all.
fn summary(left_out: &[String]) -> String {
    const NAMED: usize = 5;
    if left_out.is_empty() {
        return "walls, slabs, doors, windows and solids written, nothing left out".to_owned();
    }
    let named = left_out
        .iter()
        .take(NAMED)
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    let more = left_out.len().saturating_sub(NAMED);
    let tail = if more > 0 {
        format!("; and {more} more")
    } else {
        String::new()
    };
    format!(
        "walls, slabs, doors, windows and solids written; left out {}: {named}{tail}",
        left_out.len()
    )
}

/// `time` in UTC to the second, as ISO 8601 with no zone: the form IFC writes its time stamp in.
fn iso_utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let (days, of_day) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60
    )
}

/// The civil date (year, month, day) of `days` after 1970-01-01, by Howard Hinnant's algorithm.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests;
