//! The custom parameter definitions of an imported file, merged into the open model's.

use super::Report;
use crate::model::Model;
use crate::own_record::{PARAMETERS_KEY, parameters_from_text};
use curva_document::State;
use curva_document::parameters::{Rename, merge};

/// Merges the file's parameter definitions into the model's, as the import of a file into an open
/// model does: the same definition stays one, and a parameter of another kind under the same name
/// comes in renamed, with a note in the report. A file without the entry adds none, and the model's
/// definitions stay as they are. The entry is not shown as document text.
pub(super) fn parameters_in(model: &Model, state: &mut State, report: &mut Report) -> Vec<Rename> {
    let has_entry = model
        .document_text
        .iter()
        .any(|(key, _)| key == PARAMETERS_KEY);
    let incoming = if has_entry {
        parameters_from_text(&model.document_text)
    } else {
        Vec::new()
    };
    state.document_text.remove(PARAMETERS_KEY);
    let renames = merge(&mut state.custom_parameters, incoming);
    for rename in &renames {
        report.notes.push(format!(
            "{} already has a parameter {} of another kind: the file's one is {}",
            rename.class, rename.from, rename.to
        ));
    }
    renames
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::State;
    use curva_document::parameters::{CustomDef, ParamType, Parameter};

    fn def(class: &str, name: &str, kind: ParamType, default: &str) -> CustomDef {
        CustomDef {
            class: class.to_owned(),
            parameter: Parameter::new(name, kind, default).unwrap(),
        }
    }

    /// A file's definitions, as its own entry holds them.
    fn file_with(defs: &[CustomDef]) -> Model {
        let json = crate::own_record::parameters_text(defs).unwrap();
        Model {
            document_text: vec![json],
            ..Model::default()
        }
    }

    #[test]
    fn an_import_into_an_open_model_merges_its_definitions() {
        let mut state = State {
            custom_parameters: vec![def("IfcWall", "Fire rating", ParamType::Text, "A")],
            ..State::default()
        };
        let model = file_with(&[
            def("IfcWall", "Fire rating", ParamType::Number, "0"),
            def("IfcWall", "Sill", ParamType::Number, "0"),
        ]);
        let mut report = Report::default();
        let renames = parameters_in(&model, &mut state, &mut report);
        assert_eq!(renames.len(), 1);
        assert_eq!(renames[0].to, "Fire rating 2");
        assert_eq!(state.custom_parameters.len(), 3);
        assert_eq!(report.notes.len(), 1);
        assert!(
            report.notes[0].contains("Fire rating 2"),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_file_without_the_entry_leaves_the_open_models_definitions_alone() {
        let mut state = State {
            custom_parameters: vec![def("IfcWall", "Fire rating", ParamType::Text, "A")],
            ..State::default()
        };
        let mut report = Report::default();
        let renames = parameters_in(&Model::default(), &mut state, &mut report);
        assert!(renames.is_empty());
        assert_eq!(state.custom_parameters.len(), 1);
        assert!(report.notes.is_empty());
    }
}
