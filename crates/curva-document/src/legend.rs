//! The types a legend lists: each OPO type and name in use among the objects of the model, or among
//! those of one sheet's views, with the objects that have it. A type's name is the name the schedules
//! show for an object; an object with no name has the empty name.

use crate::opo::OpoObject;
use crate::schedule::{NUMBER_KEY, main_sizes, prefix_of, schedule_of_type};
use crate::annotation::Annotation;
use crate::plan::HatchDef;
use crate::{Document, Shape};
use curva_kernel::Curve;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// One type in use: its OPO type, its name, and the objects that have it, in the document's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeUse {
    /// The OPO type, such as `IfcWall`.
    pub opo_type: String,
    /// The name the objects have; empty for those with none.
    pub name: String,
    /// The ids of the objects that have this type.
    pub objects: Vec<u64>,
}

/// The types in use among the objects of the document, or among the objects `only` names when it is
/// given (a sheet's views). Sorted by OPO type, then by name.
#[must_use]
pub fn types_in_use(doc: &Document, only: Option<&[u64]>) -> Vec<TypeUse> {
    let mut found: BTreeMap<(String, String), Vec<u64>> = BTreeMap::new();
    for object in &doc.state().objects {
        if only.is_some_and(|ids| !ids.contains(&object.id)) {
            continue;
        }
        let Shape::Opo(opo) = &object.shape else {
            continue;
        };
        found
            .entry((opo.opo_type.clone(), object.name.clone()))
            .or_default()
            .push(object.id);
    }
    found
        .into_iter()
        .map(|((opo_type, name), objects)| TypeUse {
            opo_type,
            name,
            objects,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::types_in_use;
    use crate::Document;
    use crate::opo::OpoObject;

    fn object(doc: &mut Document, opo_type: &str, name: &str) -> u64 {
        let id = doc.add_opo(OpoObject::new(opo_type));
        doc.set_object_name(id, name);
        id
    }

    #[test]
    fn a_legend_lists_each_type_in_use_with_its_objects_and_only_a_sheets_views() {
        let mut doc = Document::default();
        let plain = object(&mut doc, "IfcWall", "");
        let also_plain = object(&mut doc, "IfcWall", "");
        let party = object(&mut doc, "IfcWall", "Party");
        let door = object(&mut doc, "door-single-swing", "");
        let all = types_in_use(&doc, None);
        let shown: Vec<(&str, &str, usize)> = all
            .iter()
            .map(|t| (t.opo_type.as_str(), t.name.as_str(), t.objects.len()))
            .collect();
        assert_eq!(
            shown,
            vec![
                ("IfcWall", "", 2),
                ("IfcWall", "Party", 1),
                ("door-single-swing", "", 1),
            ]
        );
        assert_eq!(all[0].objects, vec![plain, also_plain]);
        assert_eq!(all[2].objects, vec![door]);
        // On a sheet whose views show only one plain wall and the party wall.
        let views = types_in_use(&doc, Some(&[plain, party]));
        assert_eq!(views.len(), 2);
        assert_eq!(views[0].objects, vec![plain]);
        assert_eq!(views[1].objects, vec![party]);
    }
}

/// One line of a legend: a type with its mark, its name, its count and its main sizes.
#[derive(Clone, Debug, PartialEq)]
pub struct LegendRow {
    /// The mark: the schedule's prefix and a number, in the order the types come (`WL1`, `D1`).
    pub mark: String,
    /// The OPO type.
    pub opo_type: String,
    /// The name the objects have; empty for those with none.
    pub name: String,
    /// How many objects have this type.
    pub count: usize,
    /// The main sizes, as (schedule key, cell), taken from the type's first object.
    pub sizes: Vec<(&'static str, String)>,
    /// A wall's layers from outside to inside, as (thickness in millimetres, material); empty for others.
    pub layers: Vec<(f64, String)>,
}

/// The legend's rows: the walls, doors and windows in use (see `types_in_use`), each with its mark and
/// its sizes. Other types are left out.
#[must_use]
pub fn rows(doc: &Document, only: Option<&[u64]>) -> Vec<LegendRow> {
    let mut numbers: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for found in types_in_use(doc, only) {
        let Some(schedule) = schedule_of_type(&found.opo_type) else {
            continue;
        };
        let prefix = prefix_of(schedule);
        let number = numbers.entry(prefix).or_insert(0);
        *number += 1;
        let first = doc
            .state()
            .objects
            .iter()
            .find(|object| object.id == found.objects[0]);
        let sizes = first
            .and_then(|object| match &object.shape {
                Shape::Opo(opo) => Some(main_sizes(doc, object, opo)),
                _ => None,
            })
            .unwrap_or_default();
        let layers = first
            .and_then(|object| match &object.shape {
                Shape::Opo(opo) => Some(layers_of(opo)),
                _ => None,
            })
            .unwrap_or_default();
        // The mark the type's first object has, when one is set; otherwise the number in its order.
        let mark = first
            .and_then(|object| object.user_text.get(NUMBER_KEY))
            .filter(|mark| !mark.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("{prefix}{number}"));
        out.push(LegendRow {
            mark,
            opo_type: found.opo_type,
            name: found.name,
            count: found.objects.len(),
            sizes,
            layers,
        });
    }
    out
}

#[cfg(test)]
mod row_tests {
    use super::rows;
    use crate::Document;
    use crate::opo::{OpoObject, PATH};

    fn wall(length: f64) -> OpoObject {
        let mut wall = OpoObject::new("IfcWall");
        wall.values
            .insert("unconnected_height".to_owned(), serde_json::json!(3.0));
        wall.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]);
        wall
    }

    #[test]
    fn a_row_has_its_mark_its_count_and_its_height_in_millimetres() {
        let mut doc = Document::default();
        doc.add_opo(wall(3000.0));
        doc.add_opo(wall(2000.0));
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        let listed = rows(&doc, None);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].mark, "WL1");
        assert_eq!(listed[0].count, 2);
        assert_eq!(listed[0].sizes[0], ("height", "3000".to_owned()));
        assert_eq!(listed[1].mark, "D1");
        assert_eq!(listed[1].count, 1);
        assert_eq!(listed[1].sizes.len(), 2);
        // A type whose object has a mark set shows that mark instead.
        doc.set_user_text(&[door], crate::schedule::NUMBER_KEY, "D7");
        assert_eq!(rows(&doc, None)[1].mark, "D7");
    }
}

/// The layers of a wall as (thickness in millimetres, material), from its values; the stored
/// thicknesses are in metres.
fn layers_of(opo: &OpoObject) -> Vec<(f64, String)> {
    opo.values
        .get("layers")
        .and_then(serde_json::Value::as_array)
        .map_or_else(Vec::new, |layers| {
            layers
                .iter()
                .filter_map(|layer| {
                    let metres = layer.get("thickness")?.as_f64()?;
                    let material = layer
                        .get("material")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default();
                    Some((metres * 1000.0, material.to_owned()))
                })
                .collect()
        })
}


/// Draws a legend row's sketch: its curves in the model's units, each with its material's hatch. Set
/// once at start by curva-architecture, which owns the hatch lookup, as the builder is.
pub type Sketcher = fn(&LegendRow, f64) -> Vec<(Curve, HatchDef)>;

static SKETCHER: OnceLock<Sketcher> = OnceLock::new();

/// Sets the sketcher every document uses. Only the first call counts; returns whether this one did.
pub fn set_sketcher(sketcher: Sketcher) -> bool {
    SKETCHER.set(sketcher).is_ok()
}

/// Marks a legend's text object. The sketch curves a legend draws carry the legend's id under
/// `LEGEND_SKETCH_KEY`, so they are found and replaced with it.
pub const LEGEND_KEY: &str = ".curva.va.legend";
pub const LEGEND_SKETCH_KEY: &str = ".curva.va.legend.of";

/// A legend's text: one line for each row, its cells tab-separated: mark, type, name, count, sizes.
#[must_use]
pub fn rows_text(rows: &[LegendRow]) -> String {
    rows.iter()
        .map(|row| {
            let sizes: Vec<String> = row
                .sizes
                .iter()
                .map(|(key, cell)| format!("{key} {cell}"))
                .collect();
            format!(
                "{}  {}  {}  {}  {}",
                row.mark,
                row.opo_type,
                row.name,
                row.count,
                sizes.join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Document {
    /// Brings each legend up to date with the model, after the walls are rebuilt: its text is its
    /// rows, and when that text changed its sketches are drawn again (with the sketcher set; without
    /// one, the rows alone). The sketches are placed at the origin until a legend is placed on a sheet.
    pub(crate) fn refresh_legends(&mut self) {
        let legends: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|object| object.user_text.contains_key(LEGEND_KEY))
            .map(|object| object.id)
            .collect();
        for legend in legends {
            let rows = rows(self, None);
            let text = rows_text(&rows);
            let shown = self.state.objects.iter().find(|o| o.id == legend).and_then(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(t)) => Some(t.content.clone()),
                _ => None,
            });
            if shown.as_deref() == Some(text.as_str()) {
                continue;
            }
            let owner = legend.to_string();
            let old: Vec<u64> = self
                .state
                .objects
                .iter()
                .filter(|o| o.user_text.get(LEGEND_SKETCH_KEY) == Some(&owner))
                .map(|o| o.id)
                .collect();
            self.remove(&old);
            let mut drawn = Vec::new();
            if let Some(sketch) = SKETCHER.get().copied() {
                let per_unit = self.state.unit.millimetres();
                for row in &rows {
                    for (curve, _hatch) in sketch(row, per_unit) {
                        drawn.push(self.add_shape(Shape::Curve(curve)));
                    }
                }
            }
            self.set_user_text(&drawn, LEGEND_SKETCH_KEY, &owner);
            for object in &mut self.state.objects {
                if object.id == legend {
                    if let Shape::Annotation(Annotation::Text(t)) =
                        &mut std::sync::Arc::make_mut(object).shape
                    {
                        t.content = text.clone();
                    }
                }
            }
        }
    }
}
