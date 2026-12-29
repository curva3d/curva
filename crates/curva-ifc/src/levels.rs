//! The storeys of an imported file: each building storey with its name and elevation, and the level of
//! each product, from the storey that contains it (`IfcRelContainedInSpatialStructure`). A product in
//! no storey has no level, and the survey counts it as such.

use crate::read::{File, Value};
use std::collections::BTreeMap;

/// A building storey as the file gives it. The elevation is in the file's length unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Storey {
    /// The entity number in the file.
    pub id: u32,
    /// The storey name, empty when it has none.
    pub name: String,
    /// Its elevation in millimetres, when the file gives one.
    pub elevation: Option<f64>,
}

/// The building storeys of a file, in file order.
#[must_use]
pub fn storeys(file: &File) -> Vec<Storey> {
    file.entities
        .iter()
        .filter(|e| e.kind == "IFCBUILDINGSTOREY")
        .map(|e| Storey {
            id: e.id,
            name: match e.args.get(2) {
                Some(Value::Text(name)) => name.clone(),
                _ => String::new(),
            },
            elevation: match e.args.get(9) {
                Some(Value::Real(z)) => Some(*z),
                #[allow(clippy::cast_precision_loss)]
                Some(Value::Int(z)) => Some(*z as f64),
                _ => None,
            },
        })
        .collect()
}

/// The storey each product is in, by the product's number. A product in two storeys takes the
/// first one the file names.
#[must_use]
pub fn storey_of_products(file: &File) -> BTreeMap<u32, u32> {
    let mut level = BTreeMap::new();
    for relation in file
        .entities
        .iter()
        .filter(|e| e.kind == "IFCRELCONTAINEDINSPATIALSTRUCTURE")
    {
        let (Some(Value::Ref(storey)), Some(Value::List(products))) =
            (relation.args.get(4), relation.args.get(5))
        else {
            continue;
        };
        for product in products {
            if let Value::Ref(id) = product {
                level.entry(*id).or_insert(*storey);
            }
        }
    }
    level
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::read;

    const FILE: &str = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCBUILDINGSTOREY('s',$,'Level 1',$,$,$,$,$,.ELEMENT.,3000.);\n\
#2=IFCWALL('w',$,$,$,$,$,$,$);\n\
#3=IFCRELCONTAINEDINSPATIALSTRUCTURE('r',$,$,$,#1,(#2));\n\
ENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn a_storey_has_its_name_and_elevation() {
        let file = read(FILE).expect("a file");
        let found = storeys(&file);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Level 1");
        assert_eq!(found[0].elevation, Some(3000.0));
    }

    #[test]
    fn a_product_takes_the_storey_that_contains_it() {
        let file = read(FILE).expect("a file");
        assert_eq!(storey_of_products(&file).get(&2), Some(&1));
    }
}
