//! The options a step offers in the prompt: the ones the command lists, and Undo once a point step has one to take back.

use super::*;

/// The Undo option every point step offers once there is a point to take back (Rhino's `Undo` while
/// drawing), whether or not the command lists it.
static UNDO_OPTION: OptionDef = OptionDef::undo();

/// The option called `name`: one the command lists, or the Undo option.
pub(super) fn option_def<R: Recipe>(name: &str) -> Option<&'static OptionDef> {
    R::OPTIONS
        .iter()
        .find(|o| o.name == name)
        .or_else(|| (name == UNDO_OPTION.name).then_some(&UNDO_OPTION))
}

impl<R: Recipe> RecipeCommand<R> {
    /// The options a step offers, and how each shows in the prompt.
    pub(super) fn offered(
        &self,
        doc: &Document,
        step: &StepDef,
    ) -> (Vec<&'static str>, Vec<String>) {
        let (mut names, mut labels) = self.listed_options(doc, step);
        // A point step takes back its last answer, as Rhino's Undo does, once there is one.
        if step.kind == Kind::Point && !self.values.is_empty() && !names.contains(&UNDO_OPTION.name)
        {
            names.push(UNDO_OPTION.name);
            labels.push(UNDO_OPTION.name.to_owned());
        }
        (names, labels)
    }

    /// The options the command lists for a step, and how each shows in the prompt.
    fn listed_options(&self, doc: &Document, step: &StepDef) -> (Vec<&'static str>, Vec<String>) {
        let cx = self.context(doc, &self.values);
        R::OPTIONS
            .iter()
            .filter(|o| {
                let listed = step.options.as_ref().map(|only| only.contains(&o.name));
                match o.kind {
                    // Only the step it belongs to offers it, and only once there is a point.
                    OptionKind::Last => {
                        listed == Some(true)
                            && remembered_point(doc, &key(R::NAME, o.name)).is_some()
                    }
                    OptionKind::LastLine => {
                        listed == Some(true)
                            && remembered_line(doc, &key(R::NAME, o.name)).is_some()
                    }
                    _ => listed != Some(false),
                }
            })
            .map(|o| {
                let label = match o.kind {
                    OptionKind::Toggle(_) | OptionKind::ThisRun(_) => {
                        format!(
                            "{}={}",
                            o.name,
                            if cx.toggle(o.name) { "Yes" } else { "No" }
                        )
                    }
                    OptionKind::Number(_)
                    | OptionKind::Area(_)
                    | OptionKind::Whole { .. }
                    | OptionKind::Distance { .. }
                    | OptionKind::SignedDistance { .. }
                    | OptionKind::Tolerance => {
                        format!("{}={}", o.name, cx.number(o.name))
                    }
                    OptionKind::Distances(_) => {
                        let (first, second) = (cx.number(o.name), cx.second_number(o.name));
                        format!("{}={first},{second}", o.name)
                    }
                    OptionKind::Name(_) | OptionKind::Flip(..) => {
                        format!("{}={}", o.name, cx.name(o.name))
                    }
                    OptionKind::Pick { .. } | OptionKind::Aim { .. } => o.name.to_owned(),
                    OptionKind::Mode
                    | OptionKind::Finish
                    | OptionKind::Undo
                    | OptionKind::Act
                    | OptionKind::Last
                    | OptionKind::LastLine => o.name.to_owned(),
                };
                (o.name, label)
            })
            .unzip()
    }
}
