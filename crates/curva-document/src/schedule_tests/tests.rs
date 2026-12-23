use super::{OPENING_DEFAULT, chosen, types_of};

#[test]
fn the_default_openings_columns_are_in_the_list_and_keep_their_order() {
    let fields = chosen("doors", OPENING_DEFAULT);
    let keys: Vec<&str> = fields.iter().map(|field| field.key.as_ref()).collect();
    assert_eq!(keys, ["tag", "width", "height", "count"]);
}

#[test]
fn a_column_the_schedule_does_not_offer_is_left_out() {
    let fields = chosen("doors", "tag,volume,count");
    let keys: Vec<&str> = fields.iter().map(|field| field.key.as_ref()).collect();
    assert_eq!(keys, ["tag", "count"]);
}

#[test]
fn the_types_of_a_kind_are_read_from_its_pairs() {
    assert_eq!(types_of("Doors=door-single-swing"), ["door-single-swing"]);
}
