//! The document's revision list: each revision has a number or letter, a date and a description,
//! and is either issued or not. An issued revision is locked: it cannot be renamed, changed or
//! removed. Clouds on sheets belong to a revision (step 2 of check/revisions).

use crate::Document;
use serde::{Deserialize, Serialize};

/// One revision in the document's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocRevision {
    /// The number or letter, such as `A` or `3`; unique in the list.
    pub number: String,
    /// The date it was made, as written.
    pub date: String,
    /// What changed.
    pub description: String,
    /// Whether it has been issued; an issued revision is locked. Files leave out `false`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub issued: bool,
}

/// Skips the default `false` when a revision is saved.
fn is_false(flag: &bool) -> bool {
    !*flag
}

impl Document {
    /// The revision list, oldest first.
    #[must_use]
    pub fn document_revisions(&self) -> &[DocRevision] {
        &self.state.document_revisions
    }

    /// Adds a revision to the end of the list. Refused, with the reason, when the number is empty
    /// or already used.
    ///
    /// # Errors
    /// Returns the plain-words reason when the number is empty or already in the list.
    pub fn add_document_revision(
        &mut self,
        number: &str,
        date: &str,
        description: &str,
    ) -> Result<(), String> {
        let number = number.trim();
        if number.is_empty() {
            return Err("A revision needs a number or a letter.".to_owned());
        }
        if self.state.document_revisions.iter().any(|r| r.number == number) {
            return Err(format!("Revision {number} is already in the list."));
        }
        self.state.document_revisions.push(DocRevision {
            number: number.to_owned(),
            date: date.trim().to_owned(),
            description: description.trim().to_owned(),
            issued: false,
        });
        Ok(())
    }

    /// Changes an unissued revision's date and description. Refused for an issued one, and for a
    /// number that is not in the list.
    ///
    /// # Errors
    /// Returns the plain-words reason when the revision is missing or issued.
    pub fn update_document_revision(
        &mut self,
        number: &str,
        date: &str,
        description: &str,
    ) -> Result<(), String> {
        let revision = self.unissued_revision_mut(number)?;
        revision.date = date.trim().to_owned();
        revision.description = description.trim().to_owned();
        Ok(())
    }

    /// Removes an unissued revision from the list. Refused for an issued one.
    ///
    /// # Errors
    /// Returns the plain-words reason when the revision is missing or issued.
    pub fn remove_document_revision(&mut self, number: &str) -> Result<(), String> {
        self.unissued_revision_mut(number)?;
        self.state
            .document_revisions
            .retain(|r| r.number != number.trim());
        Ok(())
    }

    /// Marks a revision issued or not. Issuing locks it; un-issuing unlocks it again.
    ///
    /// # Errors
    /// Returns the plain-words reason when the revision is not in the list.
    pub fn set_revision_issued(&mut self, number: &str, issued: bool) -> Result<(), String> {
        let revision = self
            .state
            .document_revisions
            .iter_mut()
            .find(|r| r.number == number.trim())
            .ok_or_else(|| format!("There is no revision {}.", number.trim()))?;
        revision.issued = issued;
        Ok(())
    }

    /// Whether the revision is in the list and issued.
    #[must_use]
    pub fn revision_is_issued(&self, number: &str) -> bool {
        self.state
            .document_revisions
            .iter()
            .any(|r| r.number == number.trim() && r.issued)
    }

    fn unissued_revision_mut(&mut self, number: &str) -> Result<&mut DocRevision, String> {
        let number = number.trim();
        let revision = self
            .state
            .document_revisions
            .iter_mut()
            .find(|r| r.number == number)
            .ok_or_else(|| format!("There is no revision {number}."))?;
        if revision.issued {
            return Err(format!("Revision {number} is issued and cannot be changed."));
        }
        Ok(revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revision_is_added_with_its_number_date_and_description() {
        let mut doc = Document::default();
        doc.add_document_revision(" A ", "2026-12-01", " First issue ")
            .unwrap();
        let list = doc.document_revisions();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].number, "A");
        assert_eq!(list[0].date, "2026-12-01");
        assert_eq!(list[0].description, "First issue");
        assert!(!list[0].issued);
    }

    #[test]
    fn an_empty_or_used_number_is_refused_with_the_reason() {
        let mut doc = Document::default();
        assert!(doc.add_document_revision("  ", "", "x").is_err());
        doc.add_document_revision("B", "", "").unwrap();
        let again = doc.add_document_revision("B", "", "").unwrap_err();
        assert_eq!(again, "Revision B is already in the list.");
    }

    #[test]
    fn an_issued_revision_is_locked_until_it_is_unissued() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "", "old").unwrap();
        doc.set_revision_issued("A", true).unwrap();
        assert!(doc.revision_is_issued("A"));
        assert!(doc.update_document_revision("A", "", "changed").is_err());
        assert!(doc.remove_document_revision("A").is_err());
        assert_eq!(doc.document_revisions()[0].description, "old");
        doc.set_revision_issued("A", false).unwrap();
        doc.update_document_revision("A", "", "changed").unwrap();
        assert_eq!(doc.document_revisions()[0].description, "changed");
        doc.remove_document_revision("A").unwrap();
        assert!(doc.document_revisions().is_empty());
    }

    #[test]
    fn a_missing_revision_is_named_in_the_reason() {
        let mut doc = Document::default();
        assert_eq!(
            doc.set_revision_issued("Z", true).unwrap_err(),
            "There is no revision Z."
        );
        assert_eq!(
            doc.remove_document_revision("Z").unwrap_err(),
            "There is no revision Z."
        );
    }

    #[test]
    fn an_unissued_flag_is_left_out_of_the_saved_revision() {
        let revision = DocRevision {
            number: "A".to_owned(),
            date: String::new(),
            description: String::new(),
            issued: false,
        };
        let text = serde_json::to_string(&revision).unwrap();
        assert!(!text.contains("issued"));
    }
}
