//! The check of a view's own hidden layers: a box on a layer one view hides is neither drawn nor
//! picked there, and is both in the view beside it.

use super::*;
use crate::open_views::Wanted;

/// Two boxes, one of them on a layer the plan hides, in two views side by side, as lines and shaded.
pub(super) fn pane_layers() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Box"),
        Step::Command("0,0"),
        Step::Command("4000,3000"),
        Step::Command("2000"),
        Step::Command("Box"),
        Step::Command("6000,0"),
        Step::Command("9000,3000"),
        Step::Command("2000"),
        Step::Do("open two views", |c, _, _| {
            c.open_view(Wanted::Two);
            Ok(c.tabs_line())
        }),
        Step::Wait(SETTLE),
        Step::Do("show both as lines", |c, _, _| {
            for pane in &mut c.panes {
                pane.display = DisplayMode::Wireframe;
            }
            Ok("wireframe".to_owned())
        }),
        Step::Do("move a box to a layer the plan hides", hide_in_plan),
        Step::Wait(SETTLE),
        Step::Picture("lines.png"),
        Step::Check("H1 only the plan hides the box", |c, _, run| {
            let hidden = |pane: usize| c.panes[pane].hidden.to_vec();
            let (plan, beside) = (run.count, c.active);
            verdict(
                hidden(plan) == run.ids && hidden(beside).is_empty(),
                format!("plan {:?}, beside {:?}", hidden(plan), hidden(beside)),
            )
        }),
        Step::Do("shade both views", |c, _, _| {
            for pane in &mut c.panes {
                pane.display = DisplayMode::Shaded;
            }
            Ok("shaded".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("shaded.png"),
        Step::Click(Spot::Model(0, [6000.0, 1500.0, 2000.0]), false),
        Step::Wait(SETTLE),
        Step::Check("H2 a click on it in the plan picks nothing", |c, _, _| {
            let chosen = c.doc.selection();
            verdict(chosen.is_empty(), format!("{chosen:?}"))
        }),
        Step::Do("show the layer again", |c, _, _| {
            let layer = c.doc.layers().last().map(|layer| layer.id);
            let on = layer.is_some_and(|layer| c.doc.set_layer_in_view("Plan", layer, true));
            verdict(on, "Plan".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("shown-again.png"),
        Step::Click(Spot::Model(0, [6000.0, 1500.0, 2000.0]), false),
        Step::Wait(SETTLE),
        Step::Check("H3 and once shown, picks the box", |c, _, run| {
            let chosen = c.doc.selection();
            verdict(chosen == run.ids, format!("{chosen:?}"))
        }),
    ]
}

/// Saves the plan as a view, puts the second box on a layer of its own and hides that layer there.
fn hide_in_plan(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let plan = c
        .panes
        .iter()
        .position(|pane| pane.view == curva_viewport::StandardView::Top)
        .ok_or("no plan")?;
    let pane = &c.panes[plan];
    let saved = pane.camera.saved("Plan".to_owned(), pane.view);
    c.doc.save_view(saved);
    c.panes[plan].named = Some("Plan".to_owned());
    let layer = c.doc.add_layer("Hidden in the plan".to_owned());
    let last = c.doc.state().objects.last().ok_or("no box")?.id;
    c.doc.move_to_layer(&[last], layer);
    run.ids = vec![last];
    run.count = plan;
    let hidden = c.doc.set_layer_in_view("Plan", layer, false);
    verdict(hidden, format!("plan is pane {plan}, box {last}"))
}
