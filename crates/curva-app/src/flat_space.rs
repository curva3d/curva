//! The flat 2D space (#872): a place always seen from straight above, without end, where everything
//! shows wherever it lies and a page is only a backdrop. A layout is the first to use it; any later
//! 2D tool asks the same questions here instead of knowing about layouts.

use crate::*;

/// Whether a change of view would turn a flat space away from straight above. Panning, zooming and
/// framing are free.
pub(crate) fn turns_view(request: &ViewRequest) -> bool {
    matches!(
        request,
        ViewRequest::Show(_)
            | ViewRequest::RestoreView(_)
            | ViewRequest::FourViews
            | ViewRequest::Plan
    )
}

/// What of `area` lies around `page`, as up to four rectangles that do not overlap; all of it when
/// the page is out of sight.
pub(crate) fn around_page(area: egui::Rect, page: egui::Rect) -> Vec<egui::Rect> {
    let seen = page.intersect(area);
    if !seen.is_positive() {
        return vec![area];
    }
    [
        egui::Rect::from_min_max(area.min, egui::pos2(area.max.x, seen.min.y)),
        egui::Rect::from_min_max(egui::pos2(area.min.x, seen.max.y), area.max),
        egui::Rect::from_min_max(
            egui::pos2(area.min.x, seen.min.y),
            egui::pos2(seen.min.x, seen.max.y),
        ),
        egui::Rect::from_min_max(
            egui::pos2(seen.max.x, seen.min.y),
            egui::pos2(area.max.x, seen.max.y),
        ),
    ]
    .into_iter()
    .filter(|part| part.is_positive())
    .collect()
}

impl Curva {
    /// Whether what is worked on is a flat space, rather than the model or a window into it.
    pub(crate) fn in_flat_space(&self) -> bool {
        self.sheets.open.is_some() && self.inside_detail().is_none()
    }

    /// Says that a flat space is always seen from above when `request` would turn it, and returns
    /// whether it would; the request is then dropped.
    pub(crate) fn keeps_flat(&mut self, request: &ViewRequest) -> bool {
        // Four views would put the flat space itself away, even from inside a detail.
        let kept = (self.in_flat_space() && turns_view(request))
            || (self.sheets.open.is_some() && *request == ViewRequest::FourViews);
        if kept {
            let said = self.text.render(&Message::new("ui.flat.stays"));
            self.processor.note(said);
        }
        kept
    }

    /// Sets a flat space's page apart from the space around it, once everything in it is drawn: a
    /// wash over what lies off the page, which goes on showing through it, and the page's edge.
    pub(crate) fn paint_page(&self, ui: &egui::Ui, pane: usize, rect: egui::Rect) {
        if let Some(page) = self.page_on_screen(pane, rect) {
            ui_kit::page_on_desk(ui, rect, page, &around_page(rect, page));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(a: [f32; 2], b: [f32; 2]) -> egui::Rect {
        egui::Rect::from_min_max(a.into(), b.into())
    }

    #[test]
    fn only_changes_that_turn_the_view_are_refused() {
        // Rhino 8 (#872): Top, Perspective, Front and SetView leave a layout looking straight down.
        assert!(turns_view(&ViewRequest::Show(
            curva_commands::ViewName::Perspective
        )));
        assert!(turns_view(&ViewRequest::RestoreView("Street".to_owned())));
        assert!(turns_view(&ViewRequest::FourViews));
        assert!(turns_view(&ViewRequest::Plan));
        assert!(!turns_view(&ViewRequest::ZoomExtents));
        assert!(!turns_view(&ViewRequest::ZoomBy(2.0)));
    }

    #[test]
    fn the_desk_is_all_of_the_view_but_the_page() {
        let area = rect([0.0, 0.0], [100.0, 80.0]);
        for (page, pieces) in [
            (rect([20.0, 10.0], [60.0, 50.0]), 4),
            // The page running off the left, filling the view, and out of sight.
            (rect([-30.0, 10.0], [60.0, 50.0]), 3),
            (rect([-5.0, -5.0], [200.0, 200.0]), 0),
            (rect([300.0, 10.0], [360.0, 50.0]), 1),
        ] {
            let parts = around_page(area, page);
            assert_eq!(parts.len(), pieces, "{page:?}");
            let covered: f32 = parts.iter().map(|p| p.area()).sum();
            let seen = page.intersect(area);
            let page_area = if seen.is_positive() { seen.area() } else { 0.0 };
            assert!((covered + page_area - area.area()).abs() < 1e-2, "{page:?}");
        }
    }
}
