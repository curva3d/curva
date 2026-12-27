use super::{
    FIELDS_KEY, HEADING_KEY, KINDS_KEY, NUMBER_KEY, SCHEDULE_KEY, Settings, TABLE_KEY, TableRow,
    View, builds_on_this_thread, chosen, compare_cells, lines, numbering, renumbering, table_csv,
    types_of, words,
};
use crate::annotation::{Annotation, Text, TextAlign};
use crate::opo::{OpoObject, PATH};
use crate::{Document, Shape};
use curva_kernel::{Curve, Point};

/// Places a table of `schedule` for `kinds` with `list` as its columns, marked as a table.
fn place_table(doc: &mut Document, kinds: &str, schedule: &str, list: &str) -> u64 {
    place_table_at(doc, 250.0, kinds, schedule, list)
}

/// Places a table as `place_table` does, its text at `height` in the model's unit.
fn place_table_at(doc: &mut Document, height: f64, kinds: &str, schedule: &str, list: &str) -> u64 {
    let style = doc.current_annotation_style();
    let id = doc.add_shape(Shape::Annotation(Annotation::Text(Text {
        content: String::new(),
        origin: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height,
        font: None,
        align: TextAlign::Left,
        style,
        columns: Vec::new(),
        heading_rows: 0,
        leader: None,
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

/// A walls row with one count and one raw length: its cell shows the length to three places, and its
/// sum is the raw length, so the totals line can add it unrounded.
fn wall_length_row(fields: &[&crate::schedule_fields::Field], length: f64) -> TableRow {
    let at = |key: &str| fields.iter().position(|field| field.key == key).unwrap();
    let mut cells = vec![String::new(); fields.len()];
    cells[at("count")] = "1".to_owned();
    cells[at("length")] = format!("{length:.3}");
    let mut sums = vec![None; fields.len()];
    sums[at("length")] = Some(length);
    TableRow {
        id: None,
        cells,
        sums,
    }
}

#[test]
fn the_totals_line_sums_length_as_well_as_area_and_volume() {
    // Lengths of 3 m and 2.5 m total 5.5 m, shown to three places as 5.500.
    let fields: Vec<&crate::schedule_fields::Field> =
        crate::schedule_fields::fields_of("walls").iter().collect();
    let at = |key: &str| fields.iter().position(|field| field.key == key).unwrap();
    let rows = [wall_length_row(&fields, 3.0), wall_length_row(&fields, 2.5)];
    let total = crate::schedule::totals_row(&fields, &rows);
    assert_eq!(total[at("length")], "5.500");
}

#[test]
fn a_total_adds_the_raw_lengths_and_rounds_only_when_shown() {
    // Two walls of 1.0004 m each show as 1.000. Adding the shown cells would give 2.000, but the
    // raw lengths total 2.0008 m, which shows as 2.001.
    let fields: Vec<&crate::schedule_fields::Field> =
        crate::schedule_fields::fields_of("walls").iter().collect();
    let at = |key: &str| fields.iter().position(|field| field.key == key).unwrap();
    let rows = [
        wall_length_row(&fields, 1.0004),
        wall_length_row(&fields, 1.0004),
    ];
    assert_eq!(rows[0].cells[at("length")], "1.000");
    let total = crate::schedule::totals_row(&fields, &rows);
    assert_eq!(total[at("length")], "2.001");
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
    doc.set_table_columns(
        table,
        &[None, Some(5000.0), None],
        &[TextAlign::Left, TextAlign::Right, TextAlign::Centre],
    );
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
    assert!(
        all.lines()
            .last()
            .is_some_and(|line| line.contains("6.000"))
    );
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
    assert!(
        content_of(&doc, table)
            .lines()
            .next()
            .is_some_and(|heading| heading.contains("Len"))
    );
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
    assert!(
        rest.lines()
            .nth(1)
            .is_some_and(|line| line.contains("3.000"))
    );
    assert!(
        rest.lines()
            .last()
            .is_some_and(|line| line.contains("6.000"))
    );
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
    assert!(
        shown
            .lines()
            .nth(1)
            .is_some_and(|line| line.starts_with("Party") && line.contains("D01"))
    );
    // The length is worked out from the wall, so it is refused with the reason.
    assert_eq!(
        doc.set_table_cell(table, 1, 2, "5000"),
        Err(super::CELL_WORKED_OUT)
    );
    // The heading and the totals line are not objects.
    assert!(doc.set_table_cell(table, 0, 0, "x").is_err());
    // Two walls of one length, grouped into one line, are several objects: refused.
    let mut grouped_doc = Document::default();
    add_wall(&mut grouped_doc, 1000.0);
    add_wall(&mut grouped_doc, 1000.0);
    let joined = place_table(&mut grouped_doc, "Walls=IfcWall", "walls", "name,length");
    grouped_doc.set_user_text(&[joined], super::GROUP_KEY, "1");
    grouped_doc.refresh_schedules();
    assert_eq!(
        grouped_doc.set_table_cell(joined, 1, 0, "x"),
        Err(super::CELL_JOINED)
    );
}

#[test]
fn a_cell_wraps_at_words_inside_its_column_in_a_millimetre_and_a_metre_model() {
    // A stand-in measure for a monospace font: 150 mm a character at 250 mm, or 0.15 m at 0.25 m.
    let mm = |text: &str| 150.0 * text.chars().count() as f64;
    let metres = |text: &str| 0.15 * text.chars().count() as f64;
    let words = ["Party", "wall", "north"];
    assert_eq!(
        super::wrap_text("Party wall north", Some(1000.0), &mm),
        words
    );
    assert_eq!(
        super::wrap_text("Party wall north", Some(1.0), &metres),
        words
    );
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
    assert_eq!(
        super::wrap_cells(&row, &[Some(1.0), None], &metres),
        wrapped
    );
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

/// Six walls of 1 m to 6 m, in document order.
fn six_walls(doc: &mut Document) {
    for metres in 1..=6 {
        add_wall(doc, f64::from(metres) * 1000.0);
    }
}

/// The lines of a table's text after its heading: one for each row, then its totals line if it has one.
fn body_of(doc: &Document, id: u64) -> Vec<String> {
    content_of(doc, id)
        .lines()
        .skip(1)
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_table_that_continues_on_a_second_sheet_lists_the_rows_after_the_first_none_lost_or_repeated() {
    // Six walls of 1 m to 6 m, three rows to a sheet. The first sheet lists 1, 2 and 3 m. The table
    // that carries on from it lists 4, 5 and 6 m, then its totals line: 21 m of six walls.
    let mut doc = Document::default();
    six_walls(&mut doc);
    let first = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_table_rows(first, 3);
    let second = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_user_text(&[second], super::CONTINUES_KEY, &first.to_string());
    doc.set_table_rows(second, 3);
    doc.refresh_schedules();
    assert_eq!(
        body_of(&doc, first),
        ["Wall\t1.000\t1", "Wall\t2.000\t1", "Wall\t3.000\t1"]
    );
    assert_eq!(
        body_of(&doc, second),
        [
            "Wall\t4.000\t1",
            "Wall\t5.000\t1",
            "Wall\t6.000\t1",
            "Total\t21.000\t6"
        ]
    );
}

#[test]
fn a_totalled_table_split_over_two_sheets_has_its_totals_only_on_the_part_that_reaches_the_last_row()
 {
    // The same six walls. The first sheet stops at row 3, so it has no totals line. The table that
    // carries on reaches row 6, so it has one: 21 m and six walls. A table limited to six rows has one too.
    let mut doc = Document::default();
    six_walls(&mut doc);
    let first = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_table_rows(first, 3);
    let second = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_user_text(&[second], super::CONTINUES_KEY, &first.to_string());
    doc.set_table_rows(second, 3);
    let whole = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.set_table_rows(whole, 6);
    doc.refresh_schedules();
    assert!(
        !body_of(&doc, first)
            .iter()
            .any(|line| line.starts_with("Total"))
    );
    assert_eq!(
        body_of(&doc, second).last().map(String::as_str),
        Some("Total\t21.000\t6")
    );
    assert_eq!(
        body_of(&doc, whole).last().map(String::as_str),
        Some("Total\t21.000\t6")
    );
}

#[test]
fn typing_a_cell_is_one_undo_step_and_undo_puts_back_the_old_text() {
    // A wall with no name lists as "Wall" and is 3 m long. Typing "Party wall" into its name cell is
    // one change, so one undo step, and the undo puts "Wall" back.
    let mut doc = Document::default();
    add_wall(&mut doc, 3000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length");
    doc.refresh_schedules();
    assert_eq!(
        body_of(&doc, table).first().map(String::as_str),
        Some("Wall\t3.000")
    );
    let before = doc.state().clone();
    doc.set_table_cell(table, 1, 0, "Party wall")
        .expect("the name of a wall can be typed");
    doc.refresh_schedules();
    doc.record_change(before);
    assert_eq!(
        body_of(&doc, table).first().map(String::as_str),
        Some("Party wall\t3.000")
    );
    assert!(doc.undo());
    assert_eq!(
        body_of(&doc, table).first().map(String::as_str),
        Some("Wall\t3.000")
    );
}

/// The text of a table of one name column, `width` wide, its text at `height`, in a model drawn in
/// `unit`: a wall named with a long name, listed in the column.
fn name_lines(unit: crate::Unit, height: f64, width: f64) -> String {
    let mut doc = Document::default();
    doc.state.unit = unit;
    let wall = add_wall(&mut doc, 3000.0);
    doc.set_object_name(
        wall,
        "Curtain wall panel for the north facade of the atrium",
    );
    let table = place_table_at(&mut doc, height, "Walls=IfcWall", "walls", "name");
    doc.set_table_width(table, "name", width);
    doc.refresh_schedules();
    content_of(&doc, table)
}

#[test]
fn a_column_of_1500_mm_wraps_its_text_as_1_5_m_does_in_a_metre_model() {
    // A column 1500 mm wide with its text 250 mm high, and the same in a metre model: 1.5 m wide with
    // its text 0.25 m high. The measure of a text is linear in its height, so both break at the same
    // words. The long name wraps onto more than three lines, so a line count of 4 or more is expected.
    let millimetres = name_lines(crate::Unit::Millimetres, 250.0, 1500.0);
    let metres = name_lines(crate::Unit::Metres, 0.25, 1.5);
    assert!(millimetres.lines().count() > 3);
    assert_eq!(metres, millimetres);
}

/// A plain table note of two columns and two lines, `scale` times the model's millimetres.
fn grid_note(doc: &mut Document, scale: f64, x: Point, y: Point) -> u64 {
    let style = doc.current_annotation_style();
    let id = doc.add_shape(Shape::Annotation(Annotation::Text(Text {
        content: "a\nb".to_owned(),
        origin: [1000.0 * scale, 2000.0 * scale, 0.0],
        x,
        y,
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
    id
}

#[test]
fn the_grid_of_a_table_scales_with_its_unit_and_finds_its_column_and_line() {
    for (scale, label) in [(1.0, "mm"), (0.001, "m")] {
        let mut doc = Document::default();
        let id = grid_note(&mut doc, scale, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let edges = doc.table_edges(id).expect("a table has edges");
        assert!((edges.top[1][0] - 5000.0 * scale).abs() < 1e-9, "{label}");
        assert!((edges.top[2][0] - 7000.0 * scale).abs() < 1e-9, "{label}");
        let y = 2000.0 * scale;
        let at = |model: f64| [(1000.0 + model) * scale, y, 0.0];
        assert_eq!(doc.table_column_at(id, at(3999.0)), Some(0), "{label}");
        assert_eq!(doc.table_column_at(id, at(4001.0)), Some(1), "{label}");
        assert_eq!(doc.table_column_at(id, at(6001.0)), None, "{label}");
        // Lines hang down from the top: the heading is line 0, the next line starts a line lower.
        let top = 2000.0 * scale + 250.0 * scale;
        let line = 1.6 * 250.0 * scale;
        let down = |model: f64| [1000.0 * scale, top - model * scale, 0.0];
        assert_eq!(doc.table_line_at(id, down(10.0)), Some(0), "{label}");
        assert_eq!(doc.table_line_at(id, down(line / scale + 10.0)), Some(1), "{label}");
        assert_eq!(doc.table_line_at(id, down(-10.0)), None, "{label}");
    }
}

#[test]
fn a_rotated_table_finds_its_columns_and_lines_along_its_own_directions() {
    let mut doc = Document::default();
    // Turned a quarter: its columns run up the sheet, its lines run to the right.
    let id = grid_note(&mut doc, 1.0, [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]);
    let edges = doc.table_edges(id).expect("a table has edges");
    let start = edges.top[0];
    let just_past_first = [start[0], start[1] + 4000.0 + 1.0, 0.0];
    let just_before_first = [start[0], start[1] + 4000.0 - 1.0, 0.0];
    assert_eq!(doc.table_column_at(id, just_before_first), Some(0));
    assert_eq!(doc.table_column_at(id, just_past_first), Some(1));
    // Down the turned table is to the right of its anchor's top.
    let inside_first_line = [start[0] + 10.0, start[1] + 1000.0, 0.0];
    let inside_second_line = [start[0] + 1.6 * 250.0 + 10.0, start[1] + 1000.0, 0.0];
    assert_eq!(doc.table_line_at(id, inside_first_line), Some(0));
    assert_eq!(doc.table_line_at(id, inside_second_line), Some(1));
}

#[test]
fn a_table_that_carries_on_finds_its_cells_by_the_lines_it_shows() {
    let mut doc = Document::default();
    let first = add_wall(&mut doc, 1000.0);
    add_wall(&mut doc, 2000.0);
    add_wall(&mut doc, 3000.0);
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length,count");
    doc.refresh_schedules();
    doc.set_table_rows(table, 1);
    doc.set_table_from(table, 1);
    doc.refresh_schedules();
    // The first line of the carried part is its heading, then the second wall, which cell_target types into.
    let edges = doc.table_edges(table).expect("a table has edges");
    let second = (edges.top[0][0] + edges.top[1][0]) / 2.0;
    let line_one = [second, edges.top[0][1] - 1.6 * 250.0 - 10.0, 0.0];
    assert_eq!(doc.table_line_at(table, line_one), Some(1));
    let (target, key) = doc.cell_target(table, 1, 0).expect("the carried name is typeable");
    assert_eq!(key, "name");
    assert_ne!(target, first);
    assert!(doc.table_cell_words(table, 1, 0).is_some_and(|words| !words.is_empty()));
}

#[test]
fn a_level_table_lists_its_doors_when_the_level_column_is_hidden() {
    use crate::levels::OnLevel;
    use crate::opo::OpoObject;
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).expect("a level");
    let upper = doc.add_level("Upper", 3000.0).expect("a level");
    for level in [ground, upper] {
        let id = doc.add_opo(OpoObject::new("door-single-swing"));
        doc.edit_opo(id, |door| {
            door.level = Some(OnLevel {
                id: level,
                reaches_above: false,
            });
        });
    }
    // The Level column is not in the list, yet the table still lists the level's own doors.
    let table = place_table(&mut doc, "Doors=door-single-swing", "doors", "name,count");
    doc.set_user_text(&[table], super::LEVEL_FILTER_KEY, "Ground floor");
    doc.refresh_schedules();
    let text = content_of(&doc, table);
    assert_eq!(text.lines().count(), 3, "a heading, one door and the totals line: {text}");
}

#[test]
fn a_room_table_follows_a_moved_room_edge_and_a_room_that_goes() {
    // A room is a curve marked with its outline's id: the table follows the outline and the room.
    let mut doc = Document::default();
    let outline = doc.add_shape(Shape::Curve(
        Curve::polyline(
            vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0], [0.0, 3000.0, 0.0]],
            true,
        )
        .expect("a room outline"),
    ));
    let room = doc.add_shape(Shape::Curve(
        Curve::polyline(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], false).expect("a curve"),
    ));
    doc.set_user_text(&[room], super::listing::ROOM_KEY, "1");
    doc.set_user_text(&[room], super::listing::ROOM_OUTLINE_KEY, &outline.to_string());
    let table = place_table(&mut doc, "Rooms=room", "rooms", "name,area");
    doc.refresh_schedules();
    assert!(content_of(&doc, table).contains("12.00"), "{}", content_of(&doc, table));
    doc.remove(&[room]);
    doc.refresh_schedules();
    assert!(!content_of(&doc, table).contains("12.00"));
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
    let semicolon = CsvStyle {
        separator: ';',
        decimal_comma: true,
        with_units: true,
    };
    let (csv, notice) = table_csv_with(&doc, &marks, semicolon).expect("a table");
    assert!(notice.is_none());
    assert!(csv.contains(";3,000;"), "{csv}");
    let clash = CsvStyle {
        separator: ',',
        decimal_comma: true,
        with_units: true,
    };
    let (csv, notice) = table_csv_with(&doc, &marks, clash).expect("a table");
    assert!(notice.is_some());
    assert!(csv.contains(";3,000;"), "{csv}");
}

#[test]
fn a_table_makes_parts_as_its_rows_grow_and_removes_its_own_empty_ones_when_they_shrink() {
    use super::PART_MADE_KEY;
    let mut doc = Document::default();
    let mut walls: Vec<u64> = (0..6)
        .map(|n| add_wall(&mut doc, 1000.0 + 100.0 * n as f64))
        .collect();
    let table = place_table(&mut doc, "Walls=IfcWall", "walls", "name,length");
    doc.set_table_rows(table, 2);
    doc.refresh_schedules();
    let tables = |doc: &Document| {
        doc.state()
            .objects
            .iter()
            .filter(|object| object.user_text.contains_key(TABLE_KEY))
            .count()
    };
    assert_eq!(tables(&doc), 3, "six rows at two a part: three parts");

    walls.push(add_wall(&mut doc, 2000.0));
    walls.push(add_wall(&mut doc, 2100.0));
    doc.refresh_schedules();
    assert_eq!(tables(&doc), 4, "eight rows make a fourth part beside the last");

    let gone = walls.split_off(4);
    doc.remove(&gone);
    doc.refresh_schedules();
    assert_eq!(tables(&doc), 2, "four rows: the empty parts Curva made are removed");
    let made = doc
        .state()
        .objects
        .iter()
        .filter(|object| object.user_text.contains_key(PART_MADE_KEY))
        .count();
    assert_eq!(made, 1, "only the part beside the first is left, and Curva made it");
    assert!(doc.state().objects.iter().any(|o| o.id == table), "the table a person placed is kept");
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
