//! Columns and beams (spec `docs/specs/columns-and-beams.md`, step 1): OPO's `IfcColumn` and
//! `IfcBeam` class templates, the `linear` archetype, a profile swept along a path of two 3D
//! points. Built into Curva as the wall and the slab are; Curva does not change OPO.
//!
//! The path is the member's axis: a beam runs from its first point to its second, a column
//! stands on its first point and reaches up to its second. Lengths in the values are metres in
//! OPO, as elsewhere; here they come in the model's unit and are converted.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, built_in, cached, failed};
use curva_kernel::{Body, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};

/// The type key of the built-in beam.
pub const BEAM_TYPE: &str = "IfcBeam";
/// The type key of the built-in column.
pub const COLUMN_TYPE: &str = "IfcColumn";

/// The name of the input that holds the member's path.
pub const PATH: &str = "path";

/// The OPO library's beam (class template `IfcBeam`, CC0-1.0).
const BEAM_OBJECT: &[u8] = include_bytes!("../assets/IfcBeam/object.ifcx");
/// The OPO library's column (class template `IfcColumn`, CC0-1.0).
const COLUMN_OBJECT: &[u8] = include_bytes!("../assets/IfcColumn/object.ifcx");

/// Which of the two members.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A column, standing on its first point.
    Column,
    /// A beam, from its first point to its second.
    Beam,
}

impl Kind {
    /// The type key of this member's OPO object.
    #[must_use]
    pub fn type_key(self) -> &'static str {
        match self {
            Kind::Column => COLUMN_TYPE,
            Kind::Beam => BEAM_TYPE,
        }
    }
}

/// A member's section and placement, as its command's options set them. Sizes are in
/// millimetres; `justification` is OPO's pair (horizontal, vertical) and `roll` in degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// OPO's profile name: `rectangle`, `circle`, `i_section`, `rect_hollow` or `circ_hollow`.
    pub profile: &'static str,
    /// Width, or diameter for a circle, in millimetres.
    pub width: f64,
    /// Depth in millimetres (ignored for a circle).
    pub depth: f64,
    /// Horizontal justification: `left`, `centre` or `right`.
    pub justification_h: &'static str,
    /// Vertical justification: `top`, `centre` or `bottom`.
    pub justification_v: &'static str,
    /// Rotation about the member's axis, in degrees.
    pub roll: f64,
    /// Whether the member is load bearing. OPO's default is yes.
    pub load_bearing: bool,
    /// The values taken from its style and named size; see [`taken_from_style`].
    pub taken: Map<String, Value>,
}

impl Section {
    /// The values OPO takes for this section.
    #[must_use]
    pub fn values(&self) -> Map<String, Value> {
        let mut values = Map::new();
        values.insert("profile_kind".into(), json!(self.profile));
        values.insert("width".into(), json!(self.width / MM));
        values.insert("depth".into(), json!(self.depth / MM));
        values.insert("justification_h".into(), json!(self.justification_h));
        values.insert("justification_v".into(), json!(self.justification_v));
        values.insert("roll".into(), json!(self.roll));
        if !self.load_bearing {
            values.insert("load_bearing".into(), json!(false));
        }
        for (key, value) in &self.taken {
            values.insert(key.clone(), value.clone());
        }
        values
    }
}

/// The keys a member takes from its style: the style's profile and material, and the sizes' own
/// thicknesses. Its own height, side and mount are never taken from a style.
const TAKEN_FROM_STYLE: [&str; 5] = [
    "profile_kind",
    "material",
    "web_thickness",
    "flange_thickness",
    "wall_thickness",
];

/// The values a member takes from its style and the named size it takes (`None` for `Other`): the
/// keys of [`TAKEN_FROM_STYLE`] from the style, then from the size, which wins.
#[must_use]
pub fn taken_from_style(
    style: &curva_document::ObjectStyle,
    size: Option<&curva_document::ObjectSize>,
) -> Map<String, Value> {
    let mut taken = Map::new();
    let from = style
        .values
        .iter()
        .chain(size.into_iter().flat_map(|s| s.values.iter()));
    for (key, value) in from {
        if TAKEN_FROM_STYLE.contains(&key.as_str()) {
            taken.insert(key.clone(), value.clone());
        }
    }
    taken
}

/// The built-in beam type, loaded once.
pub(crate) fn beam_type() -> Result<&'static (Library, Object), WallError> {
    static BEAM: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&BEAM, || built_in(BEAM_TYPE, BEAM_OBJECT))
}

/// The built-in column type, loaded once.
pub(crate) fn column_type() -> Result<&'static (Library, Object), WallError> {
    static COLUMN: std::sync::OnceLock<(Library, Object)> = std::sync::OnceLock::new();
    cached(&COLUMN, || built_in(COLUMN_TYPE, COLUMN_OBJECT))
}

/// A member's path as OPO takes it: its two points in metres, in the model's unit converted.
fn path(points: [Point; 2], unit: f64) -> Value {
    let metres = |v: f64| v * unit / MM;
    Value::Array(
        points
            .iter()
            .map(|p| json!([metres(p[0]), metres(p[1]), metres(p[2])]))
            .collect(),
    )
}

/// OPO's evaluation of a member along `points` with its own `values`.
fn evaluate(
    kind: Kind,
    points: [Point; 2],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, object) = match kind {
        Kind::Column => column_type()?,
        Kind::Beam => beam_type()?,
    };
    let mut inputs = Map::new();
    inputs.insert(PATH.to_owned(), path(points, unit));
    object
        .evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// The solids of a member along `points`, in the model's unit, where they stand. `values` are
/// the member's own settings (its profile, sizes, justification, roll and extensions) and `unit`
/// the model's unit in millimetres.
///
/// # Errors
///
/// When the path is not one OPO accepts (two distinct points), or a solid cannot be made.
pub fn solids(
    kind: Kind,
    points: [Point; 2],
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let evaluated = evaluate(kind, points, values, unit)?;
    // OPO's solids come in millimetres, in the model's frame: scale them to the model's unit.
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, 0.0, 1.0];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        let body = convert::body(&part.body, &mut report).map_err(failed)?;
        if let Some(body) = body {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// Rebuilds each column or beam of `ids`, adding its copy to `out`, or its id and the reason to
/// `failed`.
pub(crate) fn rebuild_each(
    doc: &curva_document::Document,
    ids: &[u64],
    unit: f64,
    out: &mut Vec<curva_document::opo::Rebuilt>,
    failed: &mut Vec<(Vec<u64>, String)>,
) {
    for &id in ids {
        let made = doc.opo_object(id).map(|object| rebuild(id, object, unit));
        match made {
            Some(Ok(made)) => out.push(made),
            Some(Err(error)) => failed.push((vec![id], error.to_string())),
            None => {}
        }
    }
}

/// A column's or beam's copy, as the document keeps it.
fn rebuild(
    id: u64,
    object: &curva_document::opo::OpoObject,
    unit: f64,
) -> Result<curva_document::opo::Rebuilt, WallError> {
    let kind = if object.opo_type == COLUMN_TYPE {
        Kind::Column
    } else {
        Kind::Beam
    };
    let path = object
        .inputs
        .get(PATH)
        .filter(|path| path.len() == 2)
        .ok_or_else(|| WallError(format!("member {id} has no path")))?;
    let shapes = solids(kind, [path[0], path[1]], &object.values, unit)?
        .into_iter()
        .map(curva_document::Shape::Body)
        .collect();
    Ok(curva_document::opo::Rebuilt {
        object: id,
        key: format!("member {id}"),
        shapes: Some(shapes),
        placement: Some(curva_document::blocks::PLACED_AS_IS),
        opo_type: None,
        plan: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Shape;

    fn measured(solids: &[Body]) -> (f64, [f64; 3], [f64; 3]) {
        let volume: f64 = solids.iter().map(|b| b.volume().expect("a solid")).sum();
        let bounds: Vec<_> = solids
            .iter()
            .filter_map(|b| Shape::Body(b.clone()).bounds())
            .collect();
        let mut low = [f64::MAX; 3];
        let mut high = [f64::MIN; 3];
        for (l, h) in &bounds {
            for i in 0..3 {
                low[i] = low[i].min(l[i]);
                high[i] = high[i].max(h[i]);
            }
        }
        (volume, low, high)
    }

    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn a_default_column_is_300_square_and_3_m_high_on_its_base() {
        let mut values = Map::new();
        values.insert("width".into(), json!(0.3));
        values.insert("depth".into(), json!(0.3));
        let solids = solids(
            Kind::Column,
            [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]],
            &values,
            1.0,
        )
        .expect("builds");
        let (volume, low, high) = measured(&solids);
        assert!(near(volume, 300.0 * 300.0 * 3000.0, 1e3), "{volume}");
        assert!(
            near(low[2], 0.0, 1e-3) && near(high[2], 3000.0, 1e-3),
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn a_beam_runs_from_its_first_point_to_its_second() {
        let mut values = Map::new();
        values.insert("width".into(), json!(0.3));
        values.insert("depth".into(), json!(0.3));
        let solids = solids(
            Kind::Beam,
            [[0.0, 0.0, 3000.0], [6000.0, 0.0, 3000.0]],
            &values,
            1.0,
        )
        .expect("builds");
        let (volume, low, high) = measured(&solids);
        assert!(near(volume, 300.0 * 300.0 * 6000.0, 1e3), "{volume}");
        assert!(
            near(low[0], 0.0, 1e-3) && near(high[0], 6000.0, 1e-3),
            "{low:?} {high:?}"
        );
        // By default the section hangs under its line: its top is on the axis, so it runs
        // from 2700 to 3000 mm, and it is centred across the line in plan.
        assert!(
            near(low[2], 2700.0, 1.0) && near(high[2], 3000.0, 1.0),
            "{low:?} {high:?}"
        );
        assert!(
            near(low[1], -150.0, 1.0) && near(high[1], 150.0, 1.0),
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn a_circular_column_is_a_cylinder() {
        let mut values = Map::new();
        values.insert("profile_kind".into(), json!("circle"));
        values.insert("width".into(), json!(0.3));
        let solids = solids(
            Kind::Column,
            [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]],
            &values,
            1.0,
        )
        .expect("builds");
        let (volume, _, _) = measured(&solids);
        let expected = std::f64::consts::PI * 150.0 * 150.0 * 3000.0;
        assert!(
            near(volume, expected, expected * 0.02),
            "{volume} vs {expected}"
        );
    }

    #[test]
    fn a_path_of_one_point_is_refused() {
        let values = Map::new();
        assert!(solids(Kind::Beam, [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]], &values, 1.0).is_err());
    }
}

/// Writes a plane cut at one end of a beam into its values, as OPO reads it: `start_cut` for end 0,
/// `end_cut` for end 1, with the normal of the plane, which points out of the beam.
pub fn set_cut(values: &mut Map<String, Value>, end: usize, normal: [f64; 3]) {
    let name = if end == 0 { "start_cut" } else { "end_cut" };
    values.insert(name.into(), json!("plane"));
    for (axis, component) in ["x", "y", "z"].into_iter().zip(normal) {
        values.insert(format!("{name}_n{axis}"), json!(component));
    }
}

#[cfg(test)]
mod cut_tests {
    use super::*;

    #[test]
    fn a_plane_cut_at_an_end_is_written_with_its_normal() {
        let mut values = Map::new();
        set_cut(&mut values, 1, [1.0, -1.0, 0.0]);
        assert_eq!(values["end_cut"], "plane");
        assert_eq!(values["end_cut_nx"].as_f64(), Some(1.0));
        assert_eq!(values["end_cut_ny"].as_f64(), Some(-1.0));
        assert!(!values.contains_key("start_cut"));
    }
}
