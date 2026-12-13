//! Decision 0031 head-to-head, OpenBIM.rs side: read sample IFC files, write a test building
//! (storey, wall, opening, door, property set) in IFC4X3_ADD2, read it back and validate it.

use ifc::author::EntityBuilder;
use ifc::{Codec, EntityId, Model, StepCodec, Value};
use std::time::Instant;

fn guid(n: u32) -> String {
    // 22 characters of IFC's base-64 alphabet; the first must be 0..3.
    format!("3Curva{n:0>16}")
}

struct B<'a> {
    schema: &'a ifc::Schema,
    model: Model,
    next: u32,
}

impl B<'_> {
    fn add(&mut self, entity: &str, attrs: Vec<(&str, Value)>) -> EntityId {
        let mut b = EntityBuilder::new(self.schema, entity);
        for (k, v) in attrs {
            b = b.set(k, v);
        }
        match b.insert(&mut self.model) {
            Ok(id) => id,
            Err(e) => panic!("{entity}: {e}"),
        }
    }
    fn root(&mut self) -> Value {
        self.next += 1;
        Value::Text(guid(self.next).into())
    }
}

fn r(id: EntityId) -> Value {
    Value::Ref(id)
}
fn t(s: &str) -> Value {
    Value::Text(s.into())
}
fn e(s: &str) -> Value {
    Value::Enum(s.into())
}
fn reals(v: &[f64]) -> Value {
    Value::List(v.iter().map(|x| Value::Real(*x)).collect())
}
fn list(v: &[EntityId]) -> Value {
    Value::List(v.iter().map(|x| Value::Ref(*x)).collect())
}

fn building(schema: &ifc::Schema) -> Model {
    let mut b = B { schema, model: Model::new(), next: 0 };
    let origin = b.add("IfcCartesianPoint", vec![("Coordinates", reals(&[0.0, 0.0, 0.0]))]);
    let place = b.add("IfcAxis2Placement3D", vec![("Location", r(origin))]);
    let ctx = b.add(
        "IfcGeometricRepresentationContext",
        vec![
            ("ContextIdentifier", t("Model")),
            ("ContextType", t("Model")),
            ("CoordinateSpaceDimension", Value::Integer(3)),
            ("Precision", Value::Real(1e-5)),
            ("WorldCoordinateSystem", r(place)),
        ],
    );
    let mm = b.add(
        "IfcSIUnit",
        vec![
            ("Dimensions", Value::Derived),
            ("UnitType", e("LENGTHUNIT")),
            ("Prefix", e("MILLI")),
            ("Name", e("METRE")),
        ],
    );
    let units = b.add("IfcUnitAssignment", vec![("Units", list(&[mm]))]);
    let g = b.root();
    let project = b.add(
        "IfcProject",
        vec![
            ("GlobalId", g),
            ("Name", t("Curva test")),
            ("RepresentationContexts", list(&[ctx])),
            ("UnitsInContext", r(units)),
        ],
    );
    let spatial = |b: &mut B, kind: &str, name: &str, parent: Option<EntityId>| {
        let lp = b.add(
            "IfcLocalPlacement",
            match parent {
                Some(p) => vec![("PlacementRelTo", r(p)), ("RelativePlacement", r(place))],
                None => vec![("RelativePlacement", r(place))],
            },
        );
        let g = b.root();
        let id = b.add(kind, vec![("GlobalId", g), ("Name", t(name)), ("ObjectPlacement", r(lp))]);
        (id, lp)
    };
    let (site, site_lp) = spatial(&mut b, "IfcSite", "Site", None);
    let (bldg, bldg_lp) = spatial(&mut b, "IfcBuilding", "Building", Some(site_lp));
    let (storey, storey_lp) = spatial(&mut b, "IfcBuildingStorey", "Ground floor", Some(bldg_lp));
    for (whole, part) in [(project, site), (site, bldg), (bldg, storey)] {
        let g = b.root();
        b.add(
            "IfcRelAggregates",
            vec![("GlobalId", g), ("RelatingObject", r(whole)), ("RelatedObjects", list(&[part]))],
        );
    }
    let up = b.add("IfcDirection", vec![("DirectionRatios", reals(&[0.0, 0.0, 1.0]))]);
    // A box solid: a rectangle centred at (cx, cy) of xd by yd, extruded `depth` up from z0.
    let boxed = |b: &mut B, cx: f64, cy: f64, xd: f64, yd: f64, z0: f64, depth: f64| {
        let c = b.add("IfcCartesianPoint", vec![("Coordinates", reals(&[cx, cy]))]);
        let p2 = b.add("IfcAxis2Placement2D", vec![("Location", r(c))]);
        let profile = b.add(
            "IfcRectangleProfileDef",
            vec![("ProfileType", e("AREA")), ("Position", r(p2)), ("XDim", Value::Real(xd)), ("YDim", Value::Real(yd))],
        );
        let base = b.add("IfcCartesianPoint", vec![("Coordinates", reals(&[0.0, 0.0, z0]))]);
        let at = b.add("IfcAxis2Placement3D", vec![("Location", r(base))]);
        let solid = b.add(
            "IfcExtrudedAreaSolid",
            vec![("SweptArea", r(profile)), ("Position", r(at)), ("ExtrudedDirection", r(up)), ("Depth", Value::Real(depth))],
        );
        let rep = b.add(
            "IfcShapeRepresentation",
            vec![
                ("ContextOfItems", r(ctx)),
                ("RepresentationIdentifier", t("Body")),
                ("RepresentationType", t("SweptSolid")),
                ("Items", list(&[solid])),
            ],
        );
        b.add("IfcProductDefinitionShape", vec![("Representations", list(&[rep]))])
    };
    let local = |b: &mut B, rel: EntityId| {
        b.add("IfcLocalPlacement", vec![("PlacementRelTo", r(rel)), ("RelativePlacement", r(place))])
    };
    // A 5 m wall, 230 thick, 2700 high, along x from the origin.
    let wall_lp = local(&mut b, storey_lp);
    let wall_shape = boxed(&mut b, 2500.0, 0.0, 5000.0, 230.0, 0.0, 2700.0);
    let g = b.root();
    let wall = b.add(
        "IfcWall",
        vec![
            ("GlobalId", g),
            ("Name", t("Wall")),
            ("ObjectPlacement", r(wall_lp)),
            ("Representation", r(wall_shape)),
            ("PredefinedType", e("STANDARD")),
        ],
    );
    // Its opening, 900 by 2100, in the middle.
    let opening_lp = local(&mut b, wall_lp);
    let opening_shape = boxed(&mut b, 2500.0, 0.0, 900.0, 400.0, 0.0, 2100.0);
    let g = b.root();
    let opening = b.add(
        "IfcOpeningElement",
        vec![
            ("GlobalId", g),
            ("ObjectPlacement", r(opening_lp)),
            ("Representation", r(opening_shape)),
            ("PredefinedType", e("OPENING")),
        ],
    );
    let g = b.root();
    b.add(
        "IfcRelVoidsElement",
        vec![("GlobalId", g), ("RelatingBuildingElement", r(wall)), ("RelatedOpeningElement", r(opening))],
    );
    // The door in it, a 40 mm leaf.
    let door_lp = local(&mut b, opening_lp);
    let door_shape = boxed(&mut b, 2500.0, 0.0, 900.0, 40.0, 0.0, 2100.0);
    let g = b.root();
    let door = b.add(
        "IfcDoor",
        vec![
            ("GlobalId", g),
            ("Name", t("Door")),
            ("ObjectPlacement", r(door_lp)),
            ("Representation", r(door_shape)),
            ("OverallHeight", Value::Real(2100.0)),
            ("OverallWidth", Value::Real(900.0)),
            ("PredefinedType", e("DOOR")),
        ],
    );
    let g = b.root();
    b.add(
        "IfcRelFillsElement",
        vec![("GlobalId", g), ("RelatingOpeningElement", r(opening)), ("RelatedBuildingElement", r(door))],
    );
    let g = b.root();
    b.add(
        "IfcRelContainedInSpatialStructure",
        vec![("GlobalId", g), ("RelatedElements", list(&[wall, door])), ("RelatingStructure", r(storey))],
    );
    let external = b.add(
        "IfcPropertySingleValue",
        vec![
            ("Name", t("IsExternal")),
            ("NominalValue", Value::Typed { type_name: "IFCBOOLEAN".into(), value: Box::new(Value::Bool(true)) }),
        ],
    );
    let g = b.root();
    let pset = b.add(
        "IfcPropertySet",
        vec![("GlobalId", g), ("Name", t("Pset_WallCommon")), ("HasProperties", list(&[external]))],
    );
    let g = b.root();
    b.add(
        "IfcRelDefinesByProperties",
        vec![("GlobalId", g), ("RelatedObjects", list(&[wall])), ("RelatingPropertyDefinition", r(pset))],
    );
    let h = b.model.header_mut();
    h.schema = vec!["IFC4X3_ADD2".to_owned()];
    h.description = vec!["ViewDefinition [ReferenceView]".to_owned()];
    h.implementation_level = "2;1".to_owned();
    h.name = "curva-test.ifc".to_owned();
    h.originating_system = "Curva head-to-head".to_owned();
    b.model
}

fn main() {
    let samples = std::env::args().nth(1).expect("samples folder");
    let out = std::env::args().nth(2).expect("output file");
    // 1. Read every sample.
    let mut names: Vec<_> = std::fs::read_dir(&samples).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    let (mut ok, mut failed, mut entities) = (0, Vec::new(), 0usize);
    let start = Instant::now();
    for path in &names {
        let bytes = std::fs::read(path).unwrap();
        match StepCodec.read_bytes(&bytes) {
            Ok(model) => {
                ok += 1;
                entities += model.len();
                // Lossless round trip: write and read again, same entity count.
                let again = StepCodec.write_bytes(&model).ok().and_then(|b| StepCodec.read_bytes(&b).ok());
                if again.map(|m| m.len()) != Some(model.len()) {
                    failed.push(format!("{}: round trip changed", path.display()));
                }
            }
            Err(e) => failed.push(format!("{}: {e}", path.display())),
        }
    }
    println!(
        "read {ok}/{} samples, {entities} entities, {:.0} ms; problems: {failed:?}",
        names.len(),
        start.elapsed().as_secs_f64() * 1000.0
    );
    // 2. Write the test building.
    let schema = ifc::schema::ifc4x3();
    let model = building(schema);
    let bytes = StepCodec.write_bytes(&model).unwrap();
    std::fs::write(&out, &bytes).unwrap();
    // 3. Read it back and validate it against IFC4X3_ADD2.
    let back = StepCodec.read_bytes(&bytes).unwrap();
    let report = ifc_validate::validate(&back, schema);
    println!(
        "wrote {} entities ({} bytes); read back {}; conformant: {}",
        model.len(),
        bytes.len(),
        back.len(),
        report.is_conformant()
    );
    for f in report.findings().iter().take(30) {
        println!("  {:?} {} {}", f.severity, f.rule, f.message);
    }
}
