//! Sheets: a DXF's paper space layouts, brought in as Curva's layouts (see `import.rs`).

use super::Reader;
use super::*;

impl Reader<'_> {
    /// A layout: its sheet, its paper space's drawing on it, and its viewports as details. The
    /// first viewport of a paper space is its own, the size of the sheet; the others are its
    /// details (AutoCAD DXF Reference, "VIEWPORT").
    pub(super) fn sheet(
        &mut self,
        doc: &mut Document,
        sheet: &layouts::LayoutIn,
        report: &mut Report,
    ) {
        let model_mm = doc.state().unit.millimetres();
        let id = doc.add_layout_sized(
            sheet.name.clone(),
            sheet.size,
            curva_document::layouts::PaperUnit::Millimetres,
        );
        doc.set_space(Some(id));
        let mut own_seen = false;
        let cad = self.cad;
        for run in meshes::runs(cad.entities_in_block(&sheet.block)) {
            let Some(&entity) = run.first() else {
                continue;
            };
            if matches!(entity, EntityType::Block(_) | EntityType::BlockEnd(_)) {
                continue;
            }
            let layer = self.layer(doc, &entity.common().layer);
            if let Some(viewport) = layouts::is_viewport(entity) {
                if !own_seen {
                    own_seen = true;
                    continue;
                }
                if let Some((frame, mut detail)) = layouts::viewport_in(viewport, model_mm) {
                    // The layers frozen in this viewport only are hidden in the detail.
                    for handle in &viewport.frozen_layers {
                        let name = cad
                            .layers
                            .iter()
                            .find(|l| l.handle == *handle)
                            .map(|l| l.name.clone());
                        if let Some(name) = name {
                            detail.hidden_layers.push(self.layer(doc, &name));
                        }
                    }
                    detail.frame =
                        doc.add_shape_on(shifted(Shape::Curve(frame), sheet.offset), Some(layer));
                    doc.add_detail(id, detail);
                    Report::count(&mut report.brought, "details");
                }
                continue;
            }
            self.entity(doc, &run, Some(layer), sheet.offset, report);
        }
    }
}
