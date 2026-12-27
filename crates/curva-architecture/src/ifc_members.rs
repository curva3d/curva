//! Columns and beams for the IFC export: each one's section, ends, type, material, load-bearing
//! flag and quantities, read the way the members are built.

use crate::members::{BEAM_TYPE, COLUMN_TYPE, I_FLANGE_M, I_WEB_M, Kind};
use curva_document::opo::{OpoObject, PATH};
use curva_document::quantities::members::own_member_volume_m3;
use curva_document::quantities::members::path_length_units;
use curva_document::{Document, OwnProfile};
use curva_ifc::{Member, MemberKind, Quantities, Section};
use curva_kernel::{Body, Point};
use serde_json::{Map, Value};

/// The column or beam `o`, which is object `id`, as an IFC member; or why it cannot be written.
/// `unit_mm` is the model's unit, in millimetres. A section with no IFC shape of its own is cut
/// from the member's solid across its axis, so its outline is its real one.
pub(crate) fn member_of(
    o: &OpoObject,
    id: u64,
    unit_mm: f64,
    doc: &Document,
) -> Result<Member, String> {
    let (kind, solid_kind) = if o.opo_type == COLUMN_TYPE {
        (MemberKind::Column, Kind::Column)
    } else if o.opo_type == BEAM_TYPE {
        (MemberKind::Beam, Kind::Beam)
    } else {
        return Err("it is not a column or a beam".into());
    };
    let path = o
        .inputs
        .get(PATH)
        .filter(|p| p.len() >= 2)
        .ok_or_else(|| "it has no path".to_owned())?;
    // The ends with their extensions added, so the extrusion, the length and the volume cover the
    // same axis as the built solid does.
    let (first, last, grown) = extended_ends(o, path[0], path[path.len() - 1], unit_mm);
    let grown_path = vec![first, last];
    let own = match o.own_profile {
        None => None,
        Some(profile) => Some(
            doc.own_profile(profile)
                .ok_or_else(|| "its profile is no longer in the document".to_owned())?,
        ),
    };
    let section = section_for(o, solid_kind, own, [first, last], unit_mm)?;
    let length_m = (path_length_units(path) + grown) * (unit_mm / 1000.0);
    let quantities = match own {
        // A profile the designer drew: its own area and volume, as the profile has them.
        Some(profile) => Quantities {
            length_m,
            area_m2: profile.area_mm2() / 1.0e6,
            volume_m3: curva_document::quantities::members::built_volume_m3(doc, id, unit_mm)
                .unwrap_or_else(|| own_member_volume_m3(profile, &grown_path, unit_mm)),
        },
        None => {
            let area_m2 = section_area_mm2(&section) / 1.0e6;
            Quantities {
                length_m,
                area_m2,
                volume_m3: area_m2 * length_m,
            }
        }
    };
    let (name, default_type) = match kind {
        MemberKind::Column => (format!("Column {id}"), "Column"),
        MemberKind::Beam => (format!("Beam {id}"), "Beam"),
    };
    Ok(Member {
        kind,
        name,
        type_name: default_type.into(),
        start: first.map(|c| c * unit_mm),
        end: last.map(|c| c * unit_mm),
        section,
        material: text(&o.values, "material"),
        load_bearing: o.values.get("load_bearing").and_then(Value::as_bool),
        quantities,
    })
}

/// The section of a member: its own profile's outline when it names one, else its library
/// section, from its values when that has an IFC shape of its own, or cut from its solid.
fn section_for(
    o: &OpoObject,
    solid_kind: Kind,
    own: Option<&OwnProfile>,
    points: [Point; 2],
    unit_mm: f64,
) -> Result<Section, String> {
    if let Some(profile) = own {
        return own_section(profile, &o.values, points, unit_mm);
    }
    match section_of(&o.values)? {
        Some(section) => Ok(section),
        None => {
            let bodies = crate::members::solids(solid_kind, points, &o.values, unit_mm)
                .map_err(|e| format!("its solid could not be built: {e}"))?;
            outline_from_bodies(&bodies, points[0], points[1], unit_mm)
                .ok_or_else(|| "its outline could not be cut across its axis".to_owned())
        }
    }
}

/// The outline of a column or beam on its own profile: the profile's solid, with its roll,
/// justification and ends (see [`crate::own_body::solids_with`]), cut across its axis at its
/// middle. The IFC section is then the profile's own outline, holes and all, extruded along the
/// member, as IFC writes an arbitrary profile.
fn own_section(
    profile: &OwnProfile,
    values: &Map<String, Value>,
    points: [Point; 2],
    unit_mm: f64,
) -> Result<Section, String> {
    let bodies = crate::own_body::solids_with(profile, points, unit_mm, values)
        .map_err(|e| format!("its solid could not be built: {e}"))?;
    outline_from_bodies(&bodies, points[0], points[1], unit_mm)
        .ok_or_else(|| "its outline could not be cut across its axis".to_owned())
}

/// The section of a member from its values when it has an IFC shape of its own; `None` for any
/// other profile. Sizes and thicknesses are kept in metres, and the IFC section is in millimetres.
fn section_of(values: &Map<String, Value>) -> Result<Option<Section>, String> {
    let need = |key: &str| {
        values
            .get(key)
            .and_then(Value::as_f64)
            .map(|m| m * 1000.0)
            .ok_or_else(|| format!("its {key} is not set"))
    };
    let need_or = |key: &str, default_m: f64| {
        Ok::<f64, String>(values.get(key).and_then(Value::as_f64).unwrap_or(default_m) * 1000.0)
    };
    let profile = text(values, "profile_kind").unwrap_or_else(|| "rectangle".into());
    let section = match profile.as_str() {
        "rectangle" => Section::Rectangle {
            width: need("width")?,
            depth: need("depth")?,
        },
        "rect_hollow" => Section::RectangleHollow {
            width: need("width")?,
            depth: need("depth")?,
            wall: need("wall_thickness")?,
        },
        "circle" => Section::Circle {
            diameter: need("width")?,
        },
        "circ_hollow" => Section::CircleHollow {
            diameter: need("width")?,
            wall: need("wall_thickness")?,
        },
        "i_section" => Section::IShape {
            width: need("width")?,
            depth: need("depth")?,
            // The command never writes the thicknesses; they fall back to the IfcBeam type defaults.
            web: need_or("web_thickness", I_WEB_M)?,
            flange: need_or("flange_thickness", I_FLANGE_M)?,
        },
        _ => return Ok(None),
    };
    Ok(Some(section))
}

/// The two ends of a member's axis with its `start_extension` and `end_extension` added (metres in
/// the values), and the length the two add, in the model's unit.
fn extended_ends(o: &OpoObject, first: Point, last: Point, unit_mm: f64) -> (Point, Point, f64) {
    let metres = |name: &str| o.values.get(name).and_then(Value::as_f64).unwrap_or(0.0);
    let (start, end) = (
        metres("start_extension") * 1000.0 / unit_mm,
        metres("end_extension") * 1000.0 / unit_mm,
    );
    let d = [last[0] - first[0], last[1] - first[1], last[2] - first[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len <= 0.0 {
        return (first, last, 0.0);
    }
    let u = d.map(|c| c / len);
    let a = [0, 1, 2].map(|i| first[i] - u[i] * start);
    let b = [0, 1, 2].map(|i| last[i] + u[i] * end);
    (a, b, start + end)
}

/// A non-empty text value.
fn text(values: &Map<String, Value>, key: &str) -> Option<String> {
    values
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use crate::ifc::export;
    use crate::members::{BEAM_TYPE, COLUMN_TYPE};
    use curva_document::opo::{OpoObject, PATH};
    use curva_document::{Document, Unit};
    use serde_json::json;

    /// A column 0.3 by 0.2 m, from `bottom` to `top` at (2, 1) in the model's unit.
    fn column(doc: &mut Document, bottom: f64, top: f64) -> u64 {
        let object = OpoObject::new(COLUMN_TYPE)
            .with_input(
                PATH,
                vec![
                    [2.0 * (bottom + 1.0), 1.0, bottom],
                    [2.0 * (bottom + 1.0), 1.0, top],
                ],
            )
            .with_value("profile_kind", json!("rectangle"))
            .with_value("width", json!(0.3))
            .with_value("depth", json!(0.2))
            .with_value("material", json!("Steel"))
            .with_value("load_bearing", json!(true));
        doc.add_opo(object)
    }

    /// The text the export writes, read back, with what it left out.
    fn written(doc: &Document) -> (String, Vec<String>) {
        let file = export(doc, "2026-12-23T00:00:00").expect("the model exports");
        (String::from_utf8(file.bytes).expect("utf-8"), file.left_out)
    }

    /// The metres in one unit of length, as the file declares it. The writer declares millimetres, so a
    /// length is read back in millimetres and scaled to metres here.
    fn declared_length_scale(text: &str) -> f64 {
        if text.contains(".MILLI.,.METRE.") {
            0.001
        } else {
            1.0
        }
    }

    /// The number a quantity holds in the file, read back from its line.
    fn quantity(text: &str, entity: &str, label: &str) -> f64 {
        let line = text
            .lines()
            .find(|l| l.contains(&format!("={entity}('{label}'")))
            .unwrap_or_else(|| panic!("no {entity} {label} in the file"));
        let after = line.split(&format!("('{label}',")).nth(1).unwrap();
        let value = after.split(',').nth(2).unwrap();
        value
            .parse()
            .unwrap_or_else(|_| panic!("not a number: {value}"))
    }

    #[test]
    fn an_i_section_column_with_no_thickness_values_still_exports_with_the_type_defaults() {
        // The command writes only the width and depth of an I section; the thicknesses come from
        // the type default, so the member is still written.
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let id = column(&mut doc, 0.0, 3.0);
        doc.edit_opo(id, |o| {
            o.values.insert("profile_kind".into(), json!("i_section"));
        });
        let (_, left_out) = written(&doc);
        assert!(left_out.is_empty(), "{left_out:?}");
    }

    #[test]
    fn a_column_in_a_metre_model_reads_back_with_its_quantities_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        column(&mut doc, 0.0, 3.0);
        let (text, left_out) = written(&doc);
        assert!(text.contains("=IFCCOLUMN("), "{text}");
        assert!(left_out.is_empty(), "{left_out:?}");
        assert!(
            (quantity(&text, "IFCQUANTITYLENGTH", "Length") * declared_length_scale(&text) - 3.0)
                .abs()
                < 1e-9
        );
        assert!((quantity(&text, "IFCQUANTITYAREA", "CrossSectionArea") - 0.06).abs() < 1e-9);
        assert!((quantity(&text, "IFCQUANTITYVOLUME", "Volume") - 0.18).abs() < 1e-9);
    }

    #[test]
    fn a_column_in_a_millimetre_model_reads_back_the_same_quantities() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Millimetres, false);
        let bottom = 0.0;
        let top = 3000.0;
        let object = OpoObject::new(COLUMN_TYPE)
            .with_input(PATH, vec![[2000.0, 1000.0, bottom], [2000.0, 1000.0, top]])
            .with_value("profile_kind", json!("rectangle"))
            .with_value("width", json!(0.3))
            .with_value("depth", json!(0.2));
        doc.add_opo(object);
        let (text, left_out) = written(&doc);
        assert!(left_out.is_empty(), "{left_out:?}");
        assert!(
            (quantity(&text, "IFCQUANTITYLENGTH", "Length") * declared_length_scale(&text) - 3.0)
                .abs()
                < 1e-9
        );
        assert!((quantity(&text, "IFCQUANTITYVOLUME", "Volume") - 0.18).abs() < 1e-9);
    }

    /// A 3 m column and a 5 m beam, stored in the model's unit, export with those lengths in
    /// metres: in a millimetre model their paths are 3000 and 5000 units, in a metre model 3 and 5.
    #[test]
    fn a_3_m_column_and_a_5_m_beam_export_with_those_lengths_in_mm_and_metres() {
        for (unit, scale) in [(Unit::Millimetres, 1000.0), (Unit::Metres, 1.0)] {
            for (kind, entity, path) in [
                (
                    COLUMN_TYPE,
                    "IFCCOLUMN(",
                    vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0 * scale]],
                ),
                (
                    BEAM_TYPE,
                    "IFCBEAM(",
                    vec![[0.0, 0.0, 0.0], [5.0 * scale, 0.0, 0.0]],
                ),
            ] {
                let mut doc = Document::default();
                doc.set_unit(unit, false);
                doc.add_opo(
                    OpoObject::new(kind)
                        .with_input(PATH, path)
                        .with_value("profile_kind", json!("rectangle"))
                        .with_value("width", json!(0.3))
                        .with_value("depth", json!(0.2))
                        .with_value("material", json!("Steel")),
                );
                let (text, left_out) = written(&doc);
                assert!(text.contains(&format!("={entity}")), "{text}");
                assert!(left_out.is_empty(), "{left_out:?}");
                let length = quantity(&text, "IFCQUANTITYLENGTH", "Length");
                let expected = if kind == COLUMN_TYPE { 3.0 } else { 5.0 };
                assert!(
                    (length * declared_length_scale(&text) - expected).abs() < 1e-9,
                    "unit {unit:?}: {entity} length {length}, expected {expected} m"
                );
            }
        }
    }

    #[test]
    fn a_beam_with_an_i_section_writes_the_real_profile_and_its_area() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let object = OpoObject::new(BEAM_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 3.0], [6.0, 0.0, 3.0]])
            .with_value("profile_kind", json!("i_section"))
            .with_value("width", json!(0.2))
            .with_value("depth", json!(0.3))
            .with_value("web_thickness", json!(0.01))
            .with_value("flange_thickness", json!(0.02));
        doc.add_opo(object);
        let (text, left_out) = written(&doc);
        assert!(text.contains("=IFCBEAM("), "{text}");
        assert!(text.contains("=IFCISHAPEPROFILEDEF("), "{text}");
        assert!(left_out.is_empty(), "{left_out:?}");
        assert!(
            (quantity(&text, "IFCQUANTITYLENGTH", "Length") * declared_length_scale(&text) - 6.0)
                .abs()
                < 1e-9
        );
        // Two flanges of 200 by 20 mm and a web of 10 mm by 260 mm: 0.0106 m2.
        assert!((quantity(&text, "IFCQUANTITYAREA", "CrossSectionArea") - 0.0106).abs() < 1e-9);
    }

    #[test]
    fn an_i_section_column_with_no_thickness_values_still_exports_with_the_type_defaults() {
        // The command writes only the width and depth of an I section; the thicknesses come from
        // the type default, so the member is still written.
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let id = column(&mut doc, 0.0, 3.0);
        doc.edit_opo(id, |o| {
            o.values.insert("profile_kind".into(), json!("i_section"));
        });
        let (_, left_out) = written(&doc);
        assert!(left_out.is_empty(), "{left_out:?}");
    }

    #[test]
    fn a_start_extension_adds_to_the_length_and_the_volume_the_file_writes() {
        // A 3 m column with a 0.3 m start extension: 3.3 m long, 0.3 × 0.2 m² × 3.3 m = 0.198 m³.
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let id = column(&mut doc, 0.0, 3.0);
        doc.edit_opo(id, |o| {
            o.values.insert("start_extension".into(), json!(0.3));
        });
        let (text, left_out) = written(&doc);
        assert!(left_out.is_empty(), "{left_out:?}");
        let scale = declared_length_scale(&text);
        assert!((quantity(&text, "IFCQUANTITYLENGTH", "Length") * scale - 3.3).abs() < 1e-9);
        assert!((quantity(&text, "IFCQUANTITYVOLUME", "Volume") - 0.198).abs() < 1e-9);
    }

    #[test]
    fn a_column_on_its_own_profile_is_written_as_that_outline_and_its_volume() {
        // A 100 mm square profile, 3 000 mm high: 0.01 m2 × 3 m = 0.03 m3. The file writes the
        // outline as an arbitrary closed profile, not as a rectangle.
        for (unit, path) in [
            (Unit::Millimetres, [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]),
            (Unit::Metres, [[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]]),
        ] {
            let mut doc = Document::default();
            doc.set_unit(unit, false);
            let square = curva_document::ProfileCurve::from_points(
                &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
                true,
            )
            .expect("a square");
            let profile = doc
                .add_own_profile("Square", square, Vec::new(), [50.0, 50.0])
                .expect("a name");
            let mut object = OpoObject::new(COLUMN_TYPE).with_input(PATH, path.to_vec());
            object.own_profile = Some(profile);
            doc.add_opo(object);
            let (text, left_out) = written(&doc);
            assert!(left_out.is_empty(), "{left_out:?}");
            assert!(text.contains("=IFCARBITRARYCLOSEDPROFILEDEF("), "{text}");
            assert!(!text.contains("=IFCRECTANGLEPROFILEDEF("), "{text}");
            assert!((quantity(&text, "IFCQUANTITYVOLUME", "Volume") - 0.03).abs() < 1e-9);
        }
    }

    #[test]
    fn an_unknown_profile_is_left_out_with_its_reason_and_the_other_members_are_written() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let bad = doc.add_opo(
            OpoObject::new(COLUMN_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]])
                .with_value("profile_kind", json!("made_up"))
                .with_value("width", json!(0.3))
                .with_value("depth", json!(0.2)),
        );
        column(&mut doc, 0.0, 3.0);
        let (text, left_out) = written(&doc);
        // The file still holds the good column, and no arbitrary profile for the bad one.
        assert_eq!(text.matches("=IFCCOLUMN(").count(), 1, "{text}");
        assert!(!text.contains("=IFCARBITRARYCLOSEDPROFILEDEF("), "{text}");
        // The export report names the member that was left out, and why.
        assert_eq!(left_out.len(), 1, "{left_out:?}");
        assert!(
            left_out[0].starts_with(&format!("member {bad}:")),
            "{left_out:?}"
        );
        assert!(left_out[0].contains("profile_kind"), "{left_out:?}");
        assert!(left_out[0].contains("left out"), "{left_out:?}");
    }

    #[test]
    fn a_column_is_written_with_its_storey_when_it_has_no_level() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        column(&mut doc, 0.0, 3.0);
        let (text, _) = written(&doc);
        assert!(
            text.contains("=IFCRELCONTAINEDINSPATIALSTRUCTURE("),
            "{text}"
        );
    }
}

/// The outline of a member from its own solids, cut across its axis at the middle: the outer loop
/// and the holes, in millimetres, in the member's frame (across its reference direction, and
/// its depth). `None` when the cut gives no loop.
pub(crate) fn outline_from_bodies(
    bodies: &[Body],
    start: Point,
    end: Point,
    unit_mm: f64,
) -> Option<Section> {
    let axis = normalise(sub(end, start))?;
    let mid = std::array::from_fn(|i| (start[i] + end[i]) / 2.0);
    let loops: Vec<Vec<Point>> = bodies
        .iter()
        .flat_map(|b| b.section(mid, axis).unwrap_or_default())
        .filter_map(|c| c.sample().ok())
        .collect();
    loops_outline(&loops, start, axis, unit_mm)
}

/// The loops in the member's frame: x along its reference direction, y its depth. The largest
/// loop is the outer one; the others are holes.
fn loops_outline(
    loops: &[Vec<Point>],
    origin: Point,
    axis: Point,
    unit_mm: f64,
) -> Option<Section> {
    let x = reference(axis);
    let y = cross(axis, x);
    let mut flat: Vec<Vec<[f64; 2]>> = loops
        .iter()
        .filter(|l| l.len() >= 3)
        .map(|l| {
            let mut ring: Vec<[f64; 2]> = l
                .iter()
                .map(|p| {
                    let d = sub(*p, origin);
                    [dot(d, x) * unit_mm, dot(d, y) * unit_mm]
                })
                .collect();
            if ring.len() > 3 && ring.first() == ring.last() {
                ring.pop();
            }
            drop_straight(&ring)
        })
        .collect();
    flat.sort_by(|a, b| shoelace(b).abs().total_cmp(&shoelace(a).abs()));
    if flat.is_empty() {
        return None;
    }
    let outer = flat.remove(0);
    Some(Section::Outline { outer, holes: flat })
}

/// The ring without the points that lie straight between their neighbours, so sampled edges keep
/// only their corners. A point that turns, or that doubles back, stays.
fn drop_straight(ring: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = ring.len();
    (0..n)
        .filter(|&i| {
            let (prev, p, next) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (ax, ay) = (p[0] - prev[0], p[1] - prev[1]);
            let (bx, by) = (next[0] - p[0], next[1] - p[1]);
            let scale = ax.hypot(ay) * bx.hypot(by);
            let straight = scale == 0.0 || (ax * by - ay * bx).abs() <= 1e-9 * scale;
            !(straight && ax * bx + ay * by >= 0.0)
        })
        .map(|i| ring[i])
        .collect()
}

/// The signed area of a closed ring of points, in the ring's units squared.
fn shoelace(ring: &[[f64; 2]]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// The area of a section in square millimetres, for every kind of section: a closed outline less
/// its holes, or the area of the rectangle, circle or I section it is.
pub(crate) fn section_area_mm2(section: &Section) -> f64 {
    use std::f64::consts::FRAC_PI_4;
    match section {
        Section::Outline { outer, holes } => {
            shoelace(outer).abs() - holes.iter().map(|h| shoelace(h).abs()).sum::<f64>()
        }
        Section::Rectangle { width, depth } => width * depth,
        Section::RectangleHollow { width, depth, wall } => {
            width * depth - (width - 2.0 * wall).max(0.0) * (depth - 2.0 * wall).max(0.0)
        }
        Section::Circle { diameter } => FRAC_PI_4 * diameter * diameter,
        Section::CircleHollow { diameter, wall } => {
            FRAC_PI_4 * (diameter * diameter - (diameter - 2.0 * wall).max(0.0).powi(2))
        }
        Section::IShape {
            width,
            depth,
            web,
            flange,
        } => 2.0 * width * flange + (depth - 2.0 * flange).max(0.0) * web,
    }
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalise(v: Point) -> Option<Point> {
    let len = dot(v, v).sqrt();
    (len > 0.0).then(|| v.map(|c| c / len))
}

/// A horizontal direction perpendicular to `axis`, as the IFC placement takes it: x for a vertical
/// member, and across the horizontal otherwise.
fn reference(axis: Point) -> Point {
    if axis[2].abs() > 0.999 {
        return [1.0, 0.0, 0.0];
    }
    let len = (axis[0] * axis[0] + axis[1] * axis[1]).sqrt();
    [axis[1] / len, -axis[0] / len, 0.0]
}

#[cfg(test)]
mod outline_tests {
    use super::*;
    use curva_kernel::Curve;

    /// An L of 200 by 200 mm with a 150 by 150 mm notch out of one corner, as millimetres: its
    /// area is 17 500 mm2.
    fn l_points() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [200.0, 0.0, 0.0],
            [200.0, 50.0, 0.0],
            [50.0, 50.0, 0.0],
            [50.0, 200.0, 0.0],
            [0.0, 200.0, 0.0],
        ]
    }

    #[test]
    fn an_l_profile_cut_across_its_axis_has_its_known_area() {
        let curve = Curve::polyline(l_points(), true).unwrap();
        let body = Body::extruded(&[curve], [0.0, 0.0, 1.0], 3000.0, true).unwrap();
        let section =
            outline_from_bodies(&[body], [0.0; 3], [0.0, 0.0, 3000.0], 1.0).expect("an outline");
        let area = section_area_mm2(&section) / 1.0e6;
        assert!((area - 0.0175).abs() < 1e-9, "got {area}");
        let Section::Outline { outer, holes } = section else {
            panic!("an outline");
        };
        assert_eq!(outer.len(), 6, "the L has six corners");
        assert!(holes.is_empty());
    }

    #[test]
    fn a_section_with_no_loop_gives_no_outline() {
        assert!(outline_from_bodies(&[], [0.0; 3], [0.0, 0.0, 3000.0], 1.0).is_none());
    }
}
