//! `SelName`, as in Rhino: selects the objects whose name matches, whatever its case, with `*` for
//! any run of letters and `?` for any one (#743).

use super::support::add_to_selection;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Request, Step};
use curva_document::Document;

/// Whether `name` matches `pattern`, whatever their case: `*` stands for any run of characters,
/// `?` for any one.
pub(crate) fn matches(pattern: &str, name: &str) -> bool {
    wildcard(&pattern.to_lowercase(), &name.to_lowercase())
}

/// Whether `name` matches `pattern`, case and all, as Rhino's SelGroup matches group names: `*`
/// stands for any run of characters, `?` for any one.
pub(crate) fn wildcard(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    // `ok[j]`: whether the pattern so far matches the first `j` characters of the name.
    let mut ok = vec![false; n.len() + 1];
    ok[0] = true;
    for c in &p {
        let mut next = vec![false; n.len() + 1];
        if *c == '*' {
            let mut any = false;
            for j in 0..=n.len() {
                any |= ok[j];
                next[j] = any;
            }
        } else {
            for j in 1..=n.len() {
                next[j] = ok[j - 1] && (*c == '?' || *c == n[j - 1]);
            }
        }
        ok = next;
    }
    ok[n.len()]
}

/// The running command.
#[derive(Default)]
pub struct SelName;

impl Command for SelName {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.selname.name", Kind::Path)),
            Some(Answer::Path(name)) => {
                let open: std::collections::BTreeSet<u64> = doc.selectable().into_iter().collect();
                let found: Vec<u64> = doc
                    .state()
                    .objects
                    .iter()
                    .filter(|o| open.contains(&o.id) && matches(&name, &o.name))
                    .map(|o| o.id)
                    .collect();
                // Added to the selection, as Rhino's SelName kept a point selected (#851).
                add_to_selection(doc, found)
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn wildcards_match_as_in_rhino() {
        assert!(super::matches("al*", "Alpha"));
        assert!(super::matches("*ph?", "alpha"));
        assert!(super::matches("*", ""));
        assert!(!super::matches("al*", "beta"));
        assert!(!super::matches("a?", "abc"));
    }

    #[test]
    fn it_finds_a_name_whatever_its_case() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.rename(&[a], "Beam");
        run(&mut doc, &["selname", "beam"]);
        assert_eq!(doc.selection(), [a]);
    }

    #[test]
    fn it_adds_to_the_selection_as_in_rhino() {
        // Rhino 8's -SelName kept a point selected (5 December 2026, #851).
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.rename(&[a], "Beam");
        doc.select(&[b]);
        run(&mut doc, &["selname", "beam"]);
        assert_eq!(doc.selection(), [a, b]);
    }
}
