//! Rhino's selection menu (#530): a click where several objects lie under the pointer lists them,
//! nearest first, to choose the one meant. The one highlighted shows selected while the menu is
//! open; Tab moves to the next, Enter or a click takes it, Escape or `None` leaves the selection
//! as it was.
//!
//! Beyond Rhino, at the owner's request (#1005): with the pointer resting over several objects
//! and no menu open, each Tab selects the next of them, as a click on it alone would.

use crate::*;
use curva_document::annotation::Annotation;

/// Tab stepping through the objects under the pointer (#1005), as the last press left it.
pub(crate) struct Stepping {
    /// The viewport the pointer was over.
    pane: usize,
    /// The objects under the pointer, in the order Tab goes through them.
    ids: Vec<u64>,
    /// The one Tab selected last.
    index: usize,
}

/// Where Tab goes among `ids`, the objects under the pointer in `pane` nearest first, after the
/// last press (`last`). While the same objects are there it goes on to the next, in the order
/// first found, so a pointer moved a little does not start it again; otherwise it starts after
/// the last of them already selected, or at the nearest.
pub(crate) fn step(
    last: Option<&Stepping>,
    pane: usize,
    ids: &[u64],
    selected: &[u64],
) -> Stepping {
    if let Some(last) = last.filter(|last| last.pane == pane && same_objects(&last.ids, ids)) {
        return Stepping {
            pane,
            ids: last.ids.clone(),
            index: next(last.index, last.ids.len()),
        };
    }
    let index =
        (ids.iter().rposition(|id| selected.contains(id))).map_or(0, |at| next(at, ids.len()));
    Stepping {
        pane,
        ids: ids.to_vec(),
        index,
    }
}

/// Whether two lists hold the same objects, in any order.
fn same_objects(a: &[u64], b: &[u64]) -> bool {
    a.len() == b.len() && a.iter().all(|id| b.contains(id))
}

/// Whether Tab steps through the objects under the pointer: with no other text box taking keys,
/// nothing typed, and no command running or one asking for objects. Elsewhere Tab keeps its own
/// meanings: completing a command name being typed, and SubDDisplayToggle.
pub(crate) fn tab_steps(typed: &str, other_box: bool, asking: Option<Kind>) -> bool {
    typed.trim().is_empty() && !other_box && asking.is_none_or(|kind| kind == Kind::Objects)
}

/// The menu while it is open.
pub(crate) struct Choosing {
    /// Where the click was, on screen.
    pub(crate) at: egui::Pos2,
    /// The objects under the pointer, nearest first.
    pub(crate) ids: Vec<u64>,
    /// Which one is highlighted.
    pub(crate) highlighted: usize,
    /// The selection before the click, and how the chosen one joins it.
    pub(crate) before: Vec<u64>,
    pub(crate) shift: bool,
    pub(crate) remove: bool,
}

/// The next entry after `index` of `count`, as Tab moves through the menu, going round.
pub(crate) fn next(index: usize, count: usize) -> usize {
    if count == 0 { 0 } else { (index + 1) % count }
}

/// A menu entry's words for an object, as Rhino's menu names kinds.
fn entry_key(shape: &Shape) -> &'static str {
    match shape {
        Shape::Curve(curva_kernel::Curve::Point { .. }) => "ui.menu.point",
        Shape::Curve(_) => "ui.menu.curve",
        Shape::Body(body) if body.is_solid() => "ui.menu.closed_polysurface",
        Shape::Body(body) if body.counts().is_ok_and(|[faces, ..]| faces > 1) => {
            "ui.menu.polysurface"
        }
        Shape::Body(_) => "ui.menu.surface",
        Shape::Mesh(_) => "ui.menu.mesh",
        Shape::SubD(_) => "ui.menu.subd",
        Shape::Annotation(Annotation::Text(_)) => "ui.menu.text",
        Shape::Annotation(_) => "ui.menu.annotation",
        Shape::Instance(_) => "ui.menu.block",
        Shape::Opo(_) => "ui.menu.opo",
    }
}

impl Curva {
    /// What a pick of `ids` takes: every member of their groups, as picking one member of a group
    /// picks it all, unless the step asks for members alone, as Rhino's RemoveFromGroup does.
    pub(crate) fn picked_with_groups(&self, ids: &[u64]) -> Vec<u64> {
        if self
            .processor
            .current_request()
            .is_some_and(|request| request.members)
        {
            ids.to_vec()
        } else {
            self.doc.with_groups(ids)
        }
    }

    /// The selection the menu shows while `highlighted` is the one under consideration.
    fn menu_selection(&self, choosing: &Choosing, id: Option<u64>) -> Vec<u64> {
        let hits: Vec<u64> = id
            .map(|id| self.picked_with_groups(&[id]))
            .unwrap_or_default();
        crate::mouse::combined_selection(
            choosing.before.clone(),
            hits,
            choosing.shift,
            choosing.remove,
        )
    }

    /// Tab with the pointer resting over several objects, outside the menu: the next of them is
    /// selected, as a click on it alone would select it (#1005). Over one object or none, Tab goes
    /// on to the command line.
    pub(crate) fn tab_through_objects(&mut self, ctx: &egui::Context) {
        let tab = ctx.input(|input| input.key_pressed(egui::Key::Tab) && input.modifiers.is_none());
        let asking = self.processor.current_request().map(|request| request.kind);
        let other_box = self.naming_layer || self.gumball_state.gumball_typing.is_some();
        if !tab || self.mouse.choosing.is_some() || !tab_steps(&self.typed, other_box, asking) {
            return;
        }
        let Some(pane) = self.mouse.over else {
            return;
        };
        let (Some((rect, _)), Some(pointer)) = (
            self.pane_areas.get(pane).copied().flatten(),
            ctx.input(|input| input.pointer.hover_pos()),
        ) else {
            return;
        };
        if self.shows_sheet(pane) || self.inside_detail().is_some() {
            return;
        }
        let local = pointer - rect.min;
        let camera = self.panes[pane].camera;
        let all = self.outlines.pick_all(
            &camera,
            [f64::from(local.x), f64::from(local.y)],
            pane_size(rect),
            PICK_REACH,
        );
        let under = self.filtered_picks(self.cropped_pick(
            &camera,
            [f64::from(local.x), f64::from(local.y)],
            pane_size(rect),
            all,
        ));
        if under.len() < 2 {
            return;
        }
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Tab));
        let before = self.doc.selection();
        let stepping = step(self.mouse.stepping.as_ref(), pane, &under, &before);
        // As a plain click on it: picked points and parts of objects let go, its group comes too.
        self.doc.select_grips(&[]);
        self.doc.select_edges(&[]);
        self.doc.select_faces(&[]);
        self.doc.select_mesh_parts(&[]);
        let chosen = self.picked_with_groups(&[stepping.ids[stepping.index]]);
        self.doc.select(&chosen);
        let said = curva_commands::selection_report::selection_change(
            &self.doc, &before, &chosen, &self.text,
        );
        if let Some(line) = said {
            self.processor.note(line);
        }
        self.mouse.stepping = Some(stepping);
    }

    /// Opens the menu for a click at `at` over `ids`, showing the nearest selected.
    pub(crate) fn open_selection_menu(
        &mut self,
        at: egui::Pos2,
        ids: Vec<u64>,
        (shift, remove): (bool, bool),
    ) {
        let choosing = Choosing {
            at,
            ids,
            highlighted: 0,
            before: self.doc.selection(),
            shift,
            remove,
        };
        let shown = self.menu_selection(&choosing, choosing.ids.first().copied());
        self.doc.select(&shown);
        self.mouse.choosing = Some(choosing);
    }

    /// The menu, while open: its entries at the click, Tab to go round them, Enter or Space to
    /// take the one highlighted (Space works as Enter, as everywhere in Rhino), and Escape.
    pub(crate) fn selection_menu(&mut self, ctx: &egui::Context) {
        let Some(mut choosing) = self.mouse.choosing.take() else {
            return;
        };
        let (tab, enter, escape) = ctx.input_mut(|input| {
            let space = input.consume_key(egui::Modifiers::NONE, egui::Key::Space);
            if space {
                // The space typed must not reach the command line either.
                input
                    .events
                    .retain(|event| !matches!(event, egui::Event::Text(text) if text == " "));
            }
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::Tab),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || space,
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if tab {
            choosing.highlighted = next(choosing.highlighted, choosing.ids.len());
        }
        let names: Vec<String> = choosing
            .ids
            .iter()
            .map(|id| {
                self.doc
                    .state()
                    .objects
                    .iter()
                    .find(|o| o.id == *id)
                    .map_or_else(String::new, |o| {
                        self.text.render(&Message::new(entry_key(&o.shape)))
                    })
            })
            .collect();
        let none = self.text.render(&Message::new("ui.menu.none"));
        // The entry clicked: one of the objects, or `None` (past the last).
        let mut chosen: Option<Option<usize>> = None;
        egui::Area::new(egui::Id::NULL.with("selection menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(choosing.at + ui_kit::BESIDE_POINTER)
            .show(ctx, |ui| {
                ui_kit::popup_frame(ui).show(ui, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        let entry = ui_kit::choice(ui, index == choosing.highlighted, name);
                        if entry.hovered() {
                            choosing.highlighted = index;
                        }
                        if entry.clicked() {
                            chosen = Some(Some(index));
                        }
                    }
                    ui.separator();
                    if ui_kit::choice(ui, false, none).clicked() {
                        chosen = Some(None);
                    }
                });
            });
        if enter {
            chosen = Some(Some(choosing.highlighted));
        }
        if escape {
            chosen = Some(None);
        }
        match chosen {
            // Taken: the highlighted object joins the selection as the click would have.
            Some(Some(index)) => {
                let picked = self.menu_selection(&choosing, choosing.ids.get(index).copied());
                self.doc.select(&picked);
            }
            // Escape or None: the selection as it was.
            Some(None) => self.doc.select(&choosing.before),
            None => {
                let shown =
                    self.menu_selection(&choosing, choosing.ids.get(choosing.highlighted).copied());
                self.doc.select(&shown);
                self.mouse.choosing = Some(choosing);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_goes_round_the_entries() {
        assert_eq!(super::next(0, 3), 1);
        assert_eq!(super::next(2, 3), 0);
        assert_eq!(super::next(0, 0), 0);
    }

    /// The object each Tab selects, over `under` in pane 0, from a selection of `selected`.
    fn stepped(under: &[u64], selected: &[u64], presses: usize) -> Vec<u64> {
        let (mut last, mut selection, mut picked) = (None, selected.to_vec(), Vec::new());
        for _ in 0..presses {
            let now: Stepping = step(last.as_ref(), 0, under, &selection);
            selection = vec![now.ids[now.index]];
            picked.push(now.ids[now.index]);
            last = Some(now);
        }
        picked
    }

    #[test]
    fn each_tab_over_objects_on_top_of_each_other_selects_the_next_going_round() {
        assert_eq!(
            stepped(&[7, 8, 9], &[], 4),
            [7, 8, 9, 7],
            "the nearest first"
        );
        assert_eq!(
            stepped(&[7, 8, 9], &[7], 2),
            [8, 9],
            "after the one selected"
        );
        assert_eq!(stepped(&[7, 8, 9], &[3], 1), [7], "the selection elsewhere");
    }

    #[test]
    fn tab_goes_on_while_the_same_objects_are_under_the_pointer() {
        let first = step(None, 0, &[7, 8, 9], &[]);
        // The pointer moved a little and the nearest changed: still the next in the first order.
        let then = step(Some(&first), 0, &[8, 7, 9], &[7]);
        assert_eq!(then.ids[then.index], 8);
        // Other objects, or another viewport: it starts again.
        let other = step(Some(&then), 0, &[5, 8], &[8]);
        assert_eq!(other.ids[other.index], 5);
        let elsewhere = step(Some(&then), 1, &[7, 8, 9], &[]);
        assert_eq!(elsewhere.ids[elsewhere.index], 7);
    }

    #[test]
    fn tab_steps_only_outside_typing_and_steps_that_ask_for_points() {
        assert!(tab_steps("", false, None), "no command");
        assert!(
            tab_steps("  ", false, Some(Kind::Objects)),
            "a step asking for objects"
        );
        assert!(
            !tab_steps("Mov", false, None),
            "Tab completes the name typed"
        );
        assert!(!tab_steps("", true, None), "another text box has the keys");
        assert!(
            !tab_steps("", false, Some(Kind::Point)),
            "a step asking for a point"
        );
        assert!(
            !tab_steps("", false, Some(Kind::Edges)),
            "a step asking for edges"
        );
    }
}
