use super::write_beside;
use curva_document::drawing::Page;
use curva_document::formats::{PageInfo, PageWriter};
use std::path::Path;

/// Writes each page as its own PDF in `folder`, named as in `names`, a name repeated getting a
/// number after it, and titled as in `info` with that name after it. Returns how many were written, or the first error.
pub(super) fn write_each_sheet(
    write: PageWriter,
    names: &[String],
    pages: &[Page],
    folder: &str,
    info: &PageInfo,
) -> Result<usize, String> {
    let folder = Path::new(folder);
    let mut used: Vec<String> = Vec::new();
    for (name, page) in names.iter().zip(pages) {
        let name = unused_name(name, &used);
        let file = folder.join(format!("{name}.pdf"));
        let shown = file.display().to_string();
        let title = [info.title.as_str(), name.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let info = PageInfo {
            title,
            ..info.clone()
        };
        write_beside(write, std::slice::from_ref(page), &file, &shown, &info)?;
        used.push(name);
    }
    Ok(used.len())
}

/// `name`, or `name 2`, `name 3` and so on when it is taken already.
/// Capitals make no difference, as in a Windows folder.
pub(super) fn unused_name(name: &str, used: &[String]) -> String {
    let taken = |name: &str| used.iter().any(|u| u.to_lowercase() == name.to_lowercase());
    if !taken(name) {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_default()
}

/// A sheet's file name: its number and its name joined by a space, or `fallback` when both are empty. A character a file
/// name cannot hold, or a control character, becomes a dash; trailing dots and spaces are dropped, as Windows drops them.
pub(super) fn file_name_of(number: &str, name: &str, fallback: &str) -> String {
    let parts: Vec<&str> = [number, name]
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let joined = if parts.is_empty() {
        fallback.to_owned()
    } else {
        parts.join(" ")
    };
    let clean: String = joined
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = clean.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        String::from("sheet")
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
mod name_tests {
    use super::{unused_name, write_each_sheet};
    use curva_document::{
        drawing::Page,
        formats::{Done, PageInfo},
    };

    /// Reports what it was told about the file instead of writing it.
    fn told(_: &[Page], _: &std::path::Path, _: &str, info: &PageInfo) -> Result<Done, String> {
        Err(format!("{}|{}|{}", info.title, info.author, info.subject))
    }

    #[test]
    fn a_file_for_each_sheet_says_the_project_and_the_sheet() {
        let info = PageInfo {
            title: "Harbour Library".to_owned(),
            author: "Studio".to_owned(),
            subject: "Tender".to_owned(),
        };
        let pages = [Page {
            name: "A-101 Plan".to_owned(),
            size: [420.0, 297.0],
            marks: Vec::new(),
        }];
        let name = ["A-101 Plan".to_owned()];
        let said = |info: &PageInfo| write_each_sheet(told, &name, &pages, ".", info).unwrap_err();
        assert_eq!(said(&info), "Harbour Library, A-101 Plan|Studio|Tender");
        assert_eq!(said(&PageInfo::default()), "A-101 Plan||");
    }

    #[test]
    fn a_repeated_sheet_name_gets_a_number_after_it() {
        assert_eq!(unused_name("A-101 Plan", &[]), "A-101 Plan");
        let used = vec!["A-101 Plan".to_owned()];
        assert_eq!(unused_name("A-101 Plan", &used), "A-101 Plan 2");
        assert_eq!(unused_name("a-101 plan", &used), "a-101 plan 2");
    }
}

#[cfg(test)]
mod set_tests {
    use super::{file_name_of, unused_name};

    #[test]
    fn a_sheet_file_is_named_by_its_number_and_name() {
        assert_eq!(
            file_name_of("A-101", "Plan Level 0", "Sheet 1"),
            "A-101 Plan Level 0"
        );
        assert_eq!(file_name_of("", "Plan Level 0", "Sheet 1"), "Plan Level 0");
        assert_eq!(file_name_of("", "", "Sheet 1"), "Sheet 1");
        assert_eq!(file_name_of("  A-101 ", " Plan ", "x"), "A-101 Plan");
    }

    #[test]
    fn characters_a_file_name_cannot_hold_become_dashes() {
        assert_eq!(
            file_name_of("A/101", "Plan: Level 0?", "x"),
            "A-101 Plan- Level 0-"
        );
        assert_eq!(file_name_of("", "a|b\"c<d>e*f\\g", "x"), "a-b-c-d-e-f-g");
        assert_eq!(file_name_of("", "Plan\tLevel", "x"), "Plan-Level");
        assert_eq!(file_name_of("", "Notes...", "x"), "Notes");
        assert_eq!(file_name_of("", "...", "x"), "sheet");
    }

    #[test]
    fn a_clashing_sheet_name_takes_a_numeric_suffix() {
        let first = file_name_of("A-101", "Plan", "x");
        let used = vec![first.clone()];
        assert_eq!(
            unused_name(&file_name_of("A-101", "plan", "x"), &used),
            "A-101 plan 2"
        );
        let used = vec![first, "A-101 Plan 2".to_owned()];
        assert_eq!(unused_name("A-101 Plan", &used), "A-101 Plan 3");
    }
}
