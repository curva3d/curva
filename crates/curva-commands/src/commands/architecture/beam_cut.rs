//! BeamCut: a beam's end cut square, vertical or at an angle, picked per end.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::member_cuts::{EndCut, set_end_cut};
use curva_architecture::members::{BEAM_TYPE, PATH};
use curva_document::Shape;
use curva_kernel::Point;

const END: &str = "End";
const CUT: &str = "Cut";
const START: &str = "Start";
const END_WORD: &str = "End";
const SQUARE: &str = "Square";
const VERTICAL: &str = "Vertical";
const ANGLE: &str = "Angle";

const CUT_OPTIONS: &[OptionDef] = &[OptionDef::name(END, START), OptionDef::name(CUT, SQUARE)];

/// The recipe for `BeamCut`: pick a beam, choose its end and the cut, and an angle when the cut is
/// by angle.
#[derive(Default)]
pub struct BeamCut;

impl Recipe for BeamCut {
    const NAME: &'static str = "beamcut";
    const OPTIONS: &'static [OptionDef] = CUT_OPTIONS;

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            END => Some(vec![START.to_owned(), END_WORD.to_owned()]),
            CUT => Some(vec![
                SQUARE.to_owned(),
                VERTICAL.to_owned(),
                ANGLE.to_owned(),
            ]),
            _ => None,
        }
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.beamcut.pick").one()];
        if cx.name(CUT) == ANGLE {
            steps.push(StepDef::number("prompt.beamcut.angle"));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let Some(&id) = ids.first() else {
            return Ok(Made::default());
        };
        let Some(object) = cx.doc.opo_object(id) else {
            return Ok(Made::default());
        };
        if object.opo_type != BEAM_TYPE {
            return Err(Message::new("error.beamcut.notbeam"));
        }
        // A cut needs the beam's straight line from its first point to its last: a curved or bent
        // line is refused, as the beam command refuses it.
        let path: [Point; 2] = match object.inputs.get(PATH).map(Vec::as_slice) {
            Some([a, b]) => [*a, *b],
            _ => return Err(Message::new("error.beamcut.notstraight")),
        };
        let end = usize::from(cx.name(END) == END_WORD);
        let cut = match cx.name(CUT).as_str() {
            VERTICAL => EndCut::Vertical,
            ANGLE => EndCut::Angle(cx.values.iter().find_map(Value::number).unwrap_or(0.0)),
            _ => EndCut::Square,
        };
        let mut values = object.values.clone();
        if !set_end_cut(&mut values, &path, end, cut) {
            return Err(Message::new("error.beamcut.nonormal"));
        }
        let mut changed = object.clone();
        changed.values = values;
        Ok(Made {
            replace: vec![(id, Shape::Opo(changed))],
            ..Made::default()
        })
    }
}
