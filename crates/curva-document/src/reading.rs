//! Reading a model file: each object on its own when the whole file will not read, and the
//! fields a newer Curva wrote that this one does not know.

use super::{FileContents, FileError, Object};
use serde::Deserialize;

/// The file's contents. Read whole when it can be; otherwise each object is read on its own, and
/// one that cannot be read is left out and named, so the rest of the model still opens.
pub(crate) fn read_contents(
    file: &mut serde_json::Value,
) -> Result<(FileContents, Vec<String>, Vec<String>), FileError> {
    let mut unknown = Vec::new();
    if let Ok(contents) = read_noticing(file, &mut unknown) {
        return Ok((contents, Vec::new(), unknown));
    }
    let skipped = drop_unreadable_objects(file);
    unknown.clear();
    let contents = read_noticing(file, &mut unknown).map_err(|e| FileError(e.to_string()))?;
    Ok((contents, skipped, unknown))
}

/// Reads the file, noting each field that Curva does not know (one from a newer version): kept
/// aside on opening, so the first save can say so.
fn read_noticing(
    file: &serde_json::Value,
    unknown: &mut Vec<String>,
) -> Result<FileContents, serde_json::Error> {
    serde_ignored::deserialize(file, |path| unknown.push(path.to_string()))
}

/// Takes out of the file each object that cannot be read, and says what it was.
fn drop_unreadable_objects(file: &mut serde_json::Value) -> Vec<String> {
    let Some(objects) = file
        .pointer_mut("/state/objects")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return Vec::new();
    };
    let mut skipped = Vec::new();
    objects.retain(|value| match Object::deserialize(value) {
        Ok(_) => true,
        Err(error) => {
            skipped.push(describe_unreadable(value, &error.to_string()));
            false
        }
    });
    skipped
}

/// An object's kind, layer and id as the file gives them, with the reason it could not be read.
fn describe_unreadable(value: &serde_json::Value, reason: &str) -> String {
    let kind = match value.get("shape") {
        Some(serde_json::Value::String(name)) => name.clone(),
        Some(serde_json::Value::Object(map)) => map.keys().next().cloned().unwrap_or_default(),
        _ => "unknown".to_owned(),
    };
    let text = |key: &str| {
        value
            .get(key)
            .map_or_else(|| "?".to_owned(), ToString::to_string)
    };
    format!(
        "{kind} on layer {}, id {}: {reason}",
        text("layer"),
        text("id")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, FORMAT};
    use curva_kernel::Curve;

    fn line(x: f64) -> Curve {
        Curve::line([0.0; 3], [x, 0.0, 0.0]).unwrap()
    }

    /// A file with one object it cannot read opens with the others, and names that one; a save
    /// after that clears the list.
    #[test]
    fn a_damaged_object_is_left_out_and_named_and_the_rest_open() {
        let folder = std::env::temp_dir().join(format!("curva-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut doc = Document::default();
        doc.add(line(10.0));
        doc.add(line(20.0));
        let contents = FileContents {
            format: FORMAT.to_owned(),
            version: crate::migrate::CURRENT,
            state: doc.state().clone(),
            views: Vec::new(),
            cplanes: Vec::new(),
            styles: Vec::new(),
        };
        let mut json = serde_json::to_value(&contents).unwrap();
        json["state"]["objects"][1]["id"] = serde_json::json!("not a number");
        let damaged = folder.join("damaged.curva");
        std::fs::write(&damaged, json.to_string()).unwrap();

        let mut opened = Document::open(&damaged).unwrap();
        assert_eq!(opened.state().objects.len(), 1);
        let skipped = opened.skipped_on_open();
        assert_eq!(skipped.len(), 1, "{skipped:?}");
        assert!(skipped[0].contains("layer 0"), "{skipped:?}");
        assert!(skipped[0].contains("\"not a number\""), "{skipped:?}");

        opened.save(&folder.join("saved.curva")).unwrap();
        assert!(opened.skipped_on_open().is_empty());
        assert!(!opened.left_out_on_open());
    }

    /// A field from a newer Curva is noted on opening, and a save after that clears the note.
    #[test]
    fn a_field_from_a_newer_curva_is_noted_on_opening_and_cleared_by_a_save() {
        let folder = std::env::temp_dir().join(format!("curva-newer-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut doc = Document::default();
        doc.add(line(10.0));
        let contents = FileContents {
            format: FORMAT.to_owned(),
            version: crate::migrate::CURRENT,
            state: doc.state().clone(),
            views: Vec::new(),
            cplanes: Vec::new(),
            styles: Vec::new(),
        };
        let mut json = serde_json::to_value(&contents).unwrap();
        json["state"]["future_field"] = serde_json::json!(7);
        let newer = folder.join("newer.curva");
        std::fs::write(&newer, json.to_string()).unwrap();

        let mut opened = Document::open(&newer).unwrap();
        assert_eq!(opened.state().objects.len(), 1);
        assert!(opened.skipped_on_open().is_empty());
        assert_eq!(
            opened.unknown_on_open().len(),
            1,
            "{:?}",
            opened.unknown_on_open()
        );
        assert!(opened.unknown_on_open()[0].contains("future_field"));
        assert!(opened.left_out_on_open());

        opened.save(&folder.join("saved.curva")).unwrap();
        assert!(opened.unknown_on_open().is_empty());
        assert!(!opened.left_out_on_open());
    }
}
