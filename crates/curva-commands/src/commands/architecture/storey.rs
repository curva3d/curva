//! The `CopyStorey` command: copies the current level, with what is on it, to a new level at a
//! height the user gives, or above the top one when none is given (spec: copy a storey).

use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};

const KINDS: &str = "Kinds";

/// `CopyStorey`: a new level with a copy of the current one's objects.
#[derive(Default)]
pub struct CopyStorey;

/// The kinds a `Kinds` option names, as OPO types; `All` (or nothing) names every kind.
fn kinds_of(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("all") {
        return Vec::new();
    }
    text.split(',')
        .map(str::trim)
        .filter(|kind| !kind.is_empty())
        .map(str::to_owned)
        .collect()
}

impl Recipe for CopyStorey {
    const NAME: &'static str = "copystorey";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(KINDS, "All")];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.values.is_empty() {
            vec![StepDef::number("prompt.copystorey.height").optional()]
        } else {
            Vec::new()
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(level) = cx.doc.state().levels.current().map(|l| l.id) else {
            return Err(Message::new("error.copystorey.nolevel"));
        };
        let elevation = cx.values.first().and_then(|value| value.number());
        let kinds = kinds_of(&cx.name(KINDS));
        let names: Vec<&str> = kinds.iter().map(String::as_str).collect();
        let Some(plan) = cx.doc.plan_storey(level, elevation, &names) else {
            return Err(Message::new("error.copystorey.sameheight"));
        };
        Ok(Made {
            edits: vec![Edit::CopyStorey {
                level,
                elevation,
                kinds,
            }],
            message: Some(Message::with(
                "done.copystorey",
                vec![plan.ids.len().to_string(), plan.left_behind.to_string()],
            )),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::kinds_of;

    #[test]
    fn all_or_nothing_names_every_kind_and_a_list_names_those_kinds() {
        assert!(kinds_of("All").is_empty());
        assert!(kinds_of("").is_empty());
        assert_eq!(kinds_of("IfcBeam, IfcColumn"), vec!["IfcBeam", "IfcColumn"]);
    }
}
