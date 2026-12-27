//! `ColumnExtend` and `ColumnUnextend`: a column's top is kept on the underside of a flat slab
//! above it, as a stored link, and the column's own height is kept so `ColumnUnextend` brings it
//! back. Only flat slabs for now. A column that follows a slab once it moves, and a column under a
//! sloped roof, come with the object that follows the one above (#1480).

use super::slab::contains;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::members::COLUMN_TYPE;
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;
use serde_json::json;

/// The slab a column is linked to, and the column's own height, kept in its values.
const EXTEND_TO: &str = "extend_to";
const OWN_HEIGHT: &str = "own_height";
/// The Unextend option that takes every column extended to a slab, with no selection.
const ALL: &str = "All";

/// The underside of the flat slab above `base` whose outline holds it, the lowest such one.
/// The underside is the lowest point of the slab's built solids, which is its bottom face when
/// the outline is flat.
fn slab_underside(cx: &Context<'_>, base: Point) -> Result<Option<(u64, f64)>, Message> {
    let unit = cx.doc.state().unit.millimetres();
    let mut best: Option<(u64, f64)> = None;
    for object in &cx.doc.state().objects {
        let Shape::Opo(slab) = &object.shape else {
            continue;
        };
        if slab.opo_type != SLAB_TYPE {
            continue;
        }
        let Some(outline) = slab.inputs.get(BOUNDARY) else {
            continue;
        };
        let level = outline.first().map_or(0.0, |p| p[2]);
        let flat = outline.iter().all(|p| (p[2] - level).abs() < 1e-9);
        let holes: Vec<Vec<Point>> = (0..)
            .map(slabs::hole)
            .take_while(|key| slab.inputs.contains_key(key))
            .filter_map(|key| slab.inputs.get(&key).cloned())
            .collect();
        // Inside the outline and in none of its holes.
        if !flat || !contains(outline, base) || holes.iter().any(|h| contains(h, base)) {
            continue;
        }
        let solids = slabs::solids(outline, &holes, &slab.values, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        let mut underside = f64::INFINITY;
        for solid in &solids {
            let (low, _) = solid
                .bounds()
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            underside = underside.min(low[2]);
        }
        if underside.is_finite()
            && underside > base[2] + 1e-9
            && best.is_none_or(|(_, b)| underside < b)
        {
            best = Some((object.id, underside));
        }
    }
    Ok(best)
}

/// The column's base and top points, when it has both.
fn stands(column: &OpoObject) -> Option<(Point, Point)> {
    let path = column.inputs.get(PATH)?;
    Some((*path.first()?, *path.get(1)?))
}

/// The column that a chosen object is, when it is one.
fn column_of(cx: &Context<'_>, id: u64) -> Option<OpoObject> {
    let column = cx.doc.opo_object(id)?;
    (column.opo_type == COLUMN_TYPE).then(|| column.clone())
}

pub struct ColumnExtend;

impl Recipe for ColumnExtend {
    const NAME: &'static str = "ColumnExtend";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.column.extend.columns")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut replace = Vec::new();
        for &id in objects(cx, 0) {
            let Some(mut column) = column_of(cx, id) else {
                continue;
            };
            let Some((base, top)) = stands(&column) else {
                continue;
            };
            let Some((slab_id, underside)) = slab_underside(cx, base)? else {
                continue;
            };
            // The own height is kept the first time only, so a second extend keeps it.
            if !column.values.contains_key(EXTEND_TO) {
                column
                    .values
                    .insert(OWN_HEIGHT.to_owned(), json!(top[2] - base[2]));
            }
            column.values.insert(EXTEND_TO.to_owned(), json!(slab_id));
            column
                .inputs
                .insert(PATH.to_owned(), vec![base, [base[0], base[1], underside]]);
            replace.push((id, Shape::Opo(column)));
        }
        if replace.is_empty() {
            return Err(Message::new("error.column.extend.none"));
        }
        Ok(Made {
            replace,
            message: Some(Message::new("done.column.extend")),
            ..Made::default()
        })
    }
}

/// The columns that are extended to a slab above, for the Unextend option All.
fn extended_columns(cx: &Context<'_>) -> Vec<u64> {
    cx.doc
        .state()
        .objects
        .iter()
        .filter(|object| {
            matches!(&object.shape, Shape::Opo(opo) if opo.opo_type == COLUMN_TYPE && opo.values.contains_key(EXTEND_TO))
        })
        .map(|object| object.id)
        .collect()
}

pub struct ColumnUnextend;

impl Recipe for ColumnUnextend {
    const NAME: &'static str = "ColumnUnextend";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(ALL, false), OptionDef::undo()];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.toggle(ALL) {
            Vec::new()
        } else {
            vec![StepDef::objects("prompt.column.unextend.columns")]
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut replace = Vec::new();
        let ids = if cx.toggle(ALL) {
            extended_columns(cx)
        } else {
            objects(cx, 0).to_vec()
        };
        for id in ids {
            let Some(mut column) = column_of(cx, id) else {
                continue;
            };
            let Some(own) = column
                .values
                .get(OWN_HEIGHT)
                .and_then(serde_json::Value::as_f64)
            else {
                continue;
            };
            let Some((base, _)) = stands(&column) else {
                continue;
            };
            column.values.remove(EXTEND_TO);
            column.values.remove(OWN_HEIGHT);
            column.inputs.insert(
                PATH.to_owned(),
                vec![base, [base[0], base[1], base[2] + own]],
            );
            replace.push((id, Shape::Opo(column)));
        }
        if replace.is_empty() {
            return Err(Message::new("error.column.unextend.none"));
        }
        Ok(Made {
            replace,
            message: Some(Message::new("done.column.unextend")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use crate::commands::run;
    use curva_architecture::members::COLUMN_TYPE;
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};

    fn column(doc: &Document) -> OpoObject {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .find(|o| o.opo_type == COLUMN_TYPE)
            .cloned()
            .expect("a column")
    }

    fn column_id(doc: &Document) -> u64 {
        doc.state()
            .objects
            .iter()
            .find(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|c| c.opo_type == COLUMN_TYPE)
            })
            .expect("a column")
            .id
    }

    /// A flat slab raised 3 m, over the area 0..6 m by 0..4 m, and a column of 2.7 m inside it.
    fn slab_over_column() -> Document {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "slab",
                "offset",
                "3000",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        run(&mut doc, &["column", "2000,2000"]);
        doc
    }

    #[test]
    fn unextend_all_takes_every_extended_column_without_a_selection() {
        let mut doc = slab_over_column();
        let id = column_id(&doc);
        pick(&mut doc, "columnextend", id);
        run(&mut doc, &["columnunextend", "All", ""]);
        assert_eq!(column(&doc).inputs[PATH][1][2], 2700.0);
        assert!(!column(&doc).values.contains_key("extend_to"));
    }

    fn pick(doc: &mut Document, command: &str, id: u64) {
        let mut processor = Processor::default();
        processor.submit(doc, command);
        doc.select(&[id]);
        processor.submit(doc, "");
    }

    #[test]
    fn a_column_extends_to_a_flat_slab_above_and_comes_back_to_its_own_height() {
        let mut doc = slab_over_column();
        let id = column_id(&doc);
        pick(&mut doc, "columnextend", id);
        let top = column(&doc).inputs[PATH][1][2];
        assert!(
            top > 0.0 && top <= 3000.0,
            "the column reaches the slab's underside, got {top}"
        );
        assert_eq!(column(&doc).values["extend_to"].as_u64().is_some(), true);
        pick(&mut doc, "columnunextend", id);
        assert_eq!(column(&doc).inputs[PATH][1][2], 2700.0);
        assert!(!column(&doc).values.contains_key("extend_to"));
    }

    #[test]
    fn a_column_with_no_slab_above_is_not_extended() {
        let mut doc = Document::default();
        run(&mut doc, &["column", "2000,2000"]);
        let id = column_id(&doc);
        pick(&mut doc, "columnextend", id);
        assert_eq!(column(&doc).inputs[PATH][1][2], 2700.0);
        assert!(!column(&doc).values.contains_key("extend_to"));
    }

    #[test]
    fn a_column_in_a_hole_of_the_slab_does_not_extend_to_it() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "1000,1000", "3000,3000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "offset");
        processor.submit(&mut doc, "3000");
        processor.submit(&mut doc, "curves");
        doc.select(&ids);
        processor.submit(&mut doc, "");
        run(&mut doc, &["column", "2000,2000"]);
        let id = column_id(&doc);
        pick(&mut doc, "columnextend", id);
        assert_eq!(column(&doc).inputs[PATH][1][2], 2700.0);
        assert!(!column(&doc).values.contains_key("extend_to"));
    }

    #[test]
    fn extending_twice_keeps_the_own_height() {
        let mut doc = slab_over_column();
        let id = column_id(&doc);
        pick(&mut doc, "columnextend", id);
        pick(&mut doc, "columnextend", id);
        pick(&mut doc, "columnunextend", id);
        assert_eq!(column(&doc).inputs[PATH][1][2], 2700.0);
    }
}
