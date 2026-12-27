//! `MatchViewSettings`: makes other views look as one view does. The settings to copy are chosen
//! first (each on or off, and kept for the next match), then the source view by name, then the
//! views to match by name, one by one, until Enter. Sheets' details showing a matched view follow it.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::view_match::MatchOptions;

const SCALE: &str = "Scale";
const LAYERS: &str = "Layers";
const DISPLAY: &str = "Display";
const CUT: &str = "Cut";
const PLAN_STYLE: &str = "PlanStyle";
const NEXT: &str = "Next";

/// The running command.
#[derive(Default)]
pub struct MatchViewSettings {
    /// Whether the settings are settled, so the source is asked for.
    settled: bool,
    /// The source view, once named.
    source: Option<u64>,
    /// The name of the source, for the done line.
    source_name: String,
    /// The views to match, in the order named.
    targets: Vec<u64>,
}

/// On or off, as the prompt shows the settings.
fn word(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn settings_line(options: MatchOptions) -> String {
    format!(
        "{SCALE} {}, {LAYERS} {}, {DISPLAY} {}, {CUT} {}, {PLAN_STYLE} {}",
        word(options.scale),
        word(options.layers),
        word(options.display),
        word(options.cut),
        word(options.plan_style)
    )
}

fn options_prompt(doc: &Document) -> Step {
    let line = settings_line(doc.match_options);
    Step::Ask(Request {
        prompt: Message::with("prompt.matchview.options", vec![line]),
        options: vec![SCALE, LAYERS, DISPLAY, CUT, PLAN_STYLE, NEXT],
        ..Request::new("prompt.matchview.options", Kind::Choice)
    })
}

fn source_prompt() -> Step {
    Step::Ask(Request::new("prompt.matchview.source", Kind::Path))
}

fn targets_prompt() -> Step {
    Step::Ask(Request {
        allow_empty: true,
        ..Request::new("prompt.matchview.targets", Kind::Path)
    })
}

impl Command for MatchViewSettings {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if !self.settled {
            return match answer {
                None => options_prompt(doc),
                Some(Answer::Option(NEXT)) => {
                    self.settled = true;
                    source_prompt()
                }
                Some(Answer::Option(choice)) => {
                    let mut options = doc.match_options;
                    match choice {
                        SCALE => options.scale = !options.scale,
                        LAYERS => options.layers = !options.layers,
                        DISPLAY => options.display = !options.display,
                        CUT => options.cut = !options.cut,
                        PLAN_STYLE => options.plan_style = !options.plan_style,
                        _ => return unexpected(),
                    }
                    doc.match_options = options;
                    options_prompt(doc)
                }
                _ => unexpected(),
            };
        }
        match (self.source, answer) {
            (None, None) => source_prompt(),
            (None, Some(Answer::Path(name))) => {
                let name = name.trim().to_owned();
                match doc.saved_view(&name).map(|v| v.id) {
                    Some(id) => {
                        self.source = Some(id);
                        self.source_name = name;
                        targets_prompt()
                    }
                    None => Step::Ask(Request {
                        prompt: Message::with("error.no_view", vec![name]),
                        ..Request::new("prompt.matchview.source", Kind::Path)
                    }),
                }
            }
            (Some(_), None) => targets_prompt(),
            (Some(_), Some(Answer::Empty)) => self.finish(doc),
            (Some(_), Some(Answer::Path(name))) => {
                let name = name.trim().to_owned();
                if name.is_empty() {
                    return self.finish(doc);
                }
                match doc.saved_view(&name).map(|v| v.id) {
                    Some(id) => {
                        if !self.targets.contains(&id) {
                            self.targets.push(id);
                        }
                        targets_prompt()
                    }
                    None => Step::Ask(Request {
                        prompt: Message::with("error.no_view", vec![name]),
                        allow_empty: true,
                        ..Request::new("prompt.matchview.targets", Kind::Path)
                    }),
                }
            }
            _ => unexpected(),
        }
    }
}

impl MatchViewSettings {
    fn finish(&mut self, doc: &mut Document) -> Step {
        let Some(source) = self.source else {
            return unexpected();
        };
        let options = doc.match_options;
        let Some(report) = doc.match_view_settings(source, &self.targets, options) else {
            return Step::Failed(Message::with(
                "error.no_view",
                vec![self.source_name.clone()],
            ));
        };
        let key = if report.cut_skipped {
            "done.matchview.cut_skipped"
        } else {
            "done.matchview"
        };
        Step::Done(Some(Message::with(
            key,
            vec![report.matched.to_string(), self.source_name.clone()],
        )))
    }
}
