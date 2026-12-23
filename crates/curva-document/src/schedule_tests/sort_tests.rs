use super::{Field, compare_cells, sort_rows};
use crate::annotation::TextAlign;
use std::borrow::Cow;

static AREA: Field = Field {
    key: Cow::Borrowed("area"),
    title: Cow::Borrowed("Area (m2)"),
    align: TextAlign::Right,
};

#[test]
fn numbers_compare_by_their_value_not_their_text() {
    assert_eq!(compare_cells("9", "10"), std::cmp::Ordering::Less);
    assert_eq!(compare_cells("abc", "abd"), std::cmp::Ordering::Less);
}

#[test]
fn rows_sort_by_the_chosen_column_and_keep_equal_rows_in_order() {
    let mut rows = vec![
        vec!["12.00".to_owned(), "a".to_owned()],
        vec!["4.00".to_owned(), "b".to_owned()],
        vec!["12.00".to_owned(), "c".to_owned()],
    ];
    sort_rows(
        &mut rows,
        &[
            &AREA,
            &Field {
                key: Cow::Borrowed("name"),
                title: Cow::Borrowed("Name"),
                align: TextAlign::Left,
            },
        ],
        "area",
    );
    let order: Vec<&str> = rows.iter().map(|row| row[1].as_str()).collect();
    assert_eq!(order, ["b", "a", "c"]);
}
