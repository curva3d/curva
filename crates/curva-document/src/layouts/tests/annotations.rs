use super::*;

/// A rectangle of a detail's frame, from `x` along the sheet.
fn frame_outline(x: f64) -> Curve {
    Curve::polyline(
        vec![
            [x, 10.0, 0.0],
            [x + 90.0, 10.0, 0.0],
            [x + 90.0, 80.0, 0.0],
            [x, 80.0, 0.0],
        ],
        true,
    )
    .unwrap()
}

/// A detail of `scale` framed by `frame`, shown from the top.
fn detail_of_frame(frame: u64, scale: f64) -> Detail {
    Detail {
        frame,
        projection: "Top".to_owned(),
        target: [0.0; 3],
        distance: 100.0,
        scale: Some(scale),
        display: "Wireframe".to_owned(),
        locked: false,
        hidden_layers: Vec::new(),
        look: None,
    }
}

/// The scale bar on sheet `sheet`.
fn scale_bar_on(doc: &Document, sheet: u64) -> ScaleBar {
    doc.state()
        .objects
        .iter()
        .filter(|o| o.space == Some(sheet))
        .find_map(|o| match &o.shape {
            Shape::Annotation(Annotation::ScaleBar(bar)) => Some(bar.clone()),
            _ => None,
        })
        .expect("the sheet has a scale bar")
}

/// The north arrow on sheet `sheet`.
fn north_arrow_on(doc: &Document, sheet: u64) -> NorthArrow {
    doc.state()
        .objects
        .iter()
        .filter(|o| o.space == Some(sheet))
        .find_map(|o| match &o.shape {
            Shape::Annotation(Annotation::NorthArrow(arrow)) => Some(arrow.clone()),
            _ => None,
        })
        .expect("the sheet has a north arrow")
}

/// The scale of the detail that the frame `bar` names is on, found by the frame's id.
fn scale_named_by(doc: &Document, bar: &ScaleBar) -> Option<f64> {
    doc.state()
        .layouts
        .iter()
        .flat_map(|l| &l.details)
        .find(|d| d.frame == bar.detail)
        .and_then(|d| d.scale)
}

#[test]
fn a_copied_scale_bar_and_north_arrow_name_the_copys_own_frame() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    let frame = doc.add(frame_outline(10.0));
    doc.add_detail(sheet, detail_of_frame(frame, 0.02));
    doc.add_annotation(Annotation::ScaleBar(ScaleBar {
        at: index_corner(),
        detail: frame,
        length: None,
        divisions: 0,
    }));
    doc.add_annotation(Annotation::NorthArrow(NorthArrow {
        at: index_corner(),
        detail: Some(frame),
    }));
    doc.set_space(None);

    let copy = doc.copy_layout(sheet, "Copy".to_owned()).unwrap();
    let copy_frame = doc.details_on(copy)[0].0.frame;
    assert_ne!(copy_frame, frame);

    let bar = scale_bar_on(&doc, copy);
    assert_eq!(
        bar.detail, copy_frame,
        "the copy's bar names the copy's frame"
    );
    assert_eq!(scale_named_by(&doc, &bar), Some(0.02));
    assert_eq!(north_arrow_on(&doc, copy).detail, Some(copy_frame));
    // The original keeps naming its own frame.
    assert_eq!(scale_bar_on(&doc, sheet).detail, frame);
    assert_eq!(north_arrow_on(&doc, sheet).detail, Some(frame));
}

#[test]
fn a_duplicated_scale_bar_names_a_frame_on_the_copy_and_not_a_dangling_one() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(sheet));
    let frame = doc.add(frame_outline(10.0));
    doc.add_detail(sheet, detail_of_frame(frame, 0.02));
    doc.add_annotation(Annotation::ScaleBar(ScaleBar {
        at: index_corner(),
        detail: frame,
        length: None,
        divisions: 0,
    }));
    doc.set_space(None);

    let copy = doc.duplicate_layout(sheet, "Copy".to_owned()).unwrap();
    let bar = scale_bar_on(&doc, copy);
    assert_ne!(bar.detail, frame);
    assert_eq!(
        doc.state().object(bar.detail).map(|o| o.space),
        Some(Some(copy)),
        "the bar's frame is on the copy"
    );
}

#[test]
fn a_pasted_scale_bar_names_the_pasted_frame_and_not_another_detail_with_the_same_id() {
    let mut colleague = Document::default();
    let theirs = colleague.add_layout("Theirs".to_owned(), paper_size("A3").unwrap(), true);
    colleague.set_space(Some(theirs));
    let frame = colleague.add(frame_outline(10.0));
    colleague.add_detail(theirs, detail_of_frame(frame, 0.02));
    colleague.add_annotation(Annotation::ScaleBar(ScaleBar {
        at: index_corner(),
        detail: frame,
        length: None,
        divisions: 0,
    }));
    colleague.set_space(None);

    // This file's first object has the same id as their frame, and a detail of another scale.
    let mut doc = Document::default();
    let mine = doc.add_layout("Mine".to_owned(), paper_size("A3").unwrap(), true);
    doc.set_space(Some(mine));
    let other = doc.add(frame_outline(200.0));
    assert_eq!(other, frame, "both files number their first object alike");
    doc.add_detail(mine, detail_of_frame(other, 0.5));
    doc.set_space(None);

    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();
    let bar = scale_bar_on(&doc, pasted);
    assert_ne!(bar.detail, other, "not this file's detail");
    assert_eq!(
        doc.state().object(bar.detail).map(|o| o.space),
        Some(Some(pasted)),
        "the bar names the pasted frame"
    );
    // Their detail comes over with the pasted frame, so the bar shows its scale.
    assert_eq!(scale_named_by(&doc, &bar), Some(0.02));
}

#[test]
fn a_pasted_sheet_keeps_its_detail_at_its_scale_on_the_pasted_frame() {
    let mut colleague = Document::default();
    let theirs = colleague.add_layout("Theirs".to_owned(), paper_size("A3").unwrap(), true);
    colleague.set_space(Some(theirs));
    let frame = colleague.add(frame_outline(10.0));
    colleague.add_detail(theirs, detail_of_frame(frame, 0.02));
    colleague.add_annotation(Annotation::ScaleBar(ScaleBar {
        at: index_corner(),
        detail: frame,
        length: None,
        divisions: 0,
    }));
    colleague.set_space(None);

    let mut doc = Document::default();
    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();

    let details = doc.details_on(pasted);
    assert_eq!(details.len(), 1, "the detail comes over");
    let (detail, _) = &details[0];
    assert_eq!(detail.scale, Some(0.02));
    assert_eq!(
        doc.state().object(detail.frame).map(|o| o.space),
        Some(Some(pasted)),
        "its frame is an object on the pasted sheet"
    );
    let bar = scale_bar_on(&doc, pasted);
    assert_eq!(
        bar.detail, detail.frame,
        "the pasted scale bar names that frame"
    );
    assert_eq!(scale_named_by(&doc, &bar), Some(0.02));
}

/// A named annotation style with the given text height, in millimetres.
fn style_named(name: &str, text_height: f64) -> AnnotationStyle {
    AnnotationStyle {
        id: 0,
        name: name.to_owned(),
        font: None,
        text_height,
        imperial: false,
        arrow_size: None,
        extension_offset: None,
        extension_extension: None,
        text_gap: None,
        linear_resolution: None,
    }
}

/// The annotation style of the first annotation on sheet `sheet`.
fn style_of_note_on(doc: &Document, sheet: u64) -> u64 {
    doc.state()
        .objects
        .iter()
        .filter(|o| o.space == Some(sheet))
        .find_map(|o| match &o.shape {
            Shape::Annotation(a) => Some(a.style()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_pasted_note_keeps_the_height_of_its_style_from_the_other_file() {
    // Their style is 4 (the first one they add after the four ISO ones), 4 mm high.
    let mut colleague = Document::default();
    let big = colleague.add_annotation_style(style_named("Notes 4", 4.0));
    assert_eq!(big, 4);
    let theirs = colleague.add_layout("Notes".to_owned(), paper_size("A3").unwrap(), true);
    colleague.set_space(Some(theirs));
    colleague.add_annotation(Annotation::Text(Text {
        content: "Note".to_owned(),
        style: big,
        ..index_corner()
    }));
    colleague.set_space(None);

    // This set lacks "Notes 4", and its own style 4 is another one, 7 mm high.
    let mut doc = Document::default();
    let titles = doc.add_annotation_style(style_named("Titles 7", 7.0));
    assert_eq!(titles, 4, "this set's style 4 is not theirs");

    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();

    let style = style_of_note_on(&doc, pasted);
    assert_eq!(style, 5, "added under the next free id");
    assert_eq!(doc.annotation_style(style).name, "Notes 4");
    assert!((doc.annotation_style(style).text_height - 4.0).abs() < 1e-12);
    assert_eq!(
        doc.annotation_styles().len(),
        6,
        "four ISO, Titles 7, Notes 4"
    );
    assert!((doc.annotation_style(titles).text_height - 7.0).abs() < 1e-12);
    assert_eq!(doc.annotation_style(titles).name, "Titles 7");
}

#[test]
fn a_pasted_note_uses_this_sets_style_when_it_has_the_same_name_and_settings() {
    let mut colleague = Document::default();
    let big = colleague.add_annotation_style(style_named("Notes 4", 4.0));
    let theirs = colleague.add_layout("Notes".to_owned(), paper_size("A3").unwrap(), true);
    colleague.set_space(Some(theirs));
    colleague.add_annotation(Annotation::Text(Text {
        content: "Note".to_owned(),
        style: big,
        ..index_corner()
    }));
    colleague.set_space(None);

    let mut doc = Document::default();
    let same = doc.add_annotation_style(style_named("Notes 4", 4.0));
    assert_eq!(doc.annotation_styles().len(), 5);

    let pasted = doc.paste_sheet(&colleague, theirs, None).unwrap();

    assert_eq!(style_of_note_on(&doc, pasted), same);
    assert_eq!(doc.annotation_styles().len(), 5, "no style is added");
}
