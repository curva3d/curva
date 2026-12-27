//! The `Project` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::support::*;
use crate::commands::{bodies_of, curves_of};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_kernel::Curve;

/// `Project`: curves projected straight down the construction plane's normal onto surfaces. With
/// `DeleteInput` the curves are taken away and the surfaces stay, as in Rhino 8 (measured).
#[derive(Default)]
pub struct Project;

impl Recipe for Project {
    const NAME: &'static str = "project";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle("DeleteInput", false)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.project.curves").curves()];
        if !cx.values.is_empty() {
            steps.push(StepDef::objects("prompt.project.onto").bodies());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let curves: Vec<Curve> = curves_of(cx.doc, objects(cx, 0))
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        let mut made = Made {
            output_layer: Some(cx.doc.current_layer()),
            ..Made::default()
        };
        let down = up(cx).map(|v| -v);
        for (id, body) in bodies_of(cx.doc, objects(cx, 1)) {
            made.derived.extend(added_curves(
                body.projected(&curves, down).map_err(|e| failed(&e))?,
                id,
            ));
        }
        if cx.toggle("DeleteInput") && !made.derived.is_empty() {
            made.remove.extend_from_slice(objects(cx, 0));
        }
        if made.derived.is_empty() {
            return Err(Message::new("error.nothing_made"));
        }
        made.message = Some(Message::with(
            "done.project",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn delete_input_takes_the_curve_and_leaves_the_solid() {
        let mut doc = Document::default();
        let curve = doc.add(Curve::line([0.0, 1.0, 10.0], [2.0, 1.0, 10.0]).unwrap());
        let solid = doc.add_body(Body::cuboid([-1.0, -1.0, 0.0], [4.0, 4.0, 2.0]).unwrap());
        let mut processor = Processor::default();
        doc.select(&[curve]);
        processor.submit(&mut doc, "project");
        processor.submit(&mut doc, "deleteinput");
        processor.submit(&mut doc, "");
        doc.select(&[solid]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        assert!(ids.contains(&solid) && !ids.contains(&curve), "{ids:?}");
        assert!(ids.len() > 1, "{ids:?}");
    }
}
