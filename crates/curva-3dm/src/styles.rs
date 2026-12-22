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

/// Whether a document user text key is one of these, and so not kept as document text.
pub(crate) fn is_style_key(key: &str) -> bool {
    [STYLE_KEY, VIEW_STYLE_KEY, VIEW_EXTRAS_KEY, VIEW_ID_KEY]
        .iter()
        .any(|prefix| key.starts_with(prefix))
}

/// A view's own layers, sun and lock as text: hidden layers by name, since a file's layers get
/// new numbers when it opens.
fn extras_text(view: &SavedView, layers: &[Layer]) -> String {
    let mut out = format!("locked = {}\n", view.locked);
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
