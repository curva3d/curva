//! A column's or beam's profile in Properties: the library's profiles and the document's own
//! profiles (`own_profiles`) in one list, as the Profile option of `Column` and `Beam` lists them.
//! Choosing one is one undo step. An own profile, once chosen, is the member's section until a
//! library profile is chosen again.

use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE, PROFILES};
use curva_document::Document;
use curva_document::opo::OpoObject;
use serde_json::{Value, json};

/// A choice: a library profile's name (no own profile), or an own profile's name and id.
pub(crate) type Choice = (String, Option<u64>);

/// Whether the object is a column or a beam, the members whose profile this lists.
pub(crate) fn is_member(opo: &OpoObject) -> bool {
    opo.opo_type == COLUMN_TYPE || opo.opo_type == BEAM_TYPE
}

/// The choices: the library's profiles first, then the document's own profiles by name.
pub(crate) fn choices(doc: &Document) -> Vec<Choice> {
    PROFILES
        .iter()
        .map(|(name, _)| ((*name).to_owned(), None))
        .chain(
            doc.own_profiles()
                .iter()
                .map(|profile| (profile.name.clone(), Some(profile.id))),
        )
        .collect()
}

/// The name shown for the member's profile: its own profile's name when it has one, else the
/// name of its library profile (`Rectangle` when its kind is none the library has).
pub(crate) fn shown(doc: &Document, opo: &OpoObject) -> String {
    if let Some(own) = opo.own_profile.and_then(|id| doc.own_profile(id)) {
        return own.name.clone();
    }
    let kind = opo
        .values
        .get("profile_kind")
        .and_then(Value::as_str)
        .unwrap_or("rectangle");
    PROFILES
        .iter()
        .find(|(_, opo_name)| *opo_name == kind)
        .map_or("Rectangle", |(name, _)| *name)
        .to_owned()
}

/// Makes the member `id` take `choice`, as one undo step: its own profile, or a library profile
/// whose kind goes into its values.
pub(crate) fn choose(doc: &mut Document, id: u64, choice: &Choice) {
    let (name, own) = choice;
    let library = match own {
        Some(_) => None,
        None => PROFILES
            .iter()
            .find(|(library, _)| *library == name.as_str())
            .map(|(_, kind)| *kind),
    };
    doc.change_opo_by_user(id, |object| {
        object.own_profile = *own;
        if let Some(kind) = library {
            object.values.insert("profile_kind".to_owned(), json!(kind));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_kind_shows_its_library_name_and_no_own_profile_is_listed() {
        // Hand-worked: no own profile in the document, so the list is the five library profiles.
        let doc = Document::default();
        let mut column = OpoObject::new(COLUMN_TYPE);
        column
            .values
            .insert("profile_kind".to_owned(), json!("i_section"));
        assert_eq!(shown(&doc, &column), "IBeam");
        assert_eq!(choices(&doc).len(), PROFILES.len());
        assert!(choices(&doc).iter().all(|(_, own)| own.is_none()));
    }
}
