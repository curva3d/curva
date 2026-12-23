//! Applying the edits a recipe made to the document: locks, layers, user text, parameters, groups,
//! selection and what is shown.

use super::group_runs;
use super::*;

impl<R: Recipe> RecipeCommand<R> {
    /// Applies the edits a recipe made, to the objects just added and to the ones it changed.
    pub(super) fn apply_edits(
        doc: &mut Document,
        added: &[u64],
        changed: &[u64],
        edits: Vec<Edit>,
    ) {
        for edit in edits {
            match edit {
                Edit::Lock(ids) => {
                    doc.lock(&ids);
                }
                Edit::UnlockAll => {
                    doc.unlock_all();
                }
                Edit::UserText(tags) => {
                    for (index, pairs) in tags {
                        if let Some(&id) = added.get(index) {
                            doc.add_user_text(id, &pairs);
                        }
                    }
                }
                Edit::WallPath(wall, path) => {
                    doc.edit_opo(wall, |o| {
                        o.inputs.insert(curva_document::opo::PATH.to_owned(), path);
                    });
                }
                Edit::LayerNew(path) => {
                    let layer = doc.layer_at_path(&path);
                    doc.move_to_layer(added, layer);
                }
                Edit::UserTextNew(key, value) => doc.set_user_text(added, &key, &value),
                Edit::RenameParameter(class, old, new) => {
                    let _ = doc.rename_custom_parameter(&class, &old, &new);
                }
                Edit::DeleteParameter(class, name) => {
                    doc.delete_custom_parameter(&class, &name);
                }
                Edit::DefineParameter(def) => {
                    // Refused names are caught by the command before it is made.
                    let _ = doc.define_custom_parameter(&def.class, def.parameter);
                }
                Edit::GroupNew(counts) => group_runs(doc, added, &counts),
                Edit::Group(ids) => {
                    doc.group(&ids);
                }
                Edit::Ungroup(ids) => {
                    doc.ungroup(&ids);
                }
                Edit::NameGroups(ids, name) => {
                    doc.name_groups(&ids, &name);
                }
                Edit::AddToGroup(ids, name) => {
                    doc.add_to_group(&ids, &name);
                }
                Edit::LeaveGroups(ids) => {
                    doc.remove_from_groups(&ids);
                }
                Edit::CopyOutOfGroups(ids) => {
                    let copies = doc.copy_out_of_groups(&ids);
                    doc.select(&copies);
                }
                Edit::Select(ids) => doc.select(&ids),
                Edit::SelectPieces => doc.select(&[changed, added].concat()),
                Edit::Show(ids) => {
                    doc.show(&ids);
                }
                Edit::SectionStyle(ids, style) => doc.set_section_style(&ids, style),
                Edit::LayerSectionStyle(layers, style) => {
                    for layer in layers {
                        doc.set_layer_section_style(layer, style.clone());
                    }
                }
                Edit::Purge(what) => {
                    doc.purge_with(what);
                }
            }
        }
    }
}
