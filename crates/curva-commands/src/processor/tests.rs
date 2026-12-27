//! Tests of the processor: typed points, locks, commands and their undo steps.

use super::parse::Frame;
use super::*;
use curva_document::Unit;

const WORLD: Frame = ([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);

const FRONT: Frame = ([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
const RAISED: Frame = ([5.0, 5.0, 5.0], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);

#[test]
fn file_commands_offer_a_dialog_only_where_the_interface_shows_them() {
    let mut doc = Document::default();
    let mut scripted = Processor::default();
    scripted.submit(&mut doc, "Open");
    assert_eq!(
        scripted.current_request().map(|r| r.file.is_some()),
        Some(false)
    );
    let mut app = Processor::default();
    app.use_file_dialogs(true);
    app.submit(&mut doc, "Open");
    let dialog = app.current_request().and_then(|r| r.file.clone()).unwrap();
    assert!(!dialog.save);
    assert_eq!(dialog.formats[0], crate::CURVA_FILES);
    app.cancel(&mut doc);
    app.submit(&mut doc, "SaveAs");
    let dialog = app.current_request().and_then(|r| r.file.clone()).unwrap();
    assert!(dialog.save);
    assert_eq!(dialog.name, None);
}

#[test]
fn mesh_settings_open_the_panel_only_where_the_interface_shows_it() {
    let panel = |dialogs: bool, typed: &str| {
        let mut doc = curva_formats::new_document();
        let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.use_file_dialogs(dialogs);
        processor.submit(&mut doc, typed);
        processor.current_request().map(|r| r.panel)
    };
    assert_eq!(panel(true, "Mesh"), Some(Some(crate::Panel::MeshSettings)));
    assert_eq!(panel(false, "Mesh"), Some(None));
    assert_eq!(panel(true, "-Mesh"), Some(None));
}

#[test]
fn export_to_a_dwg_asks_its_version_and_remembers_the_answer() {
    let folder = std::env::temp_dir().join(format!("curva-dwgversion-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("drawing.dwg");
    let mut doc = curva_formats::new_document();
    doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
    let mut processor = Processor::default();
    processor.submit(&mut doc, "Export");
    processor.submit(&mut doc, &file.display().to_string());
    let asked = processor.current_request().map(|r| r.options.clone());
    assert_eq!(asked.map(|o| o.contains(&"2013")), Some(true));
    processor.submit(&mut doc, "2013");
    assert!(processor.current_request().is_none());
    assert!(file.exists());
    assert_eq!(doc.remembered("dwg.version"), Some(4.0));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn export_to_a_mesh_file_asks_the_panel_in_the_interface_and_writes_at_once_elsewhere() {
    let folder = std::env::temp_dir().join(format!("curva-meshpanel-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let write = |dialogs: bool, command: &str, name: &str| {
        let file = folder.join(name);
        let mut doc = curva_formats::new_document();
        doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        let mut processor = Processor::default();
        processor.use_file_dialogs(dialogs);
        processor.submit(&mut doc, command);
        processor.submit(&mut doc, &file.display().to_string());
        let asked = processor.current_request().and_then(|r| r.panel);
        let before = file.exists();
        if asked.is_some() {
            processor.submit(&mut doc, "");
        }
        (asked, before, file.exists())
    };
    // The interface: the panel, then Enter writes the file.
    assert_eq!(
        write(true, "Export", "a.stl"),
        (Some(crate::Panel::MeshSettings), false, true)
    );
    // Scripts and the dashed command: written at once, no extra step.
    assert_eq!(write(false, "Export", "b.stl"), (None, true, true));
    assert_eq!(write(true, "-Export", "c.obj"), (None, true, true));
    // A format that does not mesh asks nothing.
    assert_eq!(write(true, "Export", "d.3dm"), (None, true, true));
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_format_s_options_are_asked_before_its_file_is_read_in_the_interface_only() {
    use curva_document::formats::{Done, Format, Formats, Panel as FormatPanel};
    // A format that reads a choice remembered in the model open now.
    fn opened(
        _: &std::path::Path,
        shown: &str,
        from: &Document,
    ) -> Result<(Document, Done), String> {
        let mut doc = Document::default();
        doc.remember("chosen", from.remembered("chosen").unwrap_or(0.0));
        let done = Done {
            key: "done.open",
            args: vec![shown.to_owned()],
        };
        Ok((doc, done))
    }
    let mut formats = Formats::default();
    formats.add(Format {
        open: Some(opened),
        asks: Some(FormatPanel::SketchUpImport),
        ..Format::new("files.skp", &["skp"])
    });
    let formats = std::sync::Arc::new(formats);
    let open = |dialogs: bool| {
        let mut doc = Document::default();
        doc.set_formats(std::sync::Arc::clone(&formats));
        doc.remember("chosen", 7.0);
        let mut processor = Processor::default();
        processor.use_file_dialogs(dialogs);
        processor.submit(&mut doc, "Open");
        processor.submit(&mut doc, "model.skp");
        let asked = processor.current_request().and_then(|r| r.panel);
        if asked.is_some() {
            processor.submit(&mut doc, "");
        }
        // With the interface the file is read on its own thread (#480): wait for it.
        while processor.poll(&mut doc) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        (asked, doc.remembered("chosen"), processor.is_running())
    };
    let panel = crate::Panel::Format(FormatPanel::SketchUpImport);
    assert_eq!(open(true), (Some(panel), Some(7.0), false));
    assert_eq!(open(false), (None, Some(7.0), false));
}

#[test]
fn a_dash_asks_for_the_location_on_the_command_line() {
    let folder = std::env::temp_dir().join(format!("curva-dash-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("dashed.curva");
    let mut doc = Document::default();
    let mut app = Processor::default();
    app.use_file_dialogs(true);
    app.submit(&mut doc, "-SaveAs");
    assert_eq!(app.current_request().map(|r| r.file.is_some()), Some(false));
    app.submit(&mut doc, &path.display().to_string());
    assert!(app.current_request().is_none());
    assert_eq!(doc.path(), Some(path.as_path()));
    std::fs::remove_dir_all(&folder).unwrap();
}

fn near(a: Point, b: Point) -> bool {
    curva_kernel::gap(a, b) < 1e-9
}

fn line_end(doc: &Document) -> Point {
    let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
    points[points.len() - 1]
}

#[test]
fn typed_locks_are_read_before_enter_too() {
    // A distance being typed holds the preview and the click at once (#510): the mouse only
    // gives the direction.
    let mut doc = Document::default();
    let mut processor = Processor::default();
    processor.submit(&mut doc, "line");
    processor.submit(&mut doc, "0,0");
    processor.set_typed(&doc, "5");
    let held = processor.constrained(&doc, [1.0, 1.0, 0.0]);
    let length = (held[0] * held[0] + held[1] * held[1]).sqrt();
    assert!((length - 5.0).abs() < 1e-9, "{held:?}");
    processor.click(&mut doc, [1.0, 1.0, 0.0]);
    assert!(
        processor.take_typed_used(),
        "the command line is cleared once"
    );
    let curve = doc.state().objects[0].curve().unwrap();
    assert!((curve.length().unwrap() - 5.0).abs() < 1e-9);
    // Deleted from the command line, the mouse decides again.
    processor.submit(&mut doc, "line");
    processor.submit(&mut doc, "0,0");
    processor.set_typed(&doc, "5");
    processor.set_typed(&doc, "");
    assert_eq!(
        processor.constrained(&doc, [1.0, 1.0, 0.0]),
        [1.0, 1.0, 0.0]
    );
    // A size along a line takes the number typed, wherever the pointer is.
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for typed in ["box", "0,0", "2,2"] {
        processor.submit(&mut doc, typed);
    }
    processor.set_typed(&doc, "3");
    processor.click(&mut doc, [9.0, 9.0, 40.0]);
    let (low, high) = doc.state().objects[0]
        .shape
        .body()
        .unwrap()
        .bounds()
        .unwrap();
    assert!((high[2] - low[2] - 3.0).abs() < 1e-6, "{low:?} {high:?}");
}

#[test]
fn typed_locks_are_read() {
    assert_eq!(
        parse_lock("25", Unit::Millimetres),
        Some(TypedLock::Distance(25.0))
    );
    assert_eq!(
        parse_lock("<30", Unit::Millimetres),
        Some(TypedLock::Angle(30.0))
    );
    assert_eq!(
        parse_lock("25<30", Unit::Millimetres),
        Some(TypedLock::Both(25.0, 30.0))
    );
    assert_eq!(parse_lock("-5", Unit::Millimetres), None);
    assert_eq!(parse_lock("3,4", Unit::Millimetres), None);
}

#[test]
fn a_typed_distance_holds_while_the_mouse_gives_the_direction() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for line in ["line", "1,1", "25"] {
        processor.submit(&mut doc, line);
    }
    assert!(processor.lock().is_set());
    // The pointer is 3, 4 away; the end is 25 away in that direction.
    processor.click(&mut doc, [4.0, 5.0, 0.0]);
    assert!(
        near(line_end(&doc), [16.0, 21.0, 0.0]),
        "{:?}",
        line_end(&doc)
    );
}

#[test]
fn a_typed_angle_holds_while_the_mouse_gives_the_distance() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for line in ["line", "0,0", "<90"] {
        processor.submit(&mut doc, line);
    }
    processor.click(&mut doc, [3.0, 7.0, 0.0]);
    assert!(
        near(line_end(&doc), [0.0, 7.0, 0.0]),
        "{:?}",
        line_end(&doc)
    );
}

#[test]
fn a_typed_distance_and_angle_place_the_point_at_once() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for line in ["line", "0,0", "10<90"] {
        processor.submit(&mut doc, line);
    }
    assert!(
        near(line_end(&doc), [0.0, 10.0, 0.0]),
        "{:?}",
        line_end(&doc)
    );
}

#[test]
fn solid_previews_come_as_bodies_to_ghost() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for line in ["box", "0,0", "10,10"] {
        processor.submit(&mut doc, line);
    }
    // Choosing the base: no solid yet. A height: one solid, exactly the box Enter would make.
    assert!(processor.preview_bodies(&doc, None, "").is_empty());
    let bodies = processor.preview_bodies(&doc, None, "5");
    assert_eq!(bodies.len(), 1);
    assert!((bodies[0].volume().unwrap() - 500.0).abs() < 1e-6);
    // A fillet's preview is the rounded solid.
    let mut doc = Document::default();
    let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
    doc.select_edges(&[(id, 0)]);
    let mut processor = Processor::default();
    processor.submit(&mut doc, "filletedge");
    processor.submit(&mut doc, "");
    let rounded = processor.preview_bodies(&doc, None, "2");
    assert_eq!(rounded.len(), 1);
    assert!(rounded[0].volume().unwrap() < 1000.0);
    assert!(
        doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap()
            > 999.0
    );
}

#[test]
fn a_height_follows_a_point_off_the_plane() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for line in ["box", "0,0", "10,10"] {
        processor.submit(&mut doc, line);
    }
    // A point snapped 7 above the plane, off to the side, gives a height of 7.
    let above = [30.0, -4.0, 7.0];
    assert_eq!(processor.measure(&doc, above), Some(7.0));
    processor.click(&mut doc, above);
    let volume = doc.state().objects[0]
        .shape
        .body()
        .unwrap()
        .volume()
        .unwrap();
    assert!((volume - 700.0).abs() < 1e-6, "{volume}");
}

#[test]
fn typed_polar_points_are_read_in_the_model_unit() {
    let near = |p: Option<[f64; 3]>, q: [f64; 3]| {
        p.is_some_and(|p| (0..3).all(|i| (p[i] - q[i]).abs() < 1e-9))
    };
    // Millimetres: 5 at 90 degrees from the X direction is 5 along Y.
    assert!(near(
        parse_point("5<90", None, WORLD, Unit::Millimetres),
        [0.0, 5.0, 0.0]
    ));
    // Metres: a bare number is already in the model unit, so the same typed 5 is 5 m.
    assert!(near(
        parse_point("5<90", None, WORLD, Unit::Metres),
        [0.0, 5.0, 0.0]
    ));
    // A typed unit is converted to the model's: 20 mm is 0.02 m.
    assert!(near(
        parse_point("20mm<90", None, WORLD, Unit::Metres),
        [0.0, 0.02, 0.0]
    ));
    // Relative: r is from the last point.
    assert!(near(
        parse_point("r10<0", Some([1.0, 1.0, 0.0]), WORLD, Unit::Millimetres),
        [11.0, 1.0, 0.0]
    ));
    // On a tilted plane the angle is measured in that plane, from its X direction.
    assert!(near(
        parse_point("5<90", None, FRONT, Unit::Millimetres),
        [0.0, 0.0, 5.0]
    ));
    assert_eq!(parse_point("5,5<45", None, WORLD, Unit::Millimetres), None);
    assert_eq!(parse_point("5<", None, WORLD, Unit::Millimetres), None);
}

#[test]
fn typed_points_follow_the_plane() {
    assert_eq!(
        parse_point("3,2", None, FRONT, Unit::Millimetres),
        Some([3.0, 0.0, 2.0])
    );
    assert_eq!(
        parse_point("1,1", None, RAISED, Unit::Millimetres),
        Some([6.0, 6.0, 5.0])
    );
    assert_eq!(
        parse_point("0,0,2", None, RAISED, Unit::Millimetres),
        Some([5.0, 5.0, 7.0])
    );
}

#[test]
fn relative_points_follow_the_plane_from_the_last_point() {
    let last = Some([1.0, 1.0, 1.0]);
    assert_eq!(
        parse_point("r3,2", last, FRONT, Unit::Millimetres),
        Some([4.0, 1.0, 3.0])
    );
}

#[test]
fn w_means_world_coordinates_whatever_the_plane() {
    assert_eq!(
        parse_point("w3,2", None, RAISED, Unit::Millimetres),
        Some([3.0, 2.0, 0.0])
    );
    assert_eq!(
        parse_point("w1,2,3", None, FRONT, Unit::Millimetres),
        Some([1.0, 2.0, 3.0])
    );
}

#[test]
fn a_typed_point_uses_the_plane_being_drawn_on() {
    let mut doc = Document::default();
    doc.set_work_origin([0.0, 0.0, 10.0]);
    let mut processor = Processor::default();
    for typed in ["line", "0,0", "1,0"] {
        processor.submit(&mut doc, typed);
    }
    let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
    assert_eq!(points[0], [0.0, 0.0, 10.0]);
}
#[test]
fn points_read_like_rhino() {
    assert_eq!(
        parse_point("1,2", None, WORLD, Unit::Millimetres),
        Some([1.0, 2.0, 0.0])
    );
    assert_eq!(
        parse_point("1,2,3", None, WORLD, Unit::Millimetres),
        Some([1.0, 2.0, 3.0])
    );
    let last = Some([10.0, 10.0, 10.0]);
    assert_eq!(
        parse_point("r1,2", last, WORLD, Unit::Millimetres),
        Some([11.0, 12.0, 10.0])
    );
    assert_eq!(
        parse_point("@1,2,3", last, WORLD, Unit::Millimetres),
        Some([11.0, 12.0, 13.0])
    );
    assert_eq!(parse_point("abc", None, WORLD, Unit::Millimetres), None);
    assert_eq!(parse_point("1,2,3,4", None, WORLD, Unit::Millimetres), None);
}

#[test]
fn enter_on_an_empty_line_repeats_the_last_command() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for typed in ["line", "0,0", "1,0"] {
        processor.submit(&mut doc, typed);
    }
    for typed in ["", "0,0", "0,1"] {
        processor.submit(&mut doc, typed);
    }
    assert_eq!(doc.state().objects.len(), 2);
}

#[test]
fn a_length_option_says_its_unit_in_the_prompt() {
    let mut doc = Document::default();
    let line = doc.add(curva_kernel::Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).unwrap());
    doc.select(&[line]);
    let mut processor = Processor::default();
    processor.submit(&mut doc, "wallfromcurves");
    processor.submit(&mut doc, "height");
    let question = processor.question().unwrap_or_default();
    assert!(question.contains("3000 mm"), "{question}");
}

#[test]
fn a_length_default_shows_its_real_size_in_a_metre_model() {
    let mut doc = Document::default();
    doc.set_unit(curva_document::Unit::Metres, false);
    let line = doc.add(curva_kernel::Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
    doc.select(&[line]);
    let mut processor = Processor::default();
    processor.submit(&mut doc, "wallfromcurves");
    processor.submit(&mut doc, "height");
    let question = processor.question().unwrap_or_default();
    assert!(question.contains("<3 m>"), "{question}");
}

#[test]
fn the_start_of_an_option_is_enough_when_only_one_option_has_it() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for line in ["polyline", "0,0", "5,0", "5,5", "c"] {
        processor.submit(&mut doc, line);
    }
    assert!(!processor.is_running());
    assert!(matches!(
        doc.state().objects[0].curve().unwrap(),
        curva_kernel::Curve::Polyline { closed: true, .. }
    ));
    let id = doc.state().objects[0].id;
    doc.select(&[id]);
    for line in ["setpt", "SetX"] {
        processor.submit(&mut doc, line);
    }
    let before = processor.log().len();
    // `set` starts all three options, so it is not taken as any of them.
    processor.submit(&mut doc, "set");
    assert!(processor.is_running());
    assert!(processor.log().len() > before);
}

#[test]
fn an_unknown_command_is_reported() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    processor.submit(&mut doc, "nonsense");
    assert!(processor.log()[0].contains("nonsense"));
    assert!(!processor.is_running());
}

/// Errors are known as errors, so the command bar can show them in red, apart from notes.
#[test]
fn errors_are_marked_and_notes_are_not() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    processor.note("Saved".to_owned());
    processor.submit(&mut doc, "nonsense");
    assert!(!processor.is_error_line(0));
    assert!(processor.is_error_line(1));
}

#[test]
fn a_bad_answer_asks_again() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    processor.submit(&mut doc, "line");
    processor.submit(&mut doc, "not a point");
    assert!(processor.is_running());
    processor.submit(&mut doc, "0,0");
    processor.submit(&mut doc, "1,0");
    assert_eq!(doc.state().objects.len(), 1);
}

#[test]
fn clicks_answer_point_steps_and_measure_distances() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    processor.submit(&mut doc, "circle");
    processor.click(&mut doc, [1.0, 1.0, 0.0]);
    processor.click(&mut doc, [4.0, 5.0, 0.0]);
    let radius = match doc.state().objects[0].curve().unwrap() {
        curva_kernel::Curve::Circle { radius, .. } => *radius,
        _ => 0.0,
    };
    assert!((radius - 5.0).abs() < 1e-12);
}

#[test]
fn cancel_discards_the_commands_changes() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for typed in ["line", "0,0", "1,0"] {
        processor.submit(&mut doc, typed);
    }
    let before = doc.state().clone();
    // A command that has placed nothing leaves the model as it was.
    for typed in ["line", "3,3"] {
        processor.submit(&mut doc, typed);
    }
    processor.cancel(&mut doc);
    assert_eq!(doc.state(), &before);
}

#[test]
fn cancel_keeps_the_copies_already_placed_as_rhino_does() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for typed in ["line", "0,0", "1,0"] {
        processor.submit(&mut doc, typed);
    }
    doc.select(&[0]);
    for typed in ["copy", "0,0", "5,0"] {
        processor.submit(&mut doc, typed);
    }
    processor.cancel(&mut doc);
    assert_eq!(doc.state().objects.len(), 2);
    // One undo takes the copy away.
    assert!(doc.undo());
    assert_eq!(doc.state().objects.len(), 1);
}

#[test]
fn a_whole_command_is_one_undo_step() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    for typed in ["line", "0,0", "1,0"] {
        processor.submit(&mut doc, typed);
    }
    let before = doc.state().clone();
    doc.select(&[0]);
    for typed in ["copy", "0,0", "5,0", "9,0", ""] {
        processor.submit(&mut doc, typed);
    }
    assert_eq!(doc.state().objects.len(), 3);
    processor.submit(&mut doc, "undo");
    assert_eq!(doc.state(), &before);
}
