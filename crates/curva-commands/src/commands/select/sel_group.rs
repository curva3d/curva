//! `SelGroup`: adds the members of the groups whose names match a typed name to the selection,
//! as Rhino 8's `-SelGroup` does (#851, measured 5 December 2026). Case counts; `*` stands for
//! any run of characters and `?` for any one. Hidden members are left out, as in Rhino, and so
//! are locked ones, which Rhino selected: Curva never selects a locked object. An unknown name,
//! or Enter, adds nothing and says nothing, as in Rhino.

use super::sel_name::wildcard;
use super::support::{adding, selectable_where};
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};
use std::collections::HashSet;

/// `SelGroup`.
#[derive(Default)]
pub struct SelGroup;

impl Recipe for SelGroup {
    const NAME: &'static str = "SelGroup";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::text("prompt.selgroup.name").optional()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(pattern) = cx.values.first().and_then(Value::text) else {
            return Ok(Made::default());
        };
        let state = cx.doc.state();
        let groups: HashSet<u64> = state
            .groups()
            .into_iter()
            .filter(|group| wildcard(pattern.trim(), &state.group_name(*group)))
            .collect();
        let found = selectable_where(cx.doc, |o| {
            o.group.is_some_and(|group| groups.contains(&group))
        });
        if found.is_empty() {
            return Ok(Made::default());
        }
        Ok(adding(cx.doc, found))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn sorted(mut ids: Vec<u64>) -> Vec<u64> {
        ids.sort_unstable();
        ids
    }

    /// Rhino 8's case (5 December 2026): groups Group01, Group02 and Group03, one renamed X851,
    /// one MixedCase851.
    fn scene(doc: &mut Document) -> [u64; 5] {
        let ids = [0.0, 1.0, 2.0, 3.0, 4.0]
            .map(|y| doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap()));
        doc.group(&ids[..2]);
        doc.group(&ids[2..3]);
        doc.group(&ids[3..4]);
        doc.name_groups(&ids[2..3], "X851");
        doc.name_groups(&ids[3..4], "MixedCase851");
        ids
    }

    #[test]
    fn names_match_with_their_case_and_wildcards() {
        let mut doc = Document::default();
        let [a, b, x, mixed, lone] = scene(&mut doc);
        doc.select(&[lone]);
        run(&mut doc, &["SelGroup", "Group01"]);
        assert_eq!(sorted(doc.selection()), sorted(vec![a, b, lone]));
        doc.select(&[]);
        run(&mut doc, &["SelGroup", "X85?"]);
        assert_eq!(doc.selection(), [x]);
        doc.select(&[]);
        run(&mut doc, &["SelGroup", "Mixed*"]);
        assert_eq!(doc.selection(), [mixed]);
        for typed in ["group01", "GROUP01", "mixedcase851", "mixed*", "Nothing"] {
            doc.select(&[]);
            let processor = run(&mut doc, &["SelGroup", typed]);
            assert!(doc.selection().is_empty(), "{typed}: {:?}", doc.selection());
            assert!(processor.log().is_empty(), "{typed}: {:?}", processor.log());
        }
    }

    #[test]
    fn hidden_and_locked_members_are_left_out() {
        let mut doc = Document::default();
        let [a, b, ..] = scene(&mut doc);
        doc.hide(&[a]);
        run(&mut doc, &["SelGroup", "Group01"]);
        assert_eq!(doc.selection(), [b]);
        doc.select(&[]);
        doc.show_all();
        doc.lock(&[b]);
        run(&mut doc, &["SelGroup", "Group01"]);
        assert_eq!(doc.selection(), [a]);
    }
}
