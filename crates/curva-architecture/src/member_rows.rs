//! The member rows of several selected objects, as #1725's shared rows show them: the profile, the
//! height and each end's cut, each shown once when the members share it and as varying when they do
//! not. Each row can also be set for all the selected members, as one undo step. Only columns and
//! beams are members; a cut is for beams only, as `BeamCut` refuses a column.

use crate::member_cuts::{EndCut, clear_end_cut, set_end_cut};
use crate::members::BEAM_TYPE;
use curva_document::Document;
use curva_document::multi_edit::{Shared, shared};
use curva_document::opo::{COLUMN_TYPE, OpoObject, PATH};
use curva_kernel::Point;

/// The shared member rows of the selection. A row is `None` when no selected object has it.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberRows {
    /// The profile the members stand on: their own profile, or none for a library one.
    pub profile: Option<Shared<Option<u64>>>,
    /// The length of each member's path, in the model's unit.
    pub height: Option<Shared<f64>>,
    /// The cut at each end, as its kind word (`none`, `square`, `vertical` or `angle`), for beams.
    pub cuts: [Option<Shared<String>>; 2],
}

fn is_member(opo: &OpoObject) -> bool {
    opo.opo_type == COLUMN_TYPE || opo.opo_type == BEAM_TYPE
}

fn is_beam(opo: &OpoObject) -> bool {
    opo.opo_type == BEAM_TYPE
}

/// The two points of a member's path, when it has exactly two.
fn path_of(opo: &OpoObject) -> Option<[Point; 2]> {
    match opo.inputs.get(PATH).map(Vec::as_slice) {
        Some([a, b]) => Some([*a, *b]),
        _ => None,
    }
}

fn length(opo: &OpoObject) -> f64 {
    path_of(opo).map_or(0.0, |[a, b]| {
        ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
    })
}

fn cut_word(opo: &OpoObject, end: usize) -> String {
    let key = if end == 0 { "start_cut_kind" } else { "end_cut_kind" };
    opo.values
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or("none")
        .to_owned()
}

/// The shared member rows of the objects `ids`. Ids that are not members are left out; `None` when
/// none of them is a member.
#[must_use]
pub fn member_rows(doc: &Document, ids: &[u64]) -> Option<MemberRows> {
    let members: Vec<&OpoObject> = ids
        .iter()
        .filter_map(|id| doc.opo_object(*id))
        .filter(|opo| is_member(opo))
        .collect();
    if members.is_empty() {
        return None;
    }
    let beams: Vec<&OpoObject> = members.iter().copied().filter(|o| is_beam(o)).collect();
    Some(MemberRows {
        profile: shared(members.iter().map(|o| o.own_profile)),
        height: shared(members.iter().map(|o| length(o))),
        cuts: [0, 1].map(|end| shared(beams.iter().map(|o| cut_word(o, end)))),
    })
}

/// Sets the profile of each selected member, as one undo step. Returns how many members it set.
pub fn set_many_profile(doc: &mut Document, ids: &[u64], profile: Option<u64>) -> usize {
    let members: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| doc.opo_object(*id).is_some_and(is_member))
        .collect();
    doc.edit_opos(&members, |_, object| object.own_profile = profile);
    members.len()
}

/// Sets the cut at `end` of each selected beam, as one undo step, with `cut` or none to clear it.
/// Columns are left as they are. Returns how many beams it set.
pub fn set_many_end_cut(doc: &mut Document, ids: &[u64], end: usize, cut: Option<EndCut>) -> usize {
    let beams: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| doc.opo_object(*id).is_some_and(is_beam))
        .collect();
    doc.edit_opos(&beams, |_, object| match (cut, path_of(object)) {
        (Some(cut), Some(path)) => {
            set_end_cut(&mut object.values, &path, end, cut);
        }
        (None, _) => clear_end_cut(&mut object.values, end),
        (Some(_), None) => {}
    });
    beams.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::multi_edit::Shared;
    use curva_document::opo::OpoObject;

    fn column(doc: &mut Document, x: f64) -> u64 {
        doc.add_opo(
            OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![[x, 0.0, 0.0], [x, 0.0, 2700.0]]),
        )
    }

    fn beam(doc: &mut Document) -> u64 {
        doc.add_opo(
            OpoObject::new(BEAM_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        )
    }

    #[test]
    fn a_profile_set_for_all_shows_once_and_one_undo_restores_it() {
        let mut doc = Document::default();
        let a = column(&mut doc, 0.0);
        let b = column(&mut doc, 3000.0);
        assert_eq!(set_many_profile(&mut doc, &[a, b], Some(7)), 2);
        let rows = member_rows(&doc, &[a, b]).expect("members");
        assert_eq!(rows.profile, Some(Shared::Same(Some(7))));
        doc.undo();
        let rows = member_rows(&doc, &[a, b]).expect("members");
        assert_eq!(rows.profile, Some(Shared::Same(None)));
    }

    #[test]
    fn heights_that_differ_vary_and_a_cut_is_set_on_beams_only() {
        let mut doc = Document::default();
        let c = column(&mut doc, 0.0);
        let b = beam(&mut doc);
        let rows = member_rows(&doc, &[c, b]).expect("members");
        assert_eq!(rows.height, Some(Shared::Varies), "a 2.7 m column and a 6 m beam differ");
        assert_eq!(set_many_end_cut(&mut doc, &[c, b], 0, Some(EndCut::Square)), 1);
        let rows = member_rows(&doc, &[c, b]).expect("members");
        assert_eq!(rows.cuts[0], Some(Shared::Same("square".to_owned())));
        assert!(!doc.opo_object(c).expect("the column").values.contains_key("start_cut"));
    }
}
