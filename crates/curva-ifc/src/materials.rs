//! The material layer sets each object is given, read from the file's own relations: an
//! `IFCRELASSOCIATESMATERIAL` whose material is an `IFCMATERIALLAYERSETUSAGE` (or an
//! `IFCMATERIALLAYERSET`). Each layer's material name and thickness are kept in the order the file
//! lists them, with the direction the set runs in and its offset from the axis.

use crate::model::number;
use crate::read::{Entity, File, Value};
use std::collections::{BTreeMap, HashMap};

/// One layer of a set: its material's name (or its own name when the material has none), and its
/// thickness in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialLayer {
    /// The material's name.
    pub material: String,
    /// The layer's own name, or the material's when it has none.
    pub name: String,
    /// Thickness in millimetres.
    pub thickness: f64,
}

/// A layer set with its usage: the layers in the order the file lists them, the axis they run along
/// (`AXIS1`, `AXIS2` or `AXIS3`), whether they run in its positive sense, and the offset of the set
/// from the reference line, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerSet {
    /// The layers, in the order the file lists them.
    pub layers: Vec<MaterialLayer>,
    /// The axis the layers run along (`AXIS1`, `AXIS2` or `AXIS3`).
    pub direction: String,
    /// Whether the layers run in the positive sense of that axis.
    pub sense_positive: bool,
    /// Offset from the reference line, in millimetres.
    pub offset: f64,
}

/// The layer set of each object that has one, by the object's number. Lengths are in millimetres,
/// using `to_mm` for the file's length unit.
#[must_use]
pub fn layer_sets_of(file: &File, to_mm: f64) -> BTreeMap<u32, LayerSet> {
    let by_id: HashMap<u32, &Entity> = file.entities.iter().map(|e| (e.id, e)).collect();
    let mut out = BTreeMap::new();
    for relation in file
        .entities
        .iter()
        .filter(|e| e.kind == "IFCRELASSOCIATESMATERIAL")
    {
        let (Some(Value::List(objects)), Some(Value::Ref(usage))) =
            (relation.args.get(4), relation.args.get(5))
        else {
            continue;
        };
        let Some(set) = layer_set(&by_id, *usage, to_mm, 0) else {
            continue;
        };
        for object in objects {
            if let Value::Ref(id) = object {
                out.insert(*id, set.clone());
            }
        }
    }
    out
}

/// How deep usages may refer to usages before the file is taken as broken.
const MAX_NESTING: usize = 16;

/// The layer set a usage or set names. A usage that refers back to itself is refused past a depth.
fn layer_set(by_id: &HashMap<u32, &Entity>, id: u32, to_mm: f64, depth: usize) -> Option<LayerSet> {
    if depth > MAX_NESTING {
        return None;
    }
    let entity = by_id.get(&id)?;
    match entity.kind.as_str() {
        "IFCMATERIALLAYERSETUSAGE" => {
            let mut set = layer_set(by_id, ref_of(entity.args.first())?, to_mm, depth + 1)?;
            set.direction = enum_of(entity.args.get(1)).unwrap_or("AXIS2").to_owned();
            set.sense_positive = enum_of(entity.args.get(2)) != Some("NEGATIVE");
            set.offset = entity.args.get(3).and_then(number).unwrap_or(0.0) * to_mm;
            Some(set)
        }
        "IFCMATERIALLAYERSET" => {
            let Some(Value::List(list)) = entity.args.first() else {
                return None;
            };
            let layers = list
                .iter()
                .filter_map(|v| layer_of(by_id, ref_of(Some(v))?, to_mm))
                .collect();
            Some(LayerSet {
                layers,
                direction: "AXIS2".to_owned(),
                sense_positive: true,
                offset: 0.0,
            })
        }
        _ => None,
    }
}

/// An `IFCMATERIALLAYER`: its material (argument 0), thickness (1) and name (3).
fn layer_of(by_id: &HashMap<u32, &Entity>, id: u32, to_mm: f64) -> Option<MaterialLayer> {
    let entity = by_id.get(&id)?;
    let thickness = entity.args.get(1).and_then(number)? * to_mm;
    let name = text_of(entity.args.get(3));
    let material = match ref_of(entity.args.first()).and_then(|m| by_id.get(&m)) {
        Some(m) if m.kind == "IFCMATERIAL" => text_of(m.args.first()),
        _ => String::new(),
    };
    let material = if material.is_empty() {
        name.clone()
    } else {
        material
    };
    Some(MaterialLayer {
        material,
        name,
        thickness,
    })
}

fn ref_of(value: Option<&Value>) -> Option<u32> {
    match value {
        Some(Value::Ref(id)) => Some(*id),
        _ => None,
    }
}

fn enum_of(value: Option<&Value>) -> Option<&str> {
    match value {
        Some(Value::Enum(name)) => Some(name.as_str()),
        _ => None,
    }
}

fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(s)) => s.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use crate::read::read;

    fn file(usage: &str) -> crate::read::File {
        read(&format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((),'2;1');\nFILE_NAME('a','',(),(),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
#1=IFCMATERIAL('Concrete block');\n\
#2=IFCMATERIAL('Plaster');\n\
#3=IFCMATERIALLAYER(#1,200.,.F.,'Core');\n\
#4=IFCMATERIALLAYER(#2,15.,.F.,'Finish');\n\
#5=IFCMATERIALLAYER($,10.,.F.,'Unnamed');\n\
#6=IFCMATERIALLAYERSET((#4,#3,#5),'Wall',$);\n\
#7=IFCMATERIALLAYERSETUSAGE(#6,{usage},{sense},-50.,$);\n\
#8=IFCWALL('w',$,'W',$,$,$,$,$,$);\n\
#9=IFCRELASSOCIATESMATERIAL('r',$,$,$,(#8),#7);\n\
ENDSEC;\nEND-ISO-10303-21;\n",
            usage = usage,
            sense = ".POSITIVE."
        ))
        .expect("reads")
    }

    #[test]
    fn a_three_layer_set_keeps_its_order_thicknesses_and_offset() {
        let f = file("'AXIS2'");
        let sets = super::layer_sets_of(&f, 1.0);
        let set = &sets[&8];
        let names: Vec<&str> = set.layers.iter().map(|l| l.material.as_str()).collect();
        assert_eq!(names, ["Plaster", "Concrete block", "Unnamed"]);
        assert_eq!(set.layers.iter().map(|l| l.thickness).sum::<f64>(), 225.0);
        assert_eq!(set.direction, "AXIS2");
        assert!(set.sense_positive);
        assert_eq!(set.offset, -50.0);
    }
}

#[cfg(test)]
mod loop_tests {
    use crate::read::read;

    #[test]
    fn a_usage_that_refers_to_itself_is_refused_and_the_file_still_reads() {
        // #7 names itself as its layer set: the reader gives up past its depth instead of looping.
        let text = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((),'2;1');\nFILE_NAME('a','',(),(),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
#1=IFCMATERIAL('Concrete block');\n\
#3=IFCMATERIALLAYER(#1,200.,.F.,'Core');\n\
#6=IFCMATERIALLAYERSET((#3),'Wall',$);\n\
#7=IFCMATERIALLAYERSETUSAGE(#7,.AXIS2.,.POSITIVE.,-50.,$);\n\
#8=IFCWALL('w',$,'W',$,$,$,$,$,$);\n\
#9=IFCRELASSOCIATESMATERIAL('r',$,$,$,(#8),#7);\n\
ENDSEC;\nEND-ISO-10303-21;\n";
        let file = read(text).expect("reads");
        assert!(super::layer_sets_of(&file, 1.0).is_empty());
    }
}
