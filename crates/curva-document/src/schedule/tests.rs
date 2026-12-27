use super::{
    FIELDS_KEY, HEADING_KEY, KINDS_KEY, NUMBER_KEY, SCHEDULE_KEY, Settings, TABLE_KEY, View,
    builds_on_this_thread, chosen, compare_cells, lines, numbering, renumbering, table_csv,
    types_of, words,
};
use crate::annotation::{Annotation, Text, TextAlign};
use crate::opo::{OpoObject, PATH};
use crate::{Document, Shape};
use curva_kernel::Curve;

/// Places a table of `schedule` for `kinds` with `list` as its columns, marked as a table.
fn place_table(doc: &mut Document, kinds: &str, schedule: &str, list: &str) -> u64 {
    let style = doc.current_annotation_style();
    let id = doc.add_shape(Shape::Annotation(Annotation::Text(Text {
        content: String::new(),
        origin: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 250.0,
        font: None,
        align: TextAlign::Left,
        style,
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
    })));
    doc.set_user_text(&[id], TABLE_KEY, "1");
    doc.set_user_text(&[id], SCHEDULE_KEY, schedule);
    doc.set_user_text(&[id], KINDS_KEY, kinds);
    doc.set_user_text(&[id], FIELDS_KEY, list);
    doc.set_user_text(&[id], HEADING_KEY, "1");
    id
}

/// Adds a 3 m high wall along x, `length` mm long, and returns its id.
fn add_wall(doc: &mut Document, length: f64) -> u64 {
    let mut wall = OpoObject::new("IfcWall");
    wall.values
        .insert("unconnected_height".to_owned(), serde_json::json!(3.0));
    wall.inputs
        .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]);
    doc.add_opo(wall)
}

/// The text of the table `id`, or nothing when it is not a text.
fn content_of(doc: &Document, id: u64) -> String {
    doc.state()
        .objects
        .iter()
        .find(|object| object.id == id)
        .and_then(|object| match &object.shape {
            Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The number an object is given, if it has one.
fn number_of(doc: &Document, id: u64) -> Option<String> {
    doc.state()
        .objects
        .iter()
        .find(|object| object.id == id)
        .and_then(|object| object.user_text.get(NUMBER_KEY).cloned())
}

#[test]
fn a_changed_wall_changes_its_row_of_the_table() {
    let mut doc = Document::default();
    let wall = add_wall(&mut doc, 3000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    let length_of = |doc: &Document| {
        content_of(doc, table)
            .lines()
            .nth(1)
            .and_then(|row| row.split('\t').nth(1).map(str::to_owned))
    };
    assert_eq!(length_of(&doc).as_deref(), Some("3.000"));
    doc.edit_opo(wall, |opo| {
        opo.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    });
    assert_eq!(length_of(&doc).as_deref(), Some("4.000"));
}

#[test]
fn the_csv_has_the_drawn_cells_and_leaves_the_totals_line_out() {
    let mut doc = Document::default();
    add_wall(&mut doc, 3000.0);
    add_wall(&mut doc, 4000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    let marks = doc
        .state()
        .objects
        .iter()
        .find(|object| object.id == table)
        .map(|object| object.user_text.clone())
        .unwrap_or_default();
    let csv = table_csv(&doc, &marks).unwrap_or_default();
    let drawn = content_of(&doc, table);
    let drawn_lines: Vec<&str> = drawn.lines().collect();
    let kept = &drawn_lines[..drawn_lines.len() - 1];
    let expected: Vec<String> = kept.iter().map(|line| line.replace('\t', ",")).collect();
    assert_eq!(csv, expected.join("\r\n"));
    assert!(csv.starts_with("Name,Length (m),Count\r\n"));
}

#[test]
fn numbering_a_table_is_one_undo_step() {
    let mut doc = Document::default();
    let first = add_wall(&mut doc, 3000.0);
    let second = add_wall(&mut doc, 4000.0);
    let before = doc.state().clone();
    for (id, number) in numbering(&doc, "WL", &["IfcWall"]) {
        doc.set_user_text(&[id], NUMBER_KEY, &number);
    }
    doc.record_change(before);
    assert_eq!(number_of(&doc, first).as_deref(), Some("WL01"));
    assert_eq!(number_of(&doc, second).as_deref(), Some("WL02"));
    assert!(doc.undo());
    assert_eq!(number_of(&doc, first), None);
    assert_eq!(number_of(&doc, second), None);
}

#[test]
fn numbering_keeps_the_numbers_given_and_continues_after_them() {
    let mut doc = Document::default();
    let given = add_wall(&mut doc, 3000.0);
    let blank = add_wall(&mut doc, 4000.0);
    doc.set_user_text(&[given], NUMBER_KEY, "WL05");
    assert_eq!(
        numbering(&doc, "WL", &["IfcWall"]),
        vec![(blank, "WL06".to_owned())]
    );
}

#[test]
fn the_settings_of_a_table_are_read_from_its_marks() {
    let mut doc = Document::default();
    let table = place_table(&mut doc, "Doors=door-single-swing", "doors", "name,count");
    let marks = doc
        .state()
        .objects
        .iter()
        .find(|object| object.id == table)
        .map(|object| object.user_text.clone())
        .unwrap_or_default();
    let settings = Settings::of(&marks).expect("a table names its schedule");
    assert_eq!(settings.schedule, "doors");
    assert_eq!(settings.list, "name,count");
    assert!(settings.totals);
    let table_lines = lines(&doc, &settings);
    assert_eq!((table_lines.heading_rows, table_lines.total_rows), (1, 0));
}

#[test]
fn the_default_openings_columns_are_in_the_list_and_keep_their_order() {
    let fields = chosen("doors", super::OPENING_DEFAULT);
    let keys: Vec<&str> = fields.iter().map(|field| field.key).collect();
    assert_eq!(keys, ["name", "number", "width", "height", "count"]);
}

#[test]
fn a_column_the_schedule_does_not_offer_is_left_out() {
    let fields = chosen("doors", "name,volume,count");
    let keys: Vec<&str> = fields.iter().map(|field| field.key).collect();
    assert_eq!(keys, ["name", "count"]);
}

#[test]
fn the_types_of_a_kind_are_read_from_its_pairs() {
    assert_eq!(types_of("Doors=door-single-swing"), ["door-single-swing"]);
}

#[test]
fn numbers_compare_by_their_value_not_their_text() {
    assert_eq!(compare_cells("9", "10"), std::cmp::Ordering::Less);
    assert_eq!(compare_cells("abc", "abd"), std::cmp::Ordering::Less);
}

#[test]
fn an_empty_model_has_only_its_heading_and_no_totals() {
    let doc = Document::default();
    let (text, heading, totals) = words(
        &doc,
        "",
        "doors",
        super::OPENING_DEFAULT,
        true,
        true,
        &View::default(),
    );
    assert_eq!(text, "Name\tNumber\tWidth (mm)\tHeight (mm)\tCount");
    assert_eq!((heading, totals), (1, 0));
}

/// Adds a 3 m high wall from `from` to `to` in plan, and returns its id.
fn add_wall_from(doc: &mut Document, from: [f64; 2], to: [f64; 2]) -> u64 {
    let mut wall = OpoObject::new("IfcWall");
    wall.values
        .insert("unconnected_height".to_owned(), serde_json::json!(3.0));
    wall.inputs.insert(
        PATH.to_owned(),
        vec![[from[0], from[1], 0.0], [to[0], to[1], 0.0]],
    );
    doc.add_opo(wall)
}

#[test]
fn a_batch_of_wall_edits_refreshes_the_tables_once_and_a_curve_not_at_all() {
    let mut doc = Document::default();
    let first = add_wall(&mut doc, 3000.0);
    let second = add_wall(&mut doc, 4000.0);
    place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    let start = builds_on_this_thread();
    doc.batch_edits(|doc| {
        for id in [first, second] {
            doc.edit_opo(id, |opo| {
                opo.inputs
                    .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
            });
        }
    });
    assert_eq!(builds_on_this_thread(), start + 1);
    let before = doc.state().clone();
    doc.add(Curve::line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).expect("a line"));
    doc.record_change(before);
    assert_eq!(builds_on_this_thread(), start + 1);
}

#[test]
fn renumbering_all_reads_the_plan_left_to_right_and_top_to_bottom() {
    let mut doc = Document::default();
    let low_left = add_wall_from(&mut doc, [0.0, 0.0], [1000.0, 0.0]);
    let high_left = add_wall_from(&mut doc, [0.0, 5000.0], [1000.0, 5000.0]);
    let right = add_wall_from(&mut doc, [2000.0, 0.0], [3000.0, 0.0]);
    assert_eq!(
        renumbering(&doc, "WL", &["IfcWall"]),
        vec![
            (high_left, "WL01".to_owned()),
            (low_left, "WL02".to_owned()),
            (right, "WL03".to_owned()),
        ]
    );
}

#[test]
fn the_totals_line_sums_length_as_well_as_area_and_volume() {
    let fields: Vec<&crate::schedule_fields::Field> =
        crate::schedule_fields::fields_of("walls").iter().collect();
    let at = |key: &str| fields.iter().position(|field| field.key == key).unwrap();
    let mut first = vec![String::new(); fields.len()];
    first[at("length")] = "3.00".to_owned();
    first[at("count")] = "1".to_owned();
    let mut second = first.clone();
    second[at("length")] = "2.50".to_owned();
    let total = crate::schedule::totals_row(&fields, &[first, second]);
    assert_eq!(total[at("length")], "5.50");
}

#[test]
fn a_door_row_gives_its_area_hinge_side_wall_and_the_rooms_either_side() {
    use super::{ROOM_KEY, ROOM_NAME_KEY, ROOM_OUTLINE_KEY};
    let mut doc = Document::default();
    let wall = add_wall(&mut doc, 6000.0);
    doc.edit_opo(wall, |o| {
        o.values.insert(
            "layers".to_owned(),
            serde_json::json!([{ "thickness": 0.2 }]),
        );
    });
    let mut door = OpoObject::new("door-single-swing");
    door.values
        .insert("nominal_width".to_owned(), serde_json::json!(0.9));
    door.values
        .insert("nominal_height".to_owned(), serde_json::json!(2.1));
    door.placement[3][0] = 3000.0;
    door.host = Some(crate::opo::Host::new(wall, 3000.0));
    let door_id = doc.add_opo(door);
    for (name, y0, y1) in [
        ("Left room", 100.0, 2000.0),
        ("Right room", -2000.0, -100.0),
    ] {
        let corners = vec![
            [2000.0, y0, 0.0],
            [4000.0, y0, 0.0],
            [4000.0, y1, 0.0],
            [2000.0, y1, 0.0],
        ];
        let outline = doc.add_shape(Shape::Curve(
            Curve::polyline(corners, true).expect("a room outline"),
        ));
        doc.set_user_text(&[outline], ROOM_KEY, "1");
        doc.set_user_text(&[outline], ROOM_NAME_KEY, name);
        doc.set_user_text(&[outline], ROOM_OUTLINE_KEY, &outline.to_string());
    }
    let opening = doc.opo_object(door_id).expect("the door");
    let cell = |key: &str| super::quantities::opening_cell(&doc, opening, key);
    assert_eq!(cell("area"), "1.89");
    assert_eq!(cell("hinge"), "Left");
    assert_eq!(cell("swing"), "Left");
    assert_eq!(cell("wall"), "Wall");
    assert_eq!(cell("wall_thickness"), "200");
    assert_eq!(cell("room_left"), "Left room");
    assert_eq!(cell("room_right"), "Right room");
}

#[test]
fn a_window_row_gives_its_glazing_area_and_how_it_opens_and_a_shaped_one_no_glazing() {
    use serde_json::json;
    let mut doc = Document::default();
    let mut window = OpoObject::new("window-casement");
    window.values.insert("width".to_owned(), json!(1.2));
    window.values.insert("height".to_owned(), json!(1.35));
    window
        .values
        .insert("panel_1_operation".to_owned(), json!("side_left"));
    let plain = doc.add_opo(window.clone());
    window
        .values
        .insert("outline_mode".to_owned(), json!("arch"));
    let arched = doc.add_opo(window);
    let cell = |id: u64, key: &str| {
        let opening = doc.opo_object(id).expect("the window");
        super::quantities::opening_cell(&doc, opening, key)
    };
    // 1.2 x 1.35 less 70 mm of frame all round: 1.06 x 1.21.
    assert_eq!(cell(plain, "glazing"), "1.28");
    assert_eq!(cell(plain, "type"), "Side hung");
    assert_eq!(cell(arched, "glazing"), "");
}

/// A closed room outline `width` by 3000 mm, marked as a room that is its own outline.
fn room_outline(doc: &mut Document, width: f64) -> u64 {
    let curve = Curve::polyline(
        vec![
            [0.0, 0.0, 0.0],
            [width, 0.0, 0.0],
            [width, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ],
        true,
    )
    .expect("a room");
    let id = doc.add_shape(Shape::Curve(curve));
    doc.set_user_text(&[id], super::ROOM_KEY, "1");
    doc.set_user_text(&[id], super::ROOM_NAME_KEY, "Office");
    doc.set_user_text(&[id], super::ROOM_OUTLINE_KEY, &id.to_string());
    doc.set_user_text(&[id], super::ROOM_HEIGHT_KEY, "3000");
    doc.set_user_text(&[id], super::ROOM_LEVEL_KEY, "");
    id
}

#[test]
fn a_room_table_follows_a_room_whose_edge_moves_and_a_room_that_goes() {
    let mut doc = Document::default();
    let room = room_outline(&mut doc, 4000.0);
    let table = place_table(&mut doc, "Room=room", "rooms", "name,area");
    doc.refresh_schedules();
    assert!(content_of(&doc, table).contains("12.00"), "{}", content_of(&doc, table));

    // Its edge moves to 6000 mm: 6 x 3 m is 18 m².
    let before = doc.state().clone();
    let curve = Curve::polyline(
        vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ],
        true,
    )
    .expect("a room");
    doc.replace_shape(room, Shape::Curve(curve));
    doc.record_change(before);
    assert!(content_of(&doc, table).contains("18.00"), "{}", content_of(&doc, table));

    // The room goes: the table keeps its headings and lists no room.
    let before = doc.state().clone();
    doc.remove(&[room]);
    doc.record_change(before);
    assert!(!content_of(&doc, table).contains("18.00"), "{}", content_of(&doc, table));
}

#[test]
fn the_csv_style_sets_the_separator_and_the_decimal_mark_and_a_clash_becomes_a_semicolon() {
    use super::{CsvStyle, table_csv_with};
    let mut doc = Document::default();
    add_wall(&mut doc, 3000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    let marks = doc
        .state()
        .objects
        .iter()
        .find(|object| object.id == table)
        .map(|object| object.user_text.clone())
        .unwrap_or_default();
    // A semicolon and a decimal comma: the length 3.000 reads 3,000 in the middle cell.
    let semicolon = CsvStyle {
        separator: ';',
        decimal_comma: true,
        with_units: true,
    };
    let (csv, notice) = table_csv_with(&doc, &marks, semicolon).expect("a table");
    assert!(notice.is_none());
    assert!(csv.starts_with("Name;Length (m);Count\r\n"), "{csv}");
    assert!(csv.contains(";3,000;"), "{csv}");
    // A comma separator with a decimal comma would clash: the separator becomes a semicolon, and
    // the notice says so.
    let clash = CsvStyle {
        separator: ',',
        decimal_comma: true,
        with_units: true,
    };
    let (csv, notice) = table_csv_with(&doc, &marks, clash).expect("a table");
    assert!(notice.is_some());
    assert!(csv.starts_with("Name;Length (m);Count\r\n"), "{csv}");
}

/// Two walls of 3000 and 4000 mm, a table of their names and lengths only (its count hidden), sorted
/// by length from the largest down. Returns the table and the shorter wall.
fn sorted_table(doc: &mut Document) -> (u64, u64) {
    let short = add_wall(doc, 3000.0);
    add_wall(doc, 4000.0);
    let table = place_table(doc, "Walls=IfcWall", "walls", "name,length");
    doc.set_user_text(&[table], super::SORT_KEY, "length");
    doc.set_user_text(&[table], super::SORT_DESC_KEY, "1");
    doc.refresh_schedules();
    (table, short)
}

#[test]
fn a_table_remade_after_an_undo_gives_the_same_rows_with_its_columns_and_sort() {
    let mut doc = Document::default();
    let (table, short) = sorted_table(&mut doc);
    let before = content_of(&doc, table);
    assert!(before.starts_with("Name\tLength (m)\r\n") || before.starts_with("Name\tLength (m)\n"), "{before}");
    let first_row = before.lines().nth(1).unwrap_or_default().to_owned();
    assert!(first_row.contains("4.000"), "sorted from the largest down: {before}");

    let earlier = doc.state().clone();
    doc.edit_opo(short, |wall| {
        wall.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
    });
    doc.record_change(earlier);
    assert_ne!(content_of(&doc, table), before, "the change reached the table");

    assert!(doc.undo());
    doc.refresh_schedules();
    assert_eq!(content_of(&doc, table), before, "the remake after undo gives the same rows");
}

#[test]
fn a_table_reopened_from_its_file_gives_the_same_rows_with_its_columns_and_sort() {
    let mut doc = Document::default();
    let (table, _) = sorted_table(&mut doc);
    let before = content_of(&doc, table);
    let path = std::env::temp_dir().join(format!("curva-table-reopen-{}.curva", std::process::id()));
    doc.save(&path).expect("the document saves");
    let mut reopened = Document::open(&path).expect("the document opens");
    let _ = std::fs::remove_file(&path);
    reopened.refresh_schedules();
    assert_eq!(content_of(&reopened, table), before, "the remake after reopening gives the same rows");
}

#[test]
fn a_copy_of_a_table_on_another_place_lists_the_same_rows_with_its_columns_and_sort() {
    let mut doc = Document::default();
    let (table, _) = sorted_table(&mut doc);
    let before = content_of(&doc, table);
    let copy = doc.copy(&[table], [0.0, -20000.0, 0.0])[0];
    doc.refresh_schedules();
    assert_eq!(content_of(&doc, copy), before, "the copy lists the same rows");
    assert_eq!(content_of(&doc, table), before, "the original is unchanged");
}

#[test]
fn a_table_longer_than_its_maximum_continues_beside_itself_with_its_headings_and_totals_last() {
    use super::table_parts;
    // 1 heading, 10 rows, 1 totals line: 12 lines. A maximum of 6 holds 5 rows a part.
    let parts = table_parts(12, 1, 1, 6);
    assert_eq!(parts.len(), 3, "{parts:?}");
    assert_eq!(parts[0], vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(parts[1], vec![0, 6, 7, 8, 9]);
    // The last part holds its heading, one row and the totals line, so the totals fit under it.
    assert_eq!(parts[2], vec![0, 10, 11]);
    assert!(parts.iter().all(|part| part.len() <= 6));
    // Only the last part has the totals line.
    assert!(parts[..2].iter().all(|part| !part.contains(&11)));
}

#[test]
fn a_table_that_fits_its_maximum_is_one_part_and_no_maximum_changes_nothing() {
    use super::table_parts;
    // 1 heading, 4 rows, 1 totals line: 6 lines, which a maximum of 6 holds.
    assert_eq!(table_parts(6, 1, 1, 6), vec![vec![0, 1, 2, 3, 4, 5]]);
    // A maximum too small for a heading and two rows is no split at all.
    assert_eq!(table_parts(6, 1, 1, 2), vec![vec![0, 1, 2, 3, 4, 5]]);
}

#[test]
fn a_table_with_two_heading_rows_repeats_both_in_each_part() {
    use super::table_parts;
    // 2 headings, 6 rows, no totals: 8 lines; a maximum of 5 holds 3 rows a part.
    let parts = table_parts(8, 2, 0, 5);
    assert_eq!(parts, vec![vec![0, 1, 2, 3, 4], vec![0, 1, 5, 6, 7]]);
}

#[test]
fn a_table_longer_than_its_maximum_height_continues_beside_itself_in_parts() {
    use crate::annotation::Text;
    let mut doc = Document::default();
    for n in 0..10 {
        add_wall(&mut doc, 1000.0 + 100.0 * n as f64);
    }
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length");
    doc.set_user_text(&[table], super::MAX_HEIGHT_KEY, "2400");
    doc.refresh_schedules();

    let text_of = |id: u64| -> Text {
        match &doc.state().objects.iter().find(|o| o.id == id).expect("an object").shape {
            Shape::Annotation(Annotation::Text(text)) => text.clone(),
            _ => panic!("a text"),
        }
    };
    // 250 mm text: a line is 250 x 1.6 = 400 mm, so 2400 mm holds 6 lines: parts of 6, 5 and 3.
    let main = text_of(table);
    assert_eq!(main.content.lines().count(), 6, "heading and five rows");
    assert_eq!(main.total_rows, 0, "the totals line is not in the first part");

    let mut parts: Vec<(usize, Text)> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.user_text.get(super::PART_OF_KEY).map(String::as_str) == Some(&table.to_string()))
        .filter_map(|o| {
            let index: usize = o.user_text.get(super::PART_KEY)?.parse().ok()?;
            match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some((index, text.clone())),
                _ => None,
            }
        })
        .collect();
    parts.sort_by_key(|(index, _)| *index);
    assert_eq!(parts.len(), 2, "two parts beside the table");
    assert_eq!(parts[0].1.content.lines().count(), 5, "heading and four rows");
    assert_eq!(parts[0].1.heading_rows, 1, "the heading is repeated");
    assert_eq!(parts[1].1.content.lines().count(), 3, "heading, a row and the totals");
    assert_eq!(parts[1].1.total_rows, 1, "the totals line is in the last part");

    // Each part is set beside the last, the width of the table and the gap of two text heights.
    let width: f64 = main.columns.iter().map(|column| column.width).sum();
    let step = width + super::PART_GAP * main.height;
    assert!((parts[0].1.origin[0] - main.origin[0] - step).abs() < 1e-6);
    assert!((parts[1].1.origin[0] - main.origin[0] - 2.0 * step).abs() < 1e-6);
}

/// The parts beside a table, by their number, with their texts.
fn parts_beside(doc: &Document, table: u64) -> Vec<(usize, crate::annotation::Text)> {
    let mut parts: Vec<(usize, crate::annotation::Text)> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.user_text.get(super::PART_OF_KEY).map(String::as_str) == Some(&table.to_string()))
        .filter_map(|o| {
            let index: usize = o.user_text.get(super::PART_KEY)?.parse().ok()?;
            match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some((index, text.clone())),
                _ => None,
            }
        })
        .collect();
    parts.sort_by_key(|(index, _)| *index);
    parts
}

#[test]
fn the_parts_go_with_the_change_that_made_the_table_longer_and_move_with_the_first_part() {
    let mut doc = Document::default();
    add_wall(&mut doc, 1000.0);
    add_wall(&mut doc, 1100.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length");
    doc.set_user_text(&[table], super::MAX_HEIGHT_KEY, "2400");
    doc.refresh_schedules();
    assert!(parts_beside(&doc, table).is_empty(), "four lines fit 2400 mm");

    let before = doc.state().clone();
    for n in 0..6 {
        add_wall(&mut doc, 1200.0 + 50.0 * n as f64);
    }
    doc.record_change(before);
    assert_eq!(parts_beside(&doc, table).len(), 2, "the longer table continues beside itself");

    assert!(doc.undo());
    assert!(parts_beside(&doc, table).is_empty(), "one undo takes the extra parts away");

    assert!(doc.redo());
    assert_eq!(parts_beside(&doc, table).len(), 2, "redo brings them back");
    let before_moved = parts_beside(&doc, table).iter().map(|(_, t)| t.origin).collect::<Vec<_>>();

    let before = doc.state().clone();
    let mut moved = match &doc.state().objects.iter().find(|o| o.id == table).expect("the table").shape {
        Shape::Annotation(Annotation::Text(text)) => text.clone(),
        _ => panic!("a text"),
    };
    moved.origin = [moved.origin[0] + 5000.0, moved.origin[1], moved.origin[2]];
    doc.replace_shape(table, Shape::Annotation(Annotation::Text(moved)));
    doc.record_change(before);
    let parts = parts_beside(&doc, table);
    assert_eq!(parts.len(), 2);
    assert!((parts[0].1.origin[0] - before_moved[0][0] - 5000.0).abs() < 1e-6, "the first part moves with the table");
    assert!((parts[1].1.origin[0] - before_moved[1][0] - 5000.0).abs() < 1e-6, "the last part moves with the first");
}

#[test]
fn a_bottom_grip_dropped_on_a_line_sets_a_maximum_height_of_whole_lines() {
    use super::{bottom_grip, max_height_at};
    use crate::annotation::{Text, TextAlign};
    let text = Text {
        content: String::new(),
        origin: [0.0, 0.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 250.0,
        font: None,
        align: TextAlign::Left,
        style: 0,
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
    };
    // Six lines: the grip sits at the depth of the sixth line's baseline, 250 + 5 x 400 = 2250.
    let grip = bottom_grip(&text, 6);
    assert!((grip[1] + 2250.0).abs() < 1e-9, "{grip:?}");
    // Dropped there, the grip sets six lines of 400 mm: 2400, and the table holds six lines.
    assert!((max_height_at(&text, grip) - 2400.0).abs() < 1e-9);
    // Dropped a little above the next line, it still holds the lines it passes: five.
    assert!((max_height_at(&text, [0.0, -2000.0, 0.0]) - 2000.0).abs() < 1e-9);
    // Dropped above the first line, it sets the least height: one line.
    assert!((max_height_at(&text, [0.0, 100.0, 0.0]) - 400.0).abs() < 1e-9);
}
