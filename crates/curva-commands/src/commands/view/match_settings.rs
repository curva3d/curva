//! `MatchViewSettings`: makes other views look as one view does. The first prompt names the view to
//! copy from, with the settings in brackets as Rhino shows them: Scale, Layers, Display, Cut and
//! PlanStyle. Clicking or typing a setting toggles it, and the choice is kept for the next match and
//! stays available at the prompt for the views to match, which are named one by one until Enter.
//! Sheets' details showing a matched view follow it.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::view_match::MatchOptions;

const SCALE: &str = "Scale";
const LAYERS: &str = "Layers";
const DISPLAY: &str = "Display";
const CUT: &str = "Cut";
const PLAN_STYLE: &str = "PlanStyle";
const SETTINGS: [&str; 5] = [SCALE, LAYERS, DISPLAY, CUT, PLAN_STYLE];

/// The running command.
#[derive(Default)]
pub struct MatchViewSettings {
    /// The source view, once named.
    source: Option<u64>,
    /// The name of the source, for the done line.
    source_name: String,
    /// The views to match, in the order named.
    targets: Vec<u64>,
}

fn yes_no(on: bool) -> &'static str {
    if on { "Yes" } else { "No" }
}

/// The settings in brackets, as Rhino shows them: `( Scale=Yes Layers=Yes ... )`.
fn bracketed(options: MatchOptions) -> String {
    format!(
        "( {SCALE}={} {LAYERS}={} {DISPLAY}={} {CUT}={} {PLAN_STYLE}={} )",
        yes_no(options.scale),
        yes_no(options.layers),
        yes_no(options.display),
        yes_no(options.cut),
        yes_no(options.plan_style)
    )
}

/// Toggles the setting with this word (case ignored), returning whether it was one.
fn toggle(doc: &mut Document, word: &str) -> bool {
    let mut options = doc.match_options;
    let Some(setting) = SETTINGS
        .iter()
        .find(|s| s.eq_ignore_ascii_case(word.trim()))
    else {
        return false;
    };
    match *setting {
        SCALE => options.scale = !options.scale,
        LAYERS => options.layers = !options.layers,
        DISPLAY => options.display = !options.display,
        CUT => options.cut = !options.cut,
        _ => options.plan_style = !options.plan_style,
    }
    doc.match_options = options;
    true
}

impl MatchViewSettings {
    /// The prompt for the source, or for a target once the source is named. Both show the settings and take
    /// them as clicks, and a typed setting name toggles it.
    fn ask(&self, doc: &Document, error: Option<Message>) -> Step {
        let brackets = bracketed(doc.match_options);
        let (key, prompt) = match (self.source, error) {
            (_, Some(error)) => (
                if self.source.is_some() {
                    "prompt.matchview.targets"
                } else {
                    "prompt.matchview.source"
                },
                error,
            ),
            (None, None) => (
                "prompt.matchview.source",
                Message::with("prompt.matchview.source", vec![brackets]),
            ),
            (Some(_), None) => (
                "prompt.matchview.targets",
                Message::with("prompt.matchview.targets", vec![brackets]),
            ),
        };
        Step::Ask(Request {
            prompt,
            options: SETTINGS.to_vec(),
            allow_empty: self.source.is_some(),
            ..Request::new(key, Kind::Path)
        })
    }
}

impl Command for MatchViewSettings {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(doc, None),
            Some(Answer::Option(word)) => {
                toggle(doc, word);
                self.ask(doc, None)
            }
            Some(Answer::Empty) if self.source.is_some() => self.finish(doc),
            Some(Answer::Path(text)) => {
                let name = text.trim().to_owned();
                if name.is_empty() {
                    return match self.source {
                        Some(_) => self.finish(doc),
                        None => self.ask(doc, None),
                    };
                }
                if toggle(doc, &name) {
                    return self.ask(doc, None);
                }
                match (self.source, doc.saved_view(&name).map(|v| v.id)) {
                    (None, Some(id)) => {
                        self.source = Some(id);
                        self.source_name = name;
                        self.ask(doc, None)
                    }
                    (Some(_), Some(id)) => {
                        if !self.targets.contains(&id) {
                            self.targets.push(id);
                        }
                        self.ask(doc, None)
                    }
                    (_, None) => self.ask(doc, Some(Message::with("error.no_view", vec![name]))),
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
