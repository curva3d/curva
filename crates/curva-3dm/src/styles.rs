//! Curva's own styles, and the style each saved view uses, kept in a `.3dm` file as its document
//! user text, as OPO types are (#988). Rhino has no styles, so these are Curva's alone: Rhino
//! keeps the text and gives nothing back.

use crate::model::Model;
use curva_document::Document;
use curva_document::style::ViewStyle;

/// The key of a model style: this prefix and the style's name; the value its `.curvastyle` text.
pub(crate) const STYLE_KEY: &str = ".curva.style.";

/// The key of a view's style: this prefix and the view's name; the value the style's name.
pub(crate) const VIEW_STYLE_KEY: &str = ".curva.view-style.";

/// Whether a document user text key is one of these, and so not kept as document text.
pub(crate) fn is_style_key(key: &str) -> bool {
    key.starts_with(STYLE_KEY) || key.starts_with(VIEW_STYLE_KEY)
}

/// The model's styles and each saved view's style, added to the file's document user text.
pub(crate) fn text_out(doc: &Document, model: &mut Model) {
    for style in doc.styles() {
        model
            .document_text
            .push((format!("{STYLE_KEY}{}", style.name), style.to_text()));
    }
    for view in doc.views() {
        if let Some(style) = &view.style {
            model
                .document_text
                .push((format!("{VIEW_STYLE_KEY}{}", view.name), style.clone()));
        }
    }
}

/// The styles and view styles a file carries, brought into `doc` once its views are. A style
/// whose name the model already has, or which is a built-in's, leaves the model's own as it is.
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
    for (key, style) in &model.document_text {
        let Some(view) = key.strip_prefix(VIEW_STYLE_KEY) else {
            continue;
        };
        if let Some(mut saved) = doc.saved_view(view).cloned() {
            saved.style = Some(style.clone());
            doc.save_view(saved);
        }
    }
}
