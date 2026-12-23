//! Curva's own styles, and what each saved view keeps of its own (its style, layers, sun and
//! lock), kept in a `.3dm` file as document user text, as OPO types are (#988). Rhino has no
//! such things, so Rhino keeps the text and gives nothing back.

use crate::model::Model;

use curva_document::style::ViewStyle;
use curva_document::{Document, Layer, SavedView};

/// The key of a model style: this prefix and the style's name; the value its `.curvastyle` text.
pub(crate) const STYLE_KEY: &str = ".curva.style.";

/// The key of a view's style: this prefix and the view's name; the value the style's name.
pub(crate) const VIEW_STYLE_KEY: &str = ".curva.view-style.";

/// The key of a view's own layers, sun and lock: this prefix and the view's name.
pub(crate) const VIEW_EXTRAS_KEY: &str = ".curva.view-extras.";

/// The key of a named view's id, as this file's text: this prefix and the view's name. Its value is
/// the id, so a detail can find its view on the way back in, even when the name is taken.
pub(crate) const VIEW_ID_KEY: &str = ".curva.view-id.";

/// The key on a detail's frame of the id of the view it shows; the value is that id.
pub(crate) const DETAIL_VIEW_KEY: &str = ".curva.detail-view";

/// The key of the views' folders, one name to a line, empty folders too.
pub(crate) const VIEW_FOLDERS_KEY: &str = ".curva.view-folders";
/// The key of the clone folders, as versioned text ([`curva_document::Document::clone_folders_text`]).
pub(crate) const CLONE_FOLDERS_KEY: &str = ".curva.clone-folders";

/// Whether a document user text key is one of these, and so not kept as document text.
pub(crate) fn is_style_key(key: &str) -> bool {
    [
        STYLE_KEY,
        VIEW_STYLE_KEY,
        VIEW_EXTRAS_KEY,
        VIEW_ID_KEY,
        VIEW_FOLDERS_KEY,
        CLONE_FOLDERS_KEY,
    ]
    .iter()
    .any(|prefix| key.starts_with(prefix))
}

/// A view's own layers, sun and lock as text: hidden layers by name, since a file's layers get
/// new numbers when it opens.
fn extras_text(view: &SavedView, layers: &[Layer]) -> String {
    let mut out = format!("locked = {}\n", view.locked);
    out.push_str(&format!(
        "folder = {}\n",
        view.folder.as_deref().unwrap_or("")
    ));
    if let Some([compass, height]) = view.sun {
        out.push_str(&format!("sun = {compass} {height}\n"));
    }
    if let Some(hidden) = &view.hidden_layers {
        out.push_str("layers = own\n");
        for layer in layers.iter().filter(|l| hidden.contains(&l.id)) {
            out.push_str(&format!("hidden = {}\n", layer.name));
        }
    }
    out
}

/// Reads [`extras_text`] into `view`, finding hidden layers by name among `layers`. A line that
/// does not read is left out, as the rest of the view is.
fn read_extras(text: &str, layers: &[Layer], view: &mut SavedView) {
    let mut hidden = Vec::new();
    let mut own = false;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("locked = ") {
            view.locked = value == "true";
        } else if let Some(value) = line.strip_prefix("sun = ") {
            let angles: Vec<f64> = value.split(' ').filter_map(|v| v.parse().ok()).collect();
            if let [compass, height] = angles[..] {
                view.sun = Some([compass, height]);
            }
        } else if let Some(name) = line.strip_prefix("folder = ") {
            view.folder = (!name.is_empty()).then(|| name.to_owned());
        } else if line == "layers = own" {
            own = true;
        } else if let Some(name) = line.strip_prefix("hidden = ") {
            hidden.extend(layers.iter().filter(|l| l.name == name).map(|l| l.id));
        }
    }
    if own {
        view.hidden_layers = Some(hidden);
    }
}

/// The model's styles, and each saved view's style and own layers, sun and lock, added to the
/// file's document user text.
pub(crate) fn text_out(doc: &Document, model: &mut Model) {
    model
        .document_text
        .push((VIEW_FOLDERS_KEY.to_owned(), doc.view_folders().join("\n")));
    model
        .document_text
        .push((CLONE_FOLDERS_KEY.to_owned(), doc.clone_folders_text()));
    for style in doc.styles() {
        model
            .document_text
            .push((format!("{STYLE_KEY}{}", style.name), style.to_text()));
    }
    let layers = &doc.state().layers;
    for view in doc.views() {
        model
            .document_text
            .push((format!("{VIEW_ID_KEY}{}", view.name), view.id.to_string()));
        if let Some(style) = &view.style {
            model
                .document_text
                .push((format!("{VIEW_STYLE_KEY}{}", view.name), style.clone()));
        }
        model.document_text.push((
            format!("{VIEW_EXTRAS_KEY}{}", view.name),
            extras_text(view, layers),
        ));
    }
}

/// The styles and views' own settings a file carries, brought into `doc` once its views are. A
/// style whose name the model already has, or which is a built-in's, leaves the model's own as it
/// is.
pub(crate) fn text_in(model: &Model, doc: &mut Document) {
    for (key, text) in &model.document_text {
        if key == VIEW_FOLDERS_KEY {
            for name in text.lines().filter(|name| !name.trim().is_empty()) {
                let _ = doc.create_view_folder(name);
            }
        } else if key == CLONE_FOLDERS_KEY && !text.is_empty() {
            let _ = doc.set_clone_folders_text(text);
        }
    }
    for (key, text) in &model.document_text {
        let Some(name) = key.strip_prefix(STYLE_KEY) else {
            continue;
        };
        let mut style: ViewStyle = ViewStyle::from_text(text).style;
        style.name = name.to_owned();
        // A name taken or built in keeps what the model has.
        let _ = doc.save_style(style);
    }
    let layers = doc.state().layers.clone();
    for (key, text) in &model.document_text {
        if let Some(view) = key.strip_prefix(VIEW_STYLE_KEY)
            && let Some(mut saved) = doc.saved_view(view).cloned()
        {
            saved.style = Some(text.clone());
            doc.save_view(saved);
        } else if let Some(view) = key.strip_prefix(VIEW_EXTRAS_KEY)
            && let Some(mut saved) = doc.saved_view(view).cloned()
        {
            read_extras(text, &layers, &mut saved);
            doc.save_view(saved);
        }
    }
}

#[cfg(test)]
mod folder_tests {
    use super::*;
    use crate::export::export_document;
    use crate::import::open;

    fn plan(name: &str) -> SavedView {
        SavedView {
            id: 0,
            look: None,
            display: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10_000.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: None,
        }
    }

    /// A model with a layer, a view on it hiding that layer, in a folder, and a clone folder.
    fn model_with_folders() -> Document {
        let mut doc = Document::default();
        let hidden = doc.add_layer("Hidden".to_owned());
        let mut saved = plan("Plan");
        saved.hidden_layers = Some(vec![hidden]);
        doc.save_view(saved);
        let id = doc.saved_view("Plan").unwrap().id;
        assert!(doc.create_view_folder("Plans"));
        assert!(doc.move_view("Plan", Some("Plans")));
        doc.add_clone_folder("Floors", id, &[]).unwrap();
        doc
    }

    #[test]
    fn views_folders_and_clone_folders_survive_a_three_dm_round_trip() {
        let doc = model_with_folders();
        let (model, _) = export_document(&doc, None);
        let read_back = crate::read::read(&crate::write::write(&model)).unwrap();
        let (opened, _) = open(&read_back);
        assert_eq!(
            opened.saved_view("Plan").unwrap().folder.as_deref(),
            Some("Plans")
        );
        assert_eq!(opened.view_folders(), vec!["Plans".to_owned()]);
        let clones: Vec<&str> = opened
            .clone_folders()
            .iter()
            .map(|c| c.folder.as_str())
            .collect();
        assert_eq!(clones, vec!["Floors"]);
        let hidden = opened
            .state()
            .layers
            .iter()
            .find(|l| l.name == "Hidden")
            .unwrap()
            .id;
        assert_eq!(
            opened.saved_view("Plan").unwrap().hidden_layers,
            Some(vec![hidden])
        );
    }

    #[test]
    fn a_file_without_the_new_records_still_opens() {
        let doc = model_with_folders();
        let (mut model, _) = export_document(&doc, None);
        model
            .document_text
            .retain(|(key, _)| key != VIEW_FOLDERS_KEY && key != CLONE_FOLDERS_KEY);
        for (key, text) in &mut model.document_text {
            if key.starts_with(VIEW_EXTRAS_KEY) {
                *text = text
                    .lines()
                    .filter(|line| !line.starts_with("folder = "))
                    .collect::<Vec<_>>()
                    .join("\n");
            }
        }
        let read_back = crate::read::read(&crate::write::write(&model)).unwrap();
        let (opened, _) = open(&read_back);
        assert!(opened.saved_view("Plan").is_some());
        assert!(opened.clone_folders().is_empty());
        assert!(opened.saved_view("Plan").unwrap().hidden_layers.is_some());
    }
}

#[cfg(test)]
mod cut_tests {
    use super::*;
    use crate::export::export_document;
    use crate::import::open;
    use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
    use curva_kernel::Curve;

    #[test]
    fn a_cut_survives_a_three_dm_round_trip() {
        let mut doc = Document::default();
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [0.0, 0.0, 0.0],
                    [100.0, 0.0, 0.0],
                    [100.0, 100.0, 0.0],
                    [0.0, 100.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame,
            flipped: true,
            views: vec![ClipView::Viewport(0)],
            section: SectionFill::Solid([0.1, 0.2, 0.3]),
            hatch: None,
        });
        let (model, _) = export_document(&doc, None);
        let read_back = crate::read::read(&crate::write::write(&model)).unwrap();
        let (opened, _) = open(&read_back);
        let plane = opened
            .state()
            .clipping_planes
            .first()
            .expect("the cut comes back");
        assert!(plane.flipped, "it keeps the other side");
        assert_eq!(plane.views.len(), 1, "it still cuts one view");
        assert!(
            matches!(plane.section, SectionFill::Solid(c)
                if c.iter().zip([0.1_f32, 0.2, 0.3]).all(|(a, b)| (a - b).abs() < 1e-6)),
            "its fill: {:?}",
            plane.section
        );
        assert!(
            opened.state().object(plane.frame).is_some(),
            "its frame is there"
        );
    }
}
