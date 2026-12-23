//! What the Styles panel does to a document's styles (spec `docs/specs/styles-panel.md`): each
//! change is worked out by the rules in [`crate::style`] and [`crate::style_panel`], and written back
//! to the one record it concerns, so other styles and fields from newer versions stay as they are.
//! The caller records each change once, so one undo takes it back with all that followed it.

use crate::style::{Content, Error, Kind, Size, Styles, change_style, rename_style};
use crate::style_panel::{self, DEFAULT, PanelError, Row};
use crate::wall_types::WallLayer;
use curva_document::{Document, Shape};

/// The thickness a new layer starts with, in metres.
const NEW_LAYER: f64 = 0.05;

/// The kind of style an object of an OPO type takes.
#[must_use]
pub fn kind_of_type(opo_type: &str) -> Option<Kind> {
    Some(match opo_type {
        crate::walls::WALL_TYPE => Kind::Wall,
        crate::slabs::SLAB_TYPE => Kind::Slab,
        crate::members::COLUMN_TYPE => Kind::Column,
        crate::members::BEAM_TYPE => Kind::Beam,
        crate::doors::DOOR_TYPE => Kind::Door,
        crate::windows::WINDOW_TYPE => Kind::Window,
        _ => return None,
    })
}

/// The document's styles as the rules read them.
///
/// # Errors
///
/// When a stored style is of a kind this version does not know, or does not hold together.
pub fn styles_of(doc: &Document) -> Result<Styles, Error> {
    let known: Vec<_> = doc
        .object_styles()
        .iter()
        .filter(|style| Kind::from_stored_name(&style.kind).is_some())
        .cloned()
        .collect();
    Styles::from_records(&known)
}

/// The size each object that uses style `name` takes, in the order they were made: a named size,
/// or none for one with its own.
#[must_use]
pub fn users(doc: &Document, kind: Kind, name: &str) -> Vec<Option<String>> {
    let objects = doc.state().objects.iter();
    objects
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if kind_of_type(&opo.opo_type) == Some(kind) => opo.style.as_ref(),
            _ => None,
        })
        .filter(|style| style.name == name)
        .map(|style| style.size.clone())
        .collect()
}

/// The panel's list of the styles of `kind`.
///
/// # Errors
///
/// As [`styles_of`].
pub fn rows(doc: &Document, kind: Kind) -> Result<Vec<Row>, Error> {
    let styles = styles_of(doc)?;
    Ok(style_panel::list(&styles, kind, |name| {
        users(doc, kind, name).len()
    }))
}

/// Adds a style of `kind` with one layer or one size, under the first free name: `Default` for the
/// first of its kind. Returns the name.
///
/// # Errors
///
/// As [`styles_of`].
pub fn add(doc: &mut Document, kind: Kind) -> Result<String, PanelError> {
    let mut styles = styles_of(doc)?;
    let name = if styles.get(kind, DEFAULT).is_some() {
        style_panel::copy_name(&styles, kind, DEFAULT)
    } else {
        DEFAULT.to_owned()
    };
    styles.create(kind, &name, first_content(kind))?;
    store_new(doc, &styles, kind, &name);
    Ok(name)
}

/// Copies style `from` under a free name, which is returned.
///
/// # Errors
///
/// When there is no style `from`, or as [`styles_of`].
pub fn duplicate(doc: &mut Document, kind: Kind, from: &str) -> Result<String, PanelError> {
    let name = style_panel::duplicate(&mut styles_of(doc)?, kind, from)?;
    // The record itself is copied, with the values the rules do not read.
    let mut records = doc.object_styles().iter();
    let stored = kind.stored_name();
    if let Some(record) = records.find(|r| r.kind == stored && r.name == from) {
        let mut copy = record.clone();
        copy.name.clone_from(&name);
        doc.add_object_style(copy);
    }
    Ok(name)
}

/// Renames a style, on the objects that use it too.
///
/// # Errors
///
/// When it is the built-in one, or the name is taken.
pub fn rename(doc: &mut Document, kind: Kind, from: &str, to: &str) -> Result<(), PanelError> {
    let mut styles = styles_of(doc)?;
    style_panel::rename(&mut styles, kind, from, to)?;
    rename_style(doc, kind.stored_name(), from, to);
    Ok(())
}

/// Deletes a style no object uses.
///
/// # Errors
///
/// When it is the built-in one, or objects use it.
pub fn delete(doc: &mut Document, kind: Kind, name: &str) -> Result<(), PanelError> {
    let mut styles = styles_of(doc)?;
    let count = users(doc, kind, name).len();
    style_panel::delete(&mut styles, kind, name, count)?;
    doc.remove_object_style(kind.stored_name(), name);
    Ok(())
}

/// Changes the layers or sizes of style `name` by `edit`, and the objects that use it follow. A
/// width or depth typed on one object stays as it is.
///
/// # Errors
///
/// When `edit` is refused by the rules; the document is then as it was.
pub fn change(
    doc: &mut Document,
    kind: Kind,
    name: &str,
    edit: impl FnOnce(&mut Styles) -> Result<(), Error>,
) -> Result<(), PanelError> {
    let mut styles = styles_of(doc)?;
    edit(&mut styles)?;
    let stored = kind.stored_name();
    let records = styles.to_records();
    let new = records
        .into_iter()
        .find(|r| r.kind == stored && r.name == name);
    let Some(new) = new else {
        return Err(Error::NoSuchStyle(name.to_owned()).into());
    };
    change_style(doc, stored, name, |record| {
        // A size keeps the values of its own that the rules do not read.
        let kept = std::mem::take(&mut record.sizes);
        record.sizes = new.sizes;
        for size in &mut record.sizes {
            if let Some(old) = kept.iter().find(|old| old.name == size.name) {
                size.values = old.values.clone();
            }
        }
        record.layers = new.layers;
        record.next_layer_id = new.next_layer_id;
    });
    Ok(())
}

/// A new layer as the panel adds one: a thin finish.
#[must_use]
pub fn new_layer() -> WallLayer {
    WallLayer {
        thickness: NEW_LAYER,
        function: "finish".to_owned(),
        core: false,
    }
}

/// What a new style of `kind` holds.
fn first_content(kind: Kind) -> Content {
    let core = |thickness| {
        Content::numbered_layers(vec![WallLayer {
            thickness,
            function: "structure".to_owned(),
            core: true,
        }])
    };
    let size = |width: f64, height: f64| {
        Content::Sizes(vec![Size {
            name: format!("{width} x {height}"),
            width,
            height,
        }])
    };
    match kind {
        Kind::Wall | Kind::Slab | Kind::Roof => core(0.2),
        Kind::Column => size(300.0, 300.0),
        Kind::Beam => size(200.0, 400.0),
        Kind::Door | Kind::Opening => size(900.0, 2100.0),
        Kind::Window => size(1200.0, 1200.0),
    }
}

/// Stores the record of style `name`, which the document does not have yet.
fn store_new(doc: &mut Document, styles: &Styles, kind: Kind, name: &str) {
    let mut records = styles.to_records().into_iter();
    let stored = kind.stored_name();
    if let Some(record) = records.find(|r| r.kind == stored && r.name == name) {
        doc.add_object_style(record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::{OpoObject, StyleRef};
    use serde_json::json;

    #[test]
    fn a_style_is_added_copied_renamed_and_deleted() {
        let mut doc = Document::default();
        let first = add(&mut doc, Kind::Wall).expect("added");
        assert_eq!(first, DEFAULT);
        let second = duplicate(&mut doc, Kind::Wall, &first).expect("copied");
        rename(&mut doc, Kind::Wall, &second, "Exterior").expect("renamed");
        let names = |doc: &Document| -> Vec<String> {
            let rows = rows(doc, Kind::Wall).expect("rows");
            rows.into_iter().map(|row| row.name).collect()
        };
        assert_eq!(names(&doc), [DEFAULT, "Exterior"]);
        assert!(rename(&mut doc, Kind::Wall, DEFAULT, "Mine").is_err());
        assert!(delete(&mut doc, Kind::Wall, DEFAULT).is_err());
        delete(&mut doc, Kind::Wall, "Exterior").expect("deleted");
        assert_eq!(names(&doc), [DEFAULT]);
    }

    #[test]
    fn a_change_reaches_the_record_and_a_refused_one_leaves_it() {
        let mut doc = Document::default();
        add(&mut doc, Kind::Wall).expect("added");
        let add_one = |styles: &mut Styles| {
            styles
                .add_layer(Kind::Wall, DEFAULT, 9, new_layer())
                .map(|_| ())
        };
        change(&mut doc, Kind::Wall, DEFAULT, add_one).expect("changed");
        assert_eq!(doc.object_styles()[0].layers.len(), 2);
        let before = doc.object_styles().to_vec();
        let nothing = WallLayer {
            thickness: 0.0,
            ..new_layer()
        };
        let edit = |styles: &mut Styles| styles.set_layer(Kind::Wall, DEFAULT, 1, nothing);
        assert!(change(&mut doc, Kind::Wall, DEFAULT, edit).is_err());
        assert_eq!(doc.object_styles(), before);
    }

    #[test]
    fn a_kind_from_a_newer_version_does_not_hide_the_others() {
        let mut doc = Document::default();
        add(&mut doc, Kind::Column).expect("added");
        let mut unknown = doc.object_styles()[0].clone();
        unknown.kind = "dome".to_owned();
        doc.add_object_style(unknown);
        assert_eq!(rows(&doc, Kind::Column).expect("rows").len(), 1);
        assert_eq!(doc.object_styles().len(), 2);
    }
    #[test]
    fn a_changed_size_moves_its_objects_but_not_a_width_typed_on_one() {
        let mut doc = Document::default();
        add(&mut doc, Kind::Column).expect("added");
        let mut column = |width: f64| {
            let mut object = OpoObject::new(crate::members::COLUMN_TYPE);
            object.values.insert("width".into(), json!(width));
            object.values.insert("depth".into(), json!(0.3));
            object.style = Some(StyleRef {
                name: DEFAULT.into(),
                size: Some("300 x 300".into()),
            });
            doc.add_opo(object)
        };
        let [follows, typed] = [0.3, 0.25].map(&mut column);
        change(&mut doc, Kind::Column, DEFAULT, |styles| {
            styles.set_size_numbers(Kind::Column, DEFAULT, "300 x 300", 500.0, 400.0)
        })
        .expect("changed");
        let numbers = |id| {
            let values = &doc.opo_object(id).expect("there").values;
            [&values["width"], &values["depth"]].map(|n| n.as_f64())
        };
        assert_eq!(numbers(follows), [Some(0.5), Some(0.4)]);
        assert_eq!(numbers(typed), [Some(0.25), Some(0.4)]);
    }
}
