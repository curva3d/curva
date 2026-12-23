//! `PrintWidth` refuses a width that is not a finite number of millimetres, 0 or more: the
//! command line says why, and the objects keep the width they had (#1143).

use curva_commands::Processor;
use curva_document::Document;

#[test]
fn a_width_that_cannot_be_set_is_refused_with_the_reason_and_the_old_one_stays() {
    let mut doc = Document::default();
    let mut processor = Processor::default();
    processor.submit(&mut doc, "line");
    processor.submit(&mut doc, "0,0");
    processor.submit(&mut doc, "10,0");
    let id = doc.state().objects[0].id;

    doc.select(&[id]);
    processor.submit(&mut doc, "PrintWidth");
    processor.submit(&mut doc, "0.35");
    assert_eq!(doc.print_width_of(id), Some(0.35));

    for typed in ["NaN", "inf", "-1"] {
        doc.select(&[id]);
        processor.submit(&mut doc, "PrintWidth");
        processor.submit(&mut doc, typed);
        assert_eq!(doc.print_width_of(id), Some(0.35), "{typed} was set");
        let last = processor.log().len() - 1;
        assert!(processor.is_error_line(last), "{typed} was not an error");
        assert!(
            processor.log()[last].contains(typed),
            "{typed} is not named"
        );
        assert!(
            processor.log()[last].contains("is not a print width"),
            "no reason given for {typed}"
        );
    }
}
