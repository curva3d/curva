use super::{Entry, View, chosen, joined};

fn entry(level: &str, style: &str) -> Entry {
    Entry {
        name: String::new(),
        level: level.to_owned(),
        style: style.to_owned(),
        cells: vec![style.to_owned(), "1".to_owned()],
    }
}

#[test]
fn a_level_filter_lists_only_that_level_and_joins_rows_of_one_style() {
    let fields = chosen("doors", "style,count");
    let entries = vec![
        entry("L1", "S1"),
        entry("L1", "S1"),
        entry("L2", "S1"),
        entry("L1", "S2"),
    ];
    let rows = joined(
        &fields,
        entries,
        &View {
            level: "L1",
            group: "",
            sort: "",
        },
    );
    let cells: Vec<Vec<String>> = rows.into_iter().map(|(_, cells)| cells).collect();
    assert_eq!(
        cells,
        vec![
            vec!["S1".to_owned(), "2".to_owned()],
            vec!["S2".to_owned(), "1".to_owned()],
        ]
    );
}

#[test]
fn grouping_by_style_keeps_two_styles_apart_even_when_the_shown_columns_match() {
    let fields = chosen("doors", "count");
    let entries = vec![entry("L1", "S1"), entry("L1", "S2"), entry("L1", "S1")];
    let rows = joined(
        &fields,
        entries,
        &View {
            level: "",
            group: "style",
            sort: "",
        },
    );
    let groups: Vec<(String, String)> = rows
        .into_iter()
        .map(|(group, cells)| (group, cells[0].clone()))
        .collect();
    assert_eq!(
        groups,
        vec![
            ("S1".to_owned(), "2".to_owned()),
            ("S2".to_owned(), "1".to_owned())
        ]
    );
}
