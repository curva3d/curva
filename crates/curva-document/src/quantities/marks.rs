//! Member marks: members of the same kind with the same profile and length share one mark, numbered
//! by kind in the order each first appears (`C1`, `C2` for columns, `B1` for beams). A mark is kept
//! as the user text `Mark`. Only `set_marks` changes marks, and only when it is asked to.

use crate::Document;

/// The user-text key a member's mark is kept under.
pub const MARK: &str = "Mark";

/// The marks of members given as (kind letter, key) pairs, in order. Members with the same kind and
/// key share a mark; each kind counts from 1 in the order its keys first appear.
#[must_use]
pub fn number_marks(members: &[(char, String)]) -> Vec<String> {
    let mut seen: Vec<(char, &str, String)> = Vec::new();
    let mut count: Vec<(char, usize)> = Vec::new();
    let mut out = Vec::with_capacity(members.len());
    for (kind, key) in members {
        let known = seen
            .iter()
            .find(|(k, s, _)| k == kind && *s == key.as_str())
            .map(|(_, _, mark)| mark.clone());
        let mark = match known {
            Some(mark) => mark,
            None => {
                let n = match count.iter_mut().find(|(k, _)| k == kind) {
                    Some(entry) => {
                        entry.1 += 1;
                        entry.1
                    }
                    None => {
                        count.push((*kind, 1));
                        1
                    }
                };
                let mark = format!("{kind}{n}");
                seen.push((*kind, key.as_str(), mark.clone()));
                mark
            }
        };
        out.push(mark);
    }
    out
}

impl Document {
    /// Sets each member's mark, as one undo step. Members not in `marks` keep theirs.
    pub fn set_marks(&mut self, marks: &[(u64, String)]) {
        let before = self.state.clone();
        for (id, mark) in marks {
            self.set_user_text(&[*id], MARK, mark);
        }
        if self.state != before {
            self.record_change(before);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::number_marks;

    #[test]
    fn equal_members_share_a_mark_and_each_kind_counts_from_one() {
        let members = [
            ('C', "rect|300|300|2700".to_owned()),
            ('C', "rect|300|300|2700".to_owned()),
            ('C', "rect|600|300|2700".to_owned()),
            ('B', "rect|300|500|6000".to_owned()),
        ];
        assert_eq!(number_marks(&members), ["C1", "C1", "C2", "B1"]);
    }
}
