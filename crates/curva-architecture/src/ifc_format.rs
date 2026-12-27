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
    let mut simplified = found.simplified.clone();
    let made = crate::ifc_objects::build(doc, &found.imported, &mut simplified);
    let as_objects: std::collections::BTreeSet<usize> = made.iter().map(|(i, _)| *i).collect();
    for (i, id) in made {
        label(doc, id, &found.imported[i]);
    }
    let mut uncut = 0;
    for (i, item) in found.imported.iter().enumerate() {
        if as_objects.contains(&i) {
            continue;
        }
        let layer = doc.layer_at_path(&format!("IFC::{}", item.class));
        let mut ids = Vec::new();
        for prism in &item.prisms {
            let (body, cut_short) = prism_body(prism)?;
            if cut_short {
                uncut += 1;
            }
            ids.push(doc.add_shape_on(Shape::Body(body), Some(layer)));
        }
        if !item.faces.is_empty() {
            let mesh = crate::ifc_faces::mesh_of(&item.faces)?;
            ids.push(doc.add_shape_on(Shape::Mesh(mesh), Some(layer)));
        }
        for id in ids {
            label(doc, id, item);
        }
    }
    let left: u32 = found.left_out.values().sum();
    let named: u32 = simplified.values().sum();
    let summary = format!(
        "{} objects in, {} left out ({}), {} in no storey, {} solids drawn with a named simplification ({}), {} solids came in without an opening cut",
        found.imported.len(),
        left,
        top_reasons(&found.left_out),
        found.without_storey,
        named,
        top_reasons(&simplified),
        uncut
    );
    Ok(Done {
        key: "done.import",
        args: vec![shown.to_owned(), summary],
    })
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
mod tests {
    use super::*;
    use crate::doors::DOOR_TYPE;
    use crate::walls::WALL_TYPE;
    use curva_document::Unit;
    use curva_document::opo::{Host, OpoObject, PATH};
    use ifc_lite_core::EntityScanner;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn a_wall_cut_above_its_middle_keeps_the_lower_half_of_its_volume() {
        let corners = [
            [-1000.0, -115.0],
            [1000.0, -115.0],
            [1000.0, 115.0],
            [-1000.0, 115.0],
        ];
        let prism = curva_ifc::import::Prism {
            outer: curva_ifc::import::Outline::Polygon(
                corners.iter().map(|p| [p[0], p[1], 0.0]).collect(),
            ),
            holes: Vec::new(),
            direction: [0.0, 0.0, 1.0],
            depth: 2700.0,
            simplified: None,
            cuts: Vec::new(),
            clips: vec![curva_ifc::import::Clip {
                origin: [0.0, 0.0, 1350.0],
                normal: [0.0, 0.0, 1.0],
                remove: true,
                boundary: None,
            }],
        };
        let volume = prism_body(&prism).unwrap().0.volume().unwrap();
        let expected = 2000.0 * 230.0 * 1350.0;
        assert!((volume - expected).abs() < 1e-6 * expected, "{volume}");
    }

    #[test]
    fn a_bounded_clip_over_a_larger_bound_cuts_the_same_as_a_plane() {
        let corners = [
            [-1000.0, -115.0],
            [1000.0, -115.0],
            [1000.0, 115.0],
            [-1000.0, 115.0],
        ];
        let bound = vec![
            [-3000.0, -3000.0, 1350.0],
            [3000.0, -3000.0, 1350.0],
            [3000.0, 3000.0, 1350.0],
            [-3000.0, 3000.0, 1350.0],
        ];
        let prism = curva_ifc::import::Prism {
            outer: curva_ifc::import::Outline::Polygon(
                corners.iter().map(|p| [p[0], p[1], 0.0]).collect(),
            ),
            holes: Vec::new(),
            direction: [0.0, 0.0, 1.0],
            depth: 2700.0,
            simplified: None,
            cuts: Vec::new(),
            clips: vec![curva_ifc::import::Clip {
                origin: [0.0, 0.0, 1350.0],
                normal: [0.0, 0.0, 1.0],
                remove: true,
                boundary: Some(bound),
            }],
        };
        let volume = prism_body(&prism).unwrap().0.volume().unwrap();
        let expected = 2000.0 * 230.0 * 1350.0;
        assert!(volume > 0.0);
        assert!((volume - expected).abs() < 1e-6 * expected, "{volume}");
    }

    #[test]
    fn the_time_stamp_is_iso_8601_in_utc() {
        assert_eq!(iso_utc(UNIX_EPOCH), "1970-01-01T00:00:00");
        let leap_day = UNIX_EPOCH + Duration::from_secs(951_782_400);
        assert_eq!(iso_utc(leap_day), "2000-02-29T00:00:00");
        let later = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(iso_utc(later), "2023-11-14T22:13:20");
    }

    #[test]
    fn the_summary_names_the_first_five_things_left_out() {
        assert_eq!(
            summary(&[]),
            "walls, slabs, doors, windows and solids written, nothing left out"
        );
        let few = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(
            summary(&few),
            "walls, slabs, doors, windows and solids written; left out 2: a; b"
        );
        let many: Vec<String> = (1..=7).map(|i| format!("thing {i}")).collect();
        assert_eq!(
            summary(&many),
            "walls, slabs, doors, windows and solids written; left out 7: thing 1; thing 2; thing 3; thing 4; \
             thing 5; and 2 more"
        );
    }

    #[test]
    fn a_wall_and_its_door_export_and_read_back() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        let path = std::env::temp_dir().join(format!("curva-ifc-{}.ifc", std::process::id()));
        let done = export(&doc, None, &path, "house.ifc").expect("exports");
        assert_eq!(done.key, "done.export_ifc");
        assert_eq!(done.args[0], "house.ifc");
        let text = std::fs::read_to_string(&path).expect("the file was written");
        let _ = std::fs::remove_file(&path);
        // IFClite reads the file back: each entity's type, as its scanner finds it.
        let mut kinds = Vec::new();
        let mut scanner = EntityScanner::new(&text);
        while let Some((_, kind, _, _)) = scanner.next_entity() {
            kinds.push(kind);
        }
        for kind in ["IFCWALL", "IFCOPENINGELEMENT", "IFCDOOR"] {
            assert_eq!(
                kinds.iter().filter(|k| **k == kind).count(),
                1,
                "{kind} in {kinds:?}"
            );
        }
    }

    #[test]
    fn a_model_in_metres_exports_its_walls_at_their_real_size() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]),
        );
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1.0)));
        let exported = ifc::export(&doc, "2026-12-14T00:00:00").expect("exports");
        assert!(exported.left_out.is_empty(), "{:?}", exported.left_out);
        let text = String::from_utf8(exported.bytes).expect("text");
        assert!(text.contains("IFCWALL("), "the wall is there");
        assert!(text.contains("5000."), "5 m is written as 5000 mm: {text}");
        assert!(text.contains("IFCDOOR("), "the door is there");
    }

    #[test]
    fn selecting_objects_is_refused_and_writes_nothing() {
        let doc = Document::default();
        let path = std::env::temp_dir().join(format!("curva-ifc-sel-{}.ifc", std::process::id()));
        assert!(export(&doc, Some(&[1_u64][..]), &path, "house.ifc").is_err());
        assert!(!path.exists());
    }

    /// A house Curva exports comes back with the same walls, doors and windows, each a closed body
    /// with its outside facing out (a positive volume), in the place and size it was drawn.
    #[test]
    fn a_house_exported_by_curva_reads_back_with_its_walls_doors_and_windows() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Millimetres, false);
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        doc.add_opo(OpoObject::new(crate::windows::WINDOW_TYPE).hosted(Host::new(wall, 3000.0)));
        doc.refresh_history();
        let exported = ifc::export(&doc, "2026-12-27T00:00:00").expect("exports");
        let path = std::env::temp_dir().join(format!("curva-ifc-house-{}.ifc", std::process::id()));
        std::fs::write(&path, &exported.bytes).expect("written");
        let mut back = Document::default();
        back.set_unit(Unit::Millimetres, false);
        let done = import(&mut back, &path, "house.ifc");
        let _ = std::fs::remove_file(&path);
        assert!(done.is_ok(), "{done:?}");
        let mut count = std::collections::BTreeMap::<String, usize>::new();
        for object in &back.state().objects {
            let class = object
                .user_text
                .get("IFC class")
                .cloned()
                .unwrap_or_default();
            *count.entry(class.clone()).or_default() += 1;
            let volume = match &object.shape {
                Shape::Mesh(mesh) => mesh.volume(),
                Shape::Body(body) => body.volume().ok(),
                _ => None,
            };
            if let Some(volume) = volume {
                assert!(volume > 0.0, "{class}: its faces point out ({volume})");
                if class == "IFCWALL" {
                    // The box less the door (900 x 230 x 2100) and the window (1200 x 230 x 1350),
                    // which the import cuts out of it.
                    let cut = 900.0 * 230.0 * 2100.0 + 1200.0 * 230.0 * 1350.0;
                    assert!(
                        (volume - (5000.0 * 230.0 * 3000.0 - cut)).abs() < 1.0,
                        "{volume}"
                    );
                }
            }
        }
        for class in ["IFCWALL", "IFCDOOR", "IFCWINDOW"] {
            assert_eq!(count.get(class), Some(&1), "{class} in {count:?}");
        }
        // The wall is a Curva wall and its door and window are hosted in it, at the distances drawn.
        let hosted: Vec<(String, f64)> = back
            .state()
            .objects
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Opo(o) => o.host.as_ref().map(|h| (o.opo_type.clone(), h.distance)),
                _ => None,
            })
            .collect();
        for (kind, expected) in [(DOOR_TYPE, 1000.0), (crate::windows::WINDOW_TYPE, 3000.0)] {
            let at: Vec<f64> = hosted
                .iter()
                .filter(|(t, _)| t.as_str() == kind)
                .map(|(_, d)| *d)
                .collect();
            assert_eq!(at.len(), 1, "{kind} hosted in {hosted:?}");
            assert!((at[0] - expected).abs() < 1.0, "{kind} at {}", at[0]);
        }
    }

    /// Four separate walls, each with its door or window, come back as four Curva walls with each
    /// opening hosted in one, and no wall as a solid. The walls do not touch, so each is a plain box.
    #[test]
    fn four_walls_with_their_doors_and_windows_come_back_as_curva_walls() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Millimetres, false);
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let walls: Vec<u64> = (0..4)
            .map(|i| {
                let y = 3000.0 * i as f64;
                doc.add_opo(
                    OpoObject::new(WALL_TYPE)
                        .with_input(PATH, vec![[0.0, y, 0.0], [5000.0, y, 0.0]]),
                )
            })
            .collect();
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(walls[0], 1000.0)));
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(walls[1], 1000.0)));
        doc.add_opo(
            OpoObject::new(crate::windows::WINDOW_TYPE).hosted(Host::new(walls[2], 3000.0)),
        );
        doc.add_opo(
            OpoObject::new(crate::windows::WINDOW_TYPE).hosted(Host::new(walls[3], 3000.0)),
        );
        doc.refresh_history();
        let exported = ifc::export(&doc, "2026-12-27T00:00:00").expect("exports");
        let path = std::env::temp_dir().join(format!("curva-ifc-four-{}.ifc", std::process::id()));
        std::fs::write(&path, &exported.bytes).expect("written");
        let mut back = Document::default();
        back.set_unit(Unit::Millimetres, false);
        let done = import(&mut back, &path, "four.ifc");
        let _ = std::fs::remove_file(&path);
        assert!(done.is_ok(), "{done:?}");
        let objects = &back.state().objects;
        let walls_in: Vec<_> = objects
            .iter()
            .filter(|o| o.user_text.get("IFC class").map(String::as_str) == Some("IFCWALL"))
            .collect();
        assert_eq!(walls_in.len(), 4, "{walls_in:?}");
        assert!(
            walls_in
                .iter()
                .all(|o| matches!(&o.shape, Shape::Opo(w) if w.opo_type == WALL_TYPE)),
            "every wall is a Curva wall, none a solid"
        );
        let hosted = objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(h) if h.host.is_some()))
            .count();
        assert_eq!(hosted, 4, "two doors and two windows, each hosted");
    }

    /// A file that is not UTF-8 (here an e with acute as Latin-1, byte 0xE9) still comes in, with
    /// its text read as Latin-1 rather than failing.
    #[test]
    fn a_file_that_is_not_utf8_is_read_as_latin_1() {
        let text = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition'),'2;1');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n#1=IFCPROJECT('g',$,'Caf\u{e9}',$,$,$,$,$,$);\nENDSEC;\nEND-ISO-10303-21;\n";
        let mut bytes = text.as_bytes().to_vec();
        let at = bytes
            .iter()
            .position(|&b| b == 0xC3)
            .expect("the e with acute in UTF-8");
        bytes.splice(at..at + 2, [0xE9]);
        assert!(
            std::str::from_utf8(&bytes).is_err(),
            "the test file is not UTF-8"
        );
        assert_eq!(decode(bytes), text);
    }

    /// A 2000 by 230 wall of height 2700, centred on the origin (so its ends are at x = ±1000), as
    /// the file gives it, with `body` as the items of its body representation and `extra` entities
    /// appended to the data section.
    fn wall_file(body: &str, extra: &str) -> String {
        format!(
            "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n\
#2=IFCCARTESIANPOINT((0.,0.,0.));\n\
#3=IFCAXIS2PLACEMENT3D(#2,$,$);\n\
#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);\n\
#5=IFCDIRECTION((0.,0.,1.));\n\
#6=IFCEXTRUDEDAREASOLID(#4,#3,#5,2700.);\n\
#7=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',({body}));\n\
#8=IFCPRODUCTDEFINITIONSHAPE($,$,(#7));\n\
#9=IFCLOCALPLACEMENT($,#3);\n\
#10=IFCWALL('2wall',$,'Wall A',$,$,#9,#8,$);\n\
#11=IFCBUILDINGSTOREY('s',$,'Level 1',$,$,$,$,$,.ELEMENT.,0.);\n\
#12=IFCRELCONTAINEDINSPATIALSTRUCTURE('r',$,$,$,#11,(#10));\n\
{extra}ENDSEC;\nEND-ISO-10303-21;\n"
        )
    }

    /// An opening `w` wide and `h` high from `x0` and `z0`, through the whole thickness of the wall:
    /// its own placement runs along the wall's y, and its rectangle is drawn from its corner. Its
    /// entities start at `n`, and it is void of wall #10.
    fn opening_entities(n: u32, x0: f64, z0: f64, w: f64, h: f64) -> String {
        format!(
            "#{a}=IFCCARTESIANPOINT(({x0}.,200.,{z0}.));\n\
#{b}=IFCAXIS2PLACEMENT3D(#{a},#{d},#{e});\n\
#{d}=IFCDIRECTION((0.,-1.,0.));\n\
#{e}=IFCDIRECTION((1.,0.,0.));\n\
#{c}=IFCLOCALPLACEMENT(#9,#{b});\n\
#{f}=IFCCARTESIANPOINT(({hw}.,{hh}.));\n\
#{g}=IFCAXIS2PLACEMENT2D(#{f},$);\n\
#{p}=IFCRECTANGLEPROFILEDEF(.AREA.,$,#{g},{w}.,{h}.);\n\
#{x}=IFCEXTRUDEDAREASOLID(#{p},#3,#5,400.);\n\
#{r}=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#{x}));\n\
#{s}=IFCPRODUCTDEFINITIONSHAPE($,$,(#{r}));\n\
#{o}=IFCOPENINGELEMENT('o{n}',$,'Opening',$,$,#{c},#{s},$);\n\
#{v}=IFCRELVOIDSELEMENT('v{n}',$,$,$,#10,#{o});\n",
            a = n,
            b = n + 1,
            d = n + 2,
            e = n + 3,
            c = n + 4,
            f = n + 5,
            g = n + 6,
            p = n + 7,
            x = n + 8,
            r = n + 9,
            s = n + 10,
            o = n + 11,
            v = n + 12,
            hw = w / 2.0,
            hh = h / 2.0,
        )
    }

    /// Reads a file with its wall, and returns each wall body's volume, whether it closes in a
    /// solid, and its face, edge and corner counts.
    fn walls_read(name: &str, text: &str) -> Vec<(f64, bool, [usize; 3])> {
        let path =
            std::env::temp_dir().join(format!("curva-ifc-{name}-{}.ifc", std::process::id()));
        std::fs::write(&path, text).expect("written");
        let mut doc = Document::default();
        doc.set_unit(Unit::Millimetres, false);
        let done = import(&mut doc, &path, "wall.ifc");
        let _ = std::fs::remove_file(&path);
        assert!(done.is_ok(), "{done:?}");
        doc.state()
            .objects
            .iter()
            .filter(|o| o.user_text.get("IFC class").map(String::as_str) == Some("IFCWALL"))
            .filter_map(|o| match &o.shape {
                Shape::Body(b) => Some((
                    b.volume().expect("a volume"),
                    b.is_solid(),
                    b.counts().expect("counts"),
                )),
                _ => None,
            })
            .collect()
    }

    const WALL_VOLUME: f64 = 2000.0 * 230.0 * 2700.0;

    #[test]
    fn a_door_lined_up_with_the_wall_end_is_cut_cleanly_out_of_its_full_volume() {
        // A 900 by 2100 opening from the wall's end (x = -1000) through its thickness.
        let extra = opening_entities(30, -1000.0, 0.0, 900.0, 2100.0);
        let bodies = walls_read("door-end", &wall_file("#6", &extra));
        assert_eq!(bodies.len(), 1, "{bodies:?}");
        let (volume, solid, _) = bodies[0];
        assert!(solid, "the wall closes in a solid");
        assert!(
            (volume - (WALL_VOLUME - 900.0 * 230.0 * 2100.0)).abs() < 1.0,
            "{volume}"
        );
    }

    #[test]
    fn a_hole_not_touching_the_wall_leaves_it_whole() {
        // An opening from x = 1500 to 2400, beyond the wall's end at x = 1000.
        let extra = opening_entities(30, 1500.0, 0.0, 900.0, 2100.0);
        let bodies = walls_read("hole-away", &wall_file("#6", &extra));
        assert_eq!(bodies.len(), 1, "{bodies:?}");
        let (volume, solid, counts) = bodies[0];
        assert!(solid);
        assert!((volume - WALL_VOLUME).abs() < 1.0, "{volume}");
        assert_eq!(counts[0], 6, "a box still has six faces: {counts:?}");
    }

    #[test]
    fn a_hole_all_the_way_through_leaves_two_pieces_with_the_rest_of_the_volume() {
        // A 400 wide opening from the floor to above the top, through the whole thickness: the wall
        // falls into two pieces, each a closed solid of 12 faces in all.
        let extra = opening_entities(30, -200.0, -100.0, 400.0, 2900.0);
        let bodies = walls_read("through", &wall_file("#6", &extra));
        assert_eq!(bodies.len(), 1, "{bodies:?}");
        let (volume, solid, counts) = bodies[0];
        assert!(solid, "the pieces close in solids");
        assert!(
            (volume - (WALL_VOLUME - 400.0 * 230.0 * 2700.0)).abs() < 1.0,
            "{volume}"
        );
        assert_eq!(counts[0], 12, "two boxes of six faces: {counts:?}");
    }

    #[test]
    fn a_half_space_at_2000_keeps_the_side_its_normal_points_to_when_agreement_is_true() {
        // The plane at z = 2000 with normal +z: agreement TRUE keeps the side the normal points to,
        // so the wall above 2000 remains (2000 x 230 x 700).
        let extra = "#60=IFCCARTESIANPOINT((0.,0.,2000.));\n\
#61=IFCAXIS2PLACEMENT3D(#60,#5,$);\n\
#62=IFCPLANE(#61);\n\
#63=IFCHALFSPACESOLID(#62,.T.);\n\
#64=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#63);\n";
        let bodies = walls_read("half-true", &wall_file("#64", extra));
        assert_eq!(bodies.len(), 1, "{bodies:?}");
        let (volume, solid, _) = bodies[0];
        assert!(solid);
        assert!((volume - 2000.0 * 230.0 * 700.0).abs() < 1.0, "{volume}");
    }

    #[test]
    fn a_half_space_at_2000_keeps_the_side_its_normal_points_away_from_when_agreement_is_false() {
        // The same plane with agreement FALSE: the wall below 2000 remains (2000 x 230 x 2000).
        let extra = "#60=IFCCARTESIANPOINT((0.,0.,2000.));\n\
#61=IFCAXIS2PLACEMENT3D(#60,#5,$);\n\
#62=IFCPLANE(#61);\n\
#63=IFCHALFSPACESOLID(#62,.F.);\n\
#64=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#63);\n";
        let bodies = walls_read("half-false", &wall_file("#64", extra));
        assert_eq!(bodies.len(), 1, "{bodies:?}");
        let (volume, solid, _) = bodies[0];
        assert!(solid);
        assert!((volume - 2000.0 * 230.0 * 2000.0).abs() < 1.0, "{volume}");
    }

    #[test]
    fn a_sloped_half_space_cuts_a_gable_end_by_its_own_volume_both_ways() {
        // The plane z = 1000 + 0.5 x (normal -0.5, 0, 1) through the 2000 long wall, so the cross
        // section (x and z) above it is 3 400 000 mm² and below it 2 000 000 mm²; times the 230
        // thickness that is 782 000 000 above and 460 000 000 below, which add to the box.
        let plane = "#60=IFCCARTESIANPOINT((0.,0.,1000.));\n\
#61=IFCDIRECTION((-1.,0.,2.));\n\
#62=IFCAXIS2PLACEMENT3D(#60,#61,$);\n\
#63=IFCPLANE(#62);\n";
        for (agreement, expected) in [(".T.", 782_000_000.0), (".F.", 460_000_000.0)] {
            let extra = format!(
                "{plane}#64=IFCHALFSPACESOLID(#63,{agreement});\n\
#65=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#64);\n"
            );
            let bodies = walls_read("gable", &wall_file("#65", &extra));
            assert_eq!(bodies.len(), 1, "{agreement}: {bodies:?}");
            let (volume, solid, _) = bodies[0];
            assert!(solid, "{agreement}: the piece closes in a solid");
            assert!(
                (volume - expected).abs() < 1.0,
                "{agreement}: {volume} is not {expected}"
            );
        }
    }
}
