//! The `RailingGap` command: pick a railing, then click the two ends of a gap in it. The gap is
//! checked (see `railing_gaps::check_gap`) and a refused one says why, and asks again. Options set a
//! gate for the next gap (`Gate`, with `Start` or `End` for its hinge and `Left` or `Right` for its
//! swing); `Remove` takes the gap a click lands in away. Enter or Escape ends it.

use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_architecture::railing_gaps::{
    Gap, GapRefusal, Gate, HingeEnd, Swing, check_corner, check_gap, distance_along,
    gaps_from_values, gaps_to_values,
};
use curva_architecture::railings::{RAILING_TYPE, corner_within, stretch};
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::{Curve, Point};

/// The words the command line takes at a point.
const OPTIONS: &[&str] = &["Gate", "Remove", "Start", "End", "Left", "Right"];

/// The least distance from a railing's end a gap may stop at, in millimetres.
const MIN_END_MM: f64 = 100.0;

/// `RailingGap`: makes a gap, optionally a gate, in a railing, or removes one.
#[derive(Default)]
pub struct RailingGap {
    railing: Option<u64>,
    first: Option<f64>,
    removing: bool,
    gate: bool,
    hinge: Option<HingeEnd>,
    swing: Option<Swing>,
}

impl Command for RailingGap {
    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        self.gap_preview(doc, live)
    }

    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(railing) = self.railing else {
            return match answer {
                Some(Answer::Objects(list)) => self.pick(doc, &list),
                _ => Step::Ask(Request::new("prompt.railinggap.railing", Kind::Objects)),
            };
        };
        match answer {
            Some(Answer::Option(word)) => {
                self.option(word);
                self.ask(self.prompt())
            }
            Some(Answer::Point(at)) => self.point(doc, railing, at),
            _ => Step::Done(Some(Message::new("done.railinggap"))),
        }
    }
}

impl RailingGap {
    /// The railing is the first chosen railing.
    fn pick(&mut self, doc: &mut Document, list: &[u64]) -> Step {
        let Some(&railing) = list.iter().find(|id| {
            doc.opo_object(**id)
                .is_some_and(|o| o.opo_type == RAILING_TYPE)
        }) else {
            return Step::Failed(Message::new("error.railinggap.not_railing"));
        };
        self.railing = Some(railing);
        self.ask(self.prompt())
    }

    /// The gap as it would be made if the next click were at the cursor: the stretch from the first
    /// end to the cursor, drawn as the gap's line. Nothing is changed.
    fn gap_preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let (Some(railing), Some(first), Some(at), false) =
            (self.railing, self.first, live.cursor, self.removing)
        else {
            return Vec::new();
        };
        let Some(object) = doc.opo_object(railing) else {
            return Vec::new();
        };
        let path = object.inputs.get(PATH).cloned().unwrap_or_default();
        let there = distance_along(&path, at);
        let (from, to) = (first.min(there), first.max(there));
        let points: Vec<Point> = stretch(&path, from, to);
        Curve::polyline(points, false).map(|c| vec![c]).unwrap_or_default()
    }

    /// The prompt for the next click: the first end, the other end, or the gap to remove.
    fn prompt(&self) -> &'static str {
        if self.removing {
            "prompt.railinggap.remove"
        } else if self.first.is_some() {
            "prompt.railinggap.second"
        } else {
            "prompt.railinggap.first"
        }
    }

    fn ask(&self, prompt: &'static str) -> Step {
        Step::Ask(Request {
            options: OPTIONS.to_vec(),
            allow_empty: true,
            ..Request::new(prompt, Kind::Point)
        })
    }

    /// Sets what the next gap is: a gate or not, its hinge and swing, or removing gaps.
    fn option(&mut self, word: &str) {
        match word {
            "Gate" => self.gate = !self.gate,
            "Remove" => {
                self.removing = !self.removing;
                self.first = None;
            }
            "Start" => self.hinge = Some(HingeEnd::Start),
            "End" => self.hinge = Some(HingeEnd::End),
            "Left" => self.swing = Some(Swing::Left),
            "Right" => self.swing = Some(Swing::Right),
            _ => {}
        }
    }

    /// A click on the railing: removes the gap it lands in, or sets an end of the next gap.
    fn point(&mut self, doc: &mut Document, railing: u64, at: Point) -> Step {
        let Some(object) = doc.opo_object(railing) else {
            return Step::Done(Some(Message::new("done.railinggap")));
        };
        let path = object.inputs.get(PATH).cloned().unwrap_or_default();
        let values = object.values.clone();
        let unit = doc.state().unit.millimetres();
        let Some(&end) = path.last() else {
            return self.ask(self.prompt());
        };
        let total = distance_along(&path, end);
        let d = distance_along(&path, at);
        let existing = gaps_from_values(&values, unit);
        if self.removing {
            let Some(index) = existing.iter().position(|g| g.from <= d && d <= g.to) else {
                return self.ask("prompt.railinggap.no_gap");
            };
            let mut kept = existing;
            kept.remove(index);
            write(doc, railing, &kept, unit);
            return self.ask(self.prompt());
        }
        let Some(first) = self.first.take() else {
            self.first = Some(d);
            return self.ask(self.prompt());
        };
        let gate = self.gate.then(|| Gate {
            hinge: self.hinge.unwrap_or(HingeEnd::Start),
            swing: self.swing.unwrap_or(Swing::Left),
        });
        let new = Gap {
            from: first.min(d),
            to: first.max(d),
            gate,
        };
        let corner = corner_within(&path, new.from, new.to);
        let verdict = check_gap(total, MIN_END_MM / unit, &existing, &new)
            .and_then(|()| check_corner(&new, corner));
        match verdict {
            Ok(()) => {
                let mut gaps = existing;
                gaps.push(new);
                write(doc, railing, &gaps, unit);
                self.ask(self.prompt())
            }
            Err(refusal) => {
                // The first end stays, so the next click tries the other end again.
                self.first = Some(first);
                self.ask(refusal_prompt(refusal))
            }
        }
    }
}

/// Writes the railing's gaps into its values, in OPO's metres.
fn write(doc: &mut Document, railing: u64, gaps: &[Gap], unit: f64) {
    let saved = gaps_to_values(gaps, unit);
    doc.edit_opo(railing, |o| {
        o.values.insert("gaps".to_owned(), saved);
    });
}

/// The prompt that says why a gap was refused.
fn refusal_prompt(refusal: GapRefusal) -> &'static str {
    match refusal {
        GapRefusal::Outside => "prompt.railinggap.outside",
        GapRefusal::Overlaps => "prompt.railinggap.overlaps",
        GapRefusal::TooCloseToEnd => "prompt.railinggap.too_close",
        GapRefusal::Corner => "prompt.railinggap.corner",
    }
}
