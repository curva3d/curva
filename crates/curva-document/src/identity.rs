//! An object's identity: its name, its tag and description, and whether it is load bearing. Each
//! has one place. The name is the object's own. The tag and the description are in its user text
//! under `TAG` and `DESCRIPTION`, where the field lookup and Table read them. Load bearing is the
//! OPO value `load_bearing` that IFC export reads. Setting any of them rebuilds nothing: none of
//! them changes geometry.

use std::sync::Arc;

use crate::Shape;

/// The user-text key of an object's tag, such as `W-01`.
pub const TAG: &str = "Tag";
/// The user-text key of an object's description.
pub const DESCRIPTION: &str = "Description";
/// The OPO value that says whether an object is load bearing.
pub const LOAD_BEARING: &str = "load_bearing";
/// The OPO types that have a load-bearing setting, as they are named in main. Columns, beams and
/// roofs join when their branches do.
pub const LOAD_BEARING_TYPES: &[&str] = &["IfcWall", "IfcSlab"];

impl crate::Document {
    /// Object `id`'s name, empty when it has none; `None` when there is no such object.
    #[must_use]
    pub fn identity_name(&self, id: u64) -> Option<&str> {
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| o.name.as_str())
    }

    /// Object `id`'s user text under `key` (`TAG` or `DESCRIPTION`), `None` when it has none.
    #[must_use]
    pub fn identity_user_text(&self, id: u64, key: &str) -> Option<&str> {
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.user_text.get(key).map(String::as_str))
    }

    /// Whether object `id` is load bearing, or `None` when its type has no such setting or it is
    /// not set.
    #[must_use]
    pub fn identity_load_bearing(&self, id: u64) -> Option<bool> {
        match &self.state.objects.iter().find(|o| o.id == id)?.shape {
            Shape::Opo(opo) if LOAD_BEARING_TYPES.contains(&opo.opo_type.as_str()) => {
                opo.values.get(LOAD_BEARING).and_then(|v| v.as_bool())
            }
            _ => None,
        }
    }

    /// Whether object `id`'s type has a load-bearing setting.
    #[must_use]
    pub fn has_load_bearing(&self, id: u64) -> bool {
        self.state.objects.iter().any(|o| {
            o.id == id
                && matches!(&o.shape, Shape::Opo(opo) if LOAD_BEARING_TYPES.contains(&opo.opo_type.as_str()))
        })
    }

    /// Names every one of `objects` `name`. One undo step is the caller's.
    pub fn set_identity_name(&mut self, objects: &[u64], name: &str) {
        for object in self
            .state
            .objects
            .iter_mut()
            .filter(|o| objects.contains(&o.id))
        {
            Arc::make_mut(object).name = name.to_owned();
        }
    }

    /// Sets user text `key` on every one of `objects` to `value`, or removes it when `value` is
    /// empty.
    pub fn set_identity_user_text(&mut self, objects: &[u64], key: &str, value: &str) {
        for object in self
            .state
            .objects
            .iter_mut()
            .filter(|o| objects.contains(&o.id))
        {
            let object = Arc::make_mut(object);
            if value.is_empty() {
                object.user_text.remove(key);
            } else {
                object.user_text.insert(key.to_owned(), value.to_owned());
            }
        }
    }

    /// Sets load bearing on every one of `objects` whose type has the setting. Writes the value
    /// without rebuilding the object, since it changes no geometry.
    pub fn set_identity_load_bearing(&mut self, objects: &[u64], flag: bool) {
        for object in self
            .state
            .objects
            .iter_mut()
            .filter(|o| objects.contains(&o.id))
        {
            let wanted = matches!(&object.shape, Shape::Opo(opo) if LOAD_BEARING_TYPES.contains(&opo.opo_type.as_str()));
            if !wanted {
                continue;
            }
            if let Shape::Opo(opo) = &mut Arc::make_mut(object).shape {
                opo.values.insert(LOAD_BEARING.to_owned(), flag.into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use curva_kernel::Body;

    #[test]
    fn name_tag_and_description_are_set_on_every_selected_object() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        let b = doc.add_body(Body::cuboid([5.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.set_identity_name(&[a, b], "Column");
        doc.set_identity_user_text(&[a, b], crate::identity::TAG, "C-01");
        doc.set_identity_user_text(&[a], crate::identity::DESCRIPTION, "Steel");
        assert_eq!(doc.identity_name(b), Some("Column"));
        assert_eq!(
            doc.identity_user_text(b, crate::identity::TAG),
            Some("C-01")
        );
        assert_eq!(
            doc.identity_user_text(b, crate::identity::DESCRIPTION),
            None
        );
        assert_eq!(
            doc.identity_user_text(a, crate::identity::DESCRIPTION),
            Some("Steel")
        );
    }

    #[test]
    fn an_empty_tag_removes_it() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.set_identity_user_text(&[a], crate::identity::TAG, "C-01");
        doc.set_identity_user_text(&[a], crate::identity::TAG, "");
        assert_eq!(doc.identity_user_text(a, crate::identity::TAG), None);
    }

    #[test]
    fn a_body_has_no_load_bearing_setting() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        assert!(!doc.has_load_bearing(a));
        doc.set_identity_load_bearing(&[a], true);
        assert_eq!(doc.identity_load_bearing(a), None);
    }
}
