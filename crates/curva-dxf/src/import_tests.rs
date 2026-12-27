//! Tests of the DXF import (see `import.rs`).

use super::*;
/// A text whose style names a TrueType file keeps the font by name; a shape font is left out
/// and said so.
#[test]
fn a_text_keeps_its_style_font_or_says_it_cannot() {
    let style = |file: &str| {
        format!(
            "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nSTYLE\n70\n1\n0\nSTYLE\n2\nNote\n70\n0\n40\n0\n41\n1\n50\n0\n71\n0\n42\n2.5\n3\n{file}\n4\n\n0\nENDTAB\n0\nENDSEC\n"
        )
    };
    let entities = "0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\n0\n10\n0\n20\n0\n30\n0\n40\n10\n1\nOak\n7\nNote\n0\nENDSEC\n0\nEOF\n";
    let read_text = |file: &str| {
        let text = format!("{}{}", style(file), entities);
        let cad = crate::read(text.as_bytes(), Format::Dxf).unwrap();
        let mut doc = Document::default();
        let report = import(&cad, &mut doc);
        (doc, report)
    };
    let (doc, report) = read_text("arial.ttf");
    match &doc.state().objects[0].shape {
        Shape::Annotation(Annotation::Text(t)) => assert_eq!(t.font.as_deref(), Some("arial")),
        other => panic!("a text, not {other:?}"),
    }
    assert!(
        !report.summary().contains("text fonts"),
        "{}",
        report.summary()
    );
    let (_, report) = read_text("romans.shx");
    assert!(
        report.summary().contains("text fonts"),
        "{}",
        report.summary()
    );
}

/// A reference to another file is not read, and the import says how many it left out, instead
/// of placing an empty block where the reference was.
#[test]
fn an_external_reference_is_left_out_and_said_so() {
    let text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n8\n0\n2\nXRefPlan\n70\n4\n1\nother.dxf\n10\n0\n20\n0\n30\n0\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\n0\n2\nXRefPlan\n10\n500\n20\n0\n30\n0\n0\nENDSEC\n0\nEOF\n";
    let cad = crate::read(text.as_bytes(), Format::Dxf).unwrap();
    let mut doc = Document::default();
    let report = import(&cad, &mut doc);
    assert_eq!(doc.state().objects.len(), 0, "no instance of the reference");
    assert!(
        report.summary().contains("left out 1 external references"),
        "{}",
        report.summary()
    );
}

#[test]
fn a_dwg_that_reads_whole_leaves_nothing_out() {
    let mut doc = Document::default();
    doc.add_shape_on(
        Shape::Curve(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap()),
        None,
    );
    let (bytes, _) = export(&doc, None, Format::Dwg).unwrap();
    let drawing = read_drawing(&bytes, Format::Dwg).unwrap();
    assert!(drawing.lost.is_none());
    let mut back = Document::default();
    let report = import(&drawing.cad, &mut back);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
}

#[test]
fn bytes_that_are_not_a_drawing_are_an_error() {
    for bytes in [&b""[..], &b"not a drawing at all"[..]] {
        assert!(read_drawing(bytes, Format::Dwg).is_err());
    }
}

#[test]
fn a_dwg_the_reader_refuses_gets_its_plain_key_and_keeps_its_own_words() {
    match read_drawing(b"not a drawing at all", Format::Dwg) {
        Err(ReadFailure::Refused { key, reader }) => {
            assert_eq!(key, NOT_A_DWG);
            assert!(reader.contains("Unsupported CAD version"), "{reader}");
        }
        Err(other) => panic!("expected a refused DWG, got {other:?}"),
        Ok(_) => panic!("a file that is not a DWG was read"),
    }
}

#[test]
fn an_empty_dwg_is_incomplete_rather_than_unsupported() {
    match read_drawing(&[], Format::Dwg) {
        Err(ReadFailure::Refused { key, .. }) => assert_eq!(key, INCOMPLETE),
        Err(other) => panic!("expected a refused DWG, got {other:?}"),
        Ok(_) => panic!("an empty file was read"),
    }
}

#[test]
fn the_key_follows_the_readers_error() {
    let cut_off = std::io::Error::new(
        std::io::ErrorKind::UnexpectedEof,
        "failed to fill whole buffer",
    );
    assert_eq!(
        refusal_key(&DxfError::UnsupportedVersion("AC1009".to_owned())),
        NOT_A_DWG
    );
    assert_eq!(refusal_key(&DxfError::Io(cut_off)), INCOMPLETE);
    assert_eq!(
        refusal_key(&DxfError::Parse("bad record".to_owned())),
        UNREADABLE
    );
}

/// A DXF in centimetres comes in at its real size: a 100-unit line is 1000 mm. Curva has no
/// centimetre unit, so the drawing is scaled to millimetres when it is read.
#[test]
fn a_drawing_in_centimetres_comes_in_at_its_real_size() {
    let text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n5\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n30\n0\n11\n100\n21\n0\n31\n0\n0\nENDSEC\n0\nEOF\n";
    let cad = crate::read(text.as_bytes(), Format::Dxf).unwrap();
    let mut doc = Document::default();
    import(&cad, &mut doc);
    let bounds = doc.state().objects[0].shape.bounds().unwrap();
    assert!((bounds.1[0] - 1000.0).abs() < 1e-6, "{bounds:?}");
    assert_eq!(doc.state().unit, curva_document::Unit::Millimetres);
}
