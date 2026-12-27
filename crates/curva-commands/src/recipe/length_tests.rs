//! Remembered lengths: kept in millimetres, so a length reads back as the same size whatever the
//! model's unit is at the time (the hand-worked values are in each test's comments).

use super::*;
use curva_document::Unit;

/// A recipe with one length option, `Length`, a plain distance (the model's unit).
#[derive(Default)]
struct Lengths;

impl Recipe for Lengths {
    const NAME: &'static str = "lengthstest";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::distance("Length", 1.0, false)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        Vec::new()
    }

    fn make(&self, _cx: &Context<'_>) -> Result<Made, Message> {
        Ok(Made::default())
    }
}

fn lengths(doc: &Document) -> Context<'_> {
    Context {
        doc,
        values: &[],
        mode: None,
        command: Lengths::NAME,
        options: Lengths::OPTIONS,
        settings: &[],
        plane: None,
        held: None,
        previewing: false,
        answered: 0,
        cursor: None,
        set_aside: &[],
        flipped: &[],
        default_number: |_, _, _| None,
    }
}

#[test]
fn a_length_typed_in_millimetres_is_offered_as_metres_in_a_metre_model() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    // 3000 typed in a millimetre model: 3000 × 1 = 3000 mm kept.
    keep_number(&mut doc, "lengthstest.length", 3000.0, true);
    assert_eq!(doc.remembered("lengthstest.length"), Some(3000.0));
    assert_eq!(lengths(&doc).number("Length"), 3000.0);
    // In a metre model: 3000 mm / 1000 = 3.0 m.
    doc.set_unit(Unit::Metres, false);
    assert_eq!(lengths(&doc).number("Length"), 3.0);
}

#[test]
fn a_length_typed_in_metres_comes_back_as_the_same_size_in_millimetres() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    // 2.0 typed in a metre model: 2.0 × 1000 = 2000 mm kept.
    keep_number(&mut doc, "lengthstest.length", 2.0, true);
    assert_eq!(doc.remembered("lengthstest.length"), Some(2000.0));
    assert_eq!(lengths(&doc).number("Length"), 2.0);
    // Back in a millimetre model: 2000 mm / 1 = 2000.
    doc.set_unit(Unit::Millimetres, false);
    assert_eq!(lengths(&doc).number("Length"), 2000.0);
}

#[test]
fn a_length_survives_a_unit_change_and_back() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    // 3000 mm kept.
    keep_number(&mut doc, "lengthstest.length", 3000.0, true);
    // Metre model: 3000 / 1000 = 3.0.
    doc.set_unit(Unit::Metres, false);
    assert_eq!(lengths(&doc).number("Length"), 3.0);
    // Back to millimetres: 3000 / 1 = 3000 again.
    doc.set_unit(Unit::Millimetres, false);
    assert_eq!(lengths(&doc).number("Length"), 3000.0);
}

#[test]
fn a_number_that_is_not_a_length_is_kept_as_it_is() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    // A plain number such as an angle or a count: 45 kept as 45 in any unit.
    keep_number(&mut doc, "lengthstest.angle", 45.0, false);
    assert_eq!(doc.remembered("lengthstest.angle"), Some(45.0));
    assert_eq!(kept_number(&doc, "lengthstest.angle", false), Some(45.0));
}
