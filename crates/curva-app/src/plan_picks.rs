//! Picking on a plan page: when a viewport shows its plan, a click or a box takes the objects the page
//! has at the point or in the box. The page only says which objects are there. The filters, groups and
//! selection of the 3D view take that answer from there, so the hidden, locked, Shift and Ctrl rules
//! live in one place (live-plans spec §2).

use std::collections::HashSet;

use crate::mouse::Picking;
use crate::*;

impl Curva {
    /// The objects a click or a box takes in a viewport that shows its plan: the page's objects that
    /// can be selected and have no edit held over the page, and the 3D view's answer for the objects
    /// with an edit held, since the page does not show their live shape yet. `None` when the viewport
    /// shows no page, so the 3D view answers alone.
    pub(crate) fn page_picks(
        &self,
        p: &Picking,
        from: egui::Pos2,
        to: egui::Pos2,
        boxed: bool,
    ) -> Option<Vec<u64>> {
        let index = self.plan_pages.borrow().index(p.pane)?;
        let unit = self.doc.state().unit.millimetres();
        // A point on the screen, as the page's millimetres on the ground plane.
        let on_page = |pos: egui::Pos2| {
            let model = p.camera.ground_point(p.local(pos), p.size)?;
            Some([model[0] * unit, model[1] * unit])
        };
        let shown: Vec<u64> = if boxed {
            let (a, b) = (on_page(from)?, on_page(to)?);
            let low = [a[0].min(b[0]), a[1].min(b[1])];
            let high = [a[0].max(b[0]), a[1].max(b[1])];
            // Right to left takes what it touches; left to right, only what lies wholly inside.
            index.in_box(low, high, to.x < from.x)
        } else {
            let at = on_page(from)?;
            // The reach is PICK_REACH screen pixels, in the page's millimetres.
            let next = on_page(from + egui::vec2(1.0, 0.0))?;
            let reach = PICK_REACH * (next[0] - at[0]).hypot(next[1] - at[1]);
            index.pick(at, reach).into_iter().collect()
        };
        let held: HashSet<u64> = self
            .held_previews
            .iter()
            .flat_map(|held| held.ids())
            .collect();
        let selectable: HashSet<u64> = self.doc.selectable().into_iter().collect();
        let mut hits: Vec<u64> = shown
            .into_iter()
            .filter(|id| selectable.contains(id) && !held.contains(id))
            .collect();
        hits.extend(self.held_3d_picks(p, from, to, boxed, &held));
        Some(hits)
    }

    /// The 3D view's answer, kept to the objects with an edit held over the page.
    fn held_3d_picks(
        &self,
        p: &Picking,
        from: egui::Pos2,
        to: egui::Pos2,
        boxed: bool,
        held: &HashSet<u64>,
    ) -> Vec<u64> {
        if held.is_empty() {
            return Vec::new();
        }
        let all = if boxed {
            self.outlines
                .in_box(&p.camera, p.local(from), p.local(to), p.size, &p.style)
        } else {
            self.outlines
                .pick_all(&p.camera, p.local(from), p.size, PICK_REACH)
        };
        all.into_iter().filter(|id| held.contains(id)).collect()
    }
}
