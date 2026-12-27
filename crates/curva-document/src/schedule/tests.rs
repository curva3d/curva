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

#[test]
fn hand_set_widths_and_alignments_survive_an_update_of_the_table() {
    let mut doc = Document::default();
    let wall = add_wall(&mut doc, 3000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    doc.set_table_columns(table, &[None, Some(5000.0), None], &[TextAlign::Left, TextAlign::Right, TextAlign::Centre]);
    let columns_of = |doc: &Document| {
        doc.state()
            .objects
            .iter()
            .find(|object| object.id == table)
            .and_then(|object| match &object.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.columns.clone()),
                _ => None,
            })
            .unwrap_or_default()
    };
    assert_eq!(columns_of(&doc)[1].width, 5000.0);
    // A wall changes its length: the words change, and the tables are brought up to date.
    doc.edit_opo(wall, |opo| {
        opo.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    });
    let after = columns_of(&doc);
    assert_eq!(after[1].width, 5000.0);
    assert!(matches!(after[1].align, TextAlign::Right));
    assert!(matches!(after[2].align, TextAlign::Centre));
    assert!(after[0].width > 0.0);
}

#[test]
fn a_hidden_column_leaves_the_table_and_showing_it_puts_it_back_in_its_place() {
    assert_eq!(
        super::hidden_list("name,length,count", "", "length", true),
        ("name,count".to_owned(), "1@length".to_owned())
    );
    assert_eq!(
        super::hidden_list("name,count", "1@length", "length", false),
        ("name,length,count".to_owned(), String::new())
    );
    // Hiding a column the list does not have changes nothing.
    assert_eq!(
        super::hidden_list("name,count", "", "length", true),
        ("name,count".to_owned(), String::new())
    );
}

#[test]
fn a_hidden_column_has_no_cells_in_the_table() {
    let mut doc = Document::default();
    add_wall(&mut doc, 3000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    doc.set_table_column_hidden(table, "length", true);
    let cells_in_row = |doc: &Document| {
        content_of(doc, table)
            .lines()
            .nth(1)
            .map(|row| row.split('\t').count())
    };
    assert_eq!(cells_in_row(&doc), Some(2));
    doc.set_table_column_hidden(table, "length", false);
    assert_eq!(cells_in_row(&doc), Some(3));
}

#[test]
fn a_table_that_carries_on_keeps_the_heading_and_leaves_out_the_rows_above() {
    let mut doc = Document::default();
    add_wall(&mut doc, 1000.0);
    add_wall(&mut doc, 2000.0);
    add_wall(&mut doc, 3000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    let all = content_of(&doc, table);
    doc.set_table_from(table, 1);
    let carried = content_of(&doc, table);
    // The heading is the same; the first row is left out, and the totals line stays at the end.
    assert_eq!(carried.lines().next(), all.lines().next());
    assert_eq!(carried.lines().count() + 1, all.lines().count());
    // The totals line sums the whole table, 6 m, on the carried part too.
    assert!(all.lines().last().is_some_and(|line| line.contains("6.000")));
    assert_eq!(carried.lines().last(), all.lines().last());
    doc.set_table_from(table, 0);
    assert_eq!(content_of(&doc, table), all);
}

#[test]
fn rows_sort_by_two_columns_and_keep_only_the_value_asked_for() {
    let mut doc = Document::default();
    add_wall(&mut doc, 3000.0);
    add_wall(&mut doc, 1000.0);
    add_wall(&mut doc, 2000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_user_text(&[table], super::THEN_KEY, "length");
    doc.set_user_text(&[table], super::SORT_KEY, "count");
    doc.refresh_schedules();
    // All three have a count of 1, so the second column, the length, puts them 1, 2, 3 m; the
    // totals line then sums the lengths to 6 m.
    let lengths = |doc: &Document| -> Vec<String> {
        content_of(doc, table)
            .lines()
            .skip(1)
            .filter_map(|row| row.split('\t').nth(1).map(str::to_owned))
            .collect()
    };
    assert_eq!(lengths(&doc), vec!["1.000", "2.000", "3.000", "6.000"]);
    // Only the 2 m wall: one row, and the totals line after it.
    doc.set_user_text(&[table], super::ONLY_KEY, "length=2.000");
    doc.refresh_schedules();
    assert_eq!(lengths(&doc), vec!["2.000", "2.000"]);
}

#[test]
fn a_columns_width_alignment_and_heading_are_set_by_hand_and_seen_in_its_row() {
    let mut doc = Document::default();
    add_wall(&mut doc, 3000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    doc.set_table_width(table, "length", 5000.0);
    doc.set_table_align(table, "count", TextAlign::Centre);
    doc.set_table_title(table, "length", "Len");
    doc.refresh_schedules();
    let columns = doc.table_columns_of(table);
    let length = columns.iter().find(|c| c.key == "length").expect("length");
    assert!(length.shown);
    assert_eq!(length.width, 5000.0);
    assert_eq!(length.title, "Len");
    let count = columns.iter().find(|c| c.key == "count").expect("count");
    assert_eq!(count.align, TextAlign::Centre);
    assert!(content_of(&doc, table).lines().next().is_some_and(|heading| heading.contains("Len")));
    doc.set_table_column_hidden(table, "count", true);
    let hidden = doc.table_columns_of(table);
    let count = hidden.iter().find(|c| c.key == "count").expect("count");
    assert!(!count.shown);
    assert_eq!(count.width, 0.0);
}

#[test]
fn a_second_sheet_carries_on_from_the_last_row_the_first_one_shows_and_follows_it() {
    let mut doc = Document::default();
    add_wall(&mut doc, 1000.0);
    add_wall(&mut doc, 2000.0);
    add_wall(&mut doc, 3000.0);
    let first = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_table_rows(first, 2);
    doc.refresh_schedules();
    let shown = content_of(&doc, first);
    // Heading and the first two walls: a part that is not the last one has no totals line.
    assert_eq!(shown.lines().count(), 3);
    let second = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_user_text(&[second], super::CONTINUES_KEY, &first.to_string());
    doc.refresh_schedules();
    // The heading, then the third wall alone, and the totals of the whole table, 6 m.
    let rest = content_of(&doc, second);
    assert_eq!(rest.lines().count(), 3);
    assert!(rest.lines().nth(1).is_some_and(|line| line.contains("3.000")));
    assert!(rest.lines().last().is_some_and(|line| line.contains("6.000")));
    // The first sheet shows all its rows: nothing is left for the second, which keeps its heading
    // and the totals line.
    doc.set_table_rows(first, 0);
    doc.refresh_schedules();
    assert_eq!(content_of(&doc, second).lines().count(), 2);
}

#[test]
fn a_name_or_number_typed_into_a_cell_goes_to_its_object_and_the_rest_is_refused() {
    let mut doc = Document::default();
    add_wall(&mut doc, 1000.0);
    add_wall(&mut doc, 2000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,number,length");
    doc.refresh_schedules();
    // Line 1 is the first wall: its name is typed, and its number too.
    assert_eq!(doc.set_table_cell(table, 1, 0, "  Party  "), Ok(()));
    assert_eq!(doc.set_table_cell(table, 1, 1, "D01"), Ok(()));
    doc.refresh_schedules();
    let shown = content_of(&doc, table);
    assert!(shown.lines().nth(1).is_some_and(|line| line.starts_with("Party") && line.contains("D01")));
    // The length is worked out from the wall, so it is refused with the reason.
    assert_eq!(doc.set_table_cell(table, 1, 2, "5000"), Err(super::CELL_WORKED_OUT));
    // The heading and the totals line are not objects.
    assert!(doc.set_table_cell(table, 0, 0, "x").is_err());
    // Two walls of one length, grouped into one line, are several objects: refused.
    let mut grouped_doc = Document::default();
    add_wall(&mut grouped_doc, 1000.0);
    add_wall(&mut grouped_doc, 1000.0);
    let joined = place_table(&mut grouped_doc, "Walls=IfcWall", "walls", "name,length");
    grouped_doc.set_user_text(&[joined], super::GROUP_KEY, "1");
    grouped_doc.refresh_schedules();
    assert_eq!(grouped_doc.set_table_cell(joined, 1, 0, "x"), Err(super::CELL_JOINED));
}

#[test]
fn a_cell_wraps_at_words_inside_its_column_in_a_millimetre_and_a_metre_model() {
    // A stand-in measure for a monospace font: 150 mm a character at 250 mm, or 0.15 m at 0.25 m.
    let mm = |text: &str| 150.0 * text.chars().count() as f64;
    let metres = |text: &str| 0.15 * text.chars().count() as f64;
    let words = ["Party", "wall", "north"];
    assert_eq!(super::wrap_text("Party wall north", Some(1000.0), &mm), words);
    assert_eq!(super::wrap_text("Party wall north", Some(1.0), &metres), words);
    // A word wider than the column breaks: 20 characters in 6 give 6, 6, 6 and 2.
    assert_eq!(
        super::wrap_text("Supercalifragilistic", Some(1000.0), &mm),
        ["Superc", "alifra", "gilist", "ic"]
    );
    // The row takes three lines; its one-line cell leaves the rest of its column empty.
    let row = vec![vec!["Party wall north".to_owned(), "5".to_owned()]];
    let wrapped = super::wrap_cells(&row, &[Some(1000.0), None], &mm);
    assert_eq!(
        wrapped,
        vec![
            vec!["Party".to_owned(), "5".to_owned()],
            vec!["wall".to_owned(), String::new()],
            vec!["north".to_owned(), String::new()],
        ]
    );
    assert_eq!(super::wrap_cells(&row, &[Some(1.0), None], &metres), wrapped);
}

#[test]
fn a_group_shows_the_sum_of_its_lengths_on_its_row() {
    let mut doc = Document::default();
    add_wall(&mut doc, 1000.0);
    add_wall(&mut doc, 1000.0);
    add_wall(&mut doc, 2000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_user_text(&[table], super::GROUP_KEY, "1");
    doc.refresh_schedules();
    // Two walls of 1 m make one line of 2 m with a count of 2; the 2 m wall is its own line; the
    // totals sum the lines: 4 m.
    let shown = content_of(&doc, table);
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(lines[1].contains("2.000"));
    assert!(lines[2].contains("2.000"));
    assert!(lines[3].contains("4.000"));
}

#[test]
fn a_table_grid_gives_its_column_edges_and_the_column_a_point_is_in() {
    let mut doc = Document::default();
    let wall = add_wall(&mut doc, 1000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    let edges = doc.table_edges(table).expect("a table has edges");
    let shown: Vec<f64> = doc
        .table_columns_of(table)
        .iter()
        .filter(|c| c.shown)
        .map(|c| c.width)
        .collect();
    assert_eq!(edges.top.len(), shown.len() + 1);
    assert_eq!(edges.bottom.len(), edges.top.len());
    // Each edge lies as far from the anchor as the widths before it.
    let start = edges.top[0];
    let mut across = 0.0;
    for (k, width) in shown.iter().enumerate() {
        across += width;
        assert!((edges.top[k + 1][0] - start[0] - across).abs() < 1e-6);
    }
    // A point just left and just right of the first edge is in neighbouring columns.
    let edge = edges.top[1][0];
    let y = start[1];
    assert_eq!(doc.table_column_at(table, [edge - 1.0, y, 0.0]), Some(0));
    assert_eq!(doc.table_column_at(table, [edge + 1.0, y, 0.0]), Some(1));
    // The middle of the first column is the name column, which cell_target types into.
    let middle = (edges.top[0][0] + edges.top[1][0]) / 2.0;
    assert_eq!(doc.table_column_at(table, [middle, y, 0.0]), Some(0));
    assert_eq!(doc.cell_target(table, 1, 0), Ok((wall, "name")));
    assert!(doc.cell_target(table, 1, 1).is_err());
}

#[test]
fn a_column_cannot_be_dragged_narrower_than_its_longest_word() {
    let mut doc = Document::default();
    add_wall(&mut doc, 1000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    let width = doc
        .table_columns_of(table)
        .iter()
        .find(|c| c.shown)
        .map_or(0.0, |c| c.width);
    let min = doc.table_min_column_width(table, 0);
    assert!(min > 0.0);
    assert!(min <= width + 1e-6);
}

#[test]
fn the_grid_of_a_table_scales_with_its_unit() {
    for (scale, label) in [(1.0, "mm"), (0.001, "m")] {
        let mut doc = Document::default();
        let style = doc.current_annotation_style();
        let id = doc.add_shape(Shape::Annotation(Annotation::Text(Text {
            content: "a\nb".to_owned(),
            origin: [1000.0 * scale, 2000.0 * scale, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0 * scale,
            font: None,
            align: TextAlign::Left,
            style,
            columns: vec![
                crate::annotation::Column {
                    width: 4000.0 * scale,
                    align: TextAlign::Left,
                },
                crate::annotation::Column {
                    width: 2000.0 * scale,
                    align: TextAlign::Left,
                },
            ],
            heading_rows: 1,
            total_rows: 0,
        })));
        doc.set_user_text(&[id], TABLE_KEY, "1");
        let edges = doc.table_edges(id).expect("a table has edges");
        assert!((edges.top[1][0] - 5000.0 * scale).abs() < 1e-9, "{label}");
        assert!((edges.top[2][0] - 7000.0 * scale).abs() < 1e-9, "{label}");
        let y = 2000.0 * scale;
        let at = |model: f64| [(1000.0 + model) * scale, y, 0.0];
        assert_eq!(doc.table_column_at(id, at(3999.0)), Some(0), "{label}");
        assert_eq!(doc.table_column_at(id, at(4001.0)), Some(1), "{label}");
        assert_eq!(doc.table_column_at(id, at(6001.0)), None, "{label}");
    }
}
