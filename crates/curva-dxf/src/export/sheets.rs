//! One sheet of a model written as a DXF layout: its drawing in paper space and its details as
//! viewports.

use super::*;

impl Writer<'_> {
    /// One layout: a DXF layout of its paper size, with its drawing in its paper space in
    /// millimetres and its details as viewports, numbered on from `next_viewport`.
    pub(super) fn layout(
        &mut self,
        index: usize,
        layout: &curva_document::layouts::Layout,
        next_viewport: &mut i16,
    ) -> Result<(), String> {
        let doc = self.doc;
        let mm = layout.unit.millimetres();
        let name = layouts::layout_out(
            &mut self.cad,
            &layout.name,
            index == 0,
            [layout.size[0] * mm, layout.size[1] * mm],
        );
        let to_mm = [
            [mm, 0.0, 0.0, 0.0],
            [0.0, mm, 0.0, 0.0],
            [0.0, 0.0, mm, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        for object in doc
            .state()
            .objects
            .iter()
            .filter(|o| o.space == Some(layout.id))
        {
            let mut sheet = curva_document::Object::clone(object);
            if (mm - 1.0).abs() > 1e-12
                && let Some(shape) = curva_document::blocks::shape_placed(&sheet.shape, &to_mm)
            {
                sheet.shape = shape;
            }
            let (entities, kind) =
                if let Some(detail) = layout.details.iter().find(|d| d.frame == object.id) {
                    let Some(viewport) = self.viewport(detail, &sheet, *next_viewport) else {
                        continue;
                    };
                    *next_viewport += 1;
                    (vec![viewport], "details")
                } else {
                    self.entities(&sheet)
                };
            if entities.is_empty() {
                Report::count(&mut self.report.skipped, kind);
                continue;
            }
            for entity in entities {
                self.cad
                    .add_entity_to_layout(entity, &name)
                    .map_err(|e| e.to_string())?;
            }
            Report::count(&mut self.report.brought, kind);
        }
        Ok(())
    }

    /// A detail as a viewport the size of its frame (`sheet`, in millimetres), with the layers
    /// hidden in this detail only frozen in it. `None` when the frame has no size.
    fn viewport(
        &mut self,
        detail: &curva_document::layouts::Detail,
        sheet: &curva_document::Object,
        number: i16,
    ) -> Option<EntityType> {
        let (low, high) = sheet.shape.bounds()?;
        let model_mm = self.doc.state().unit.millimetres();
        let mut viewport = layouts::viewport_out(detail, low, high, model_mm, number);
        viewport.common.layer = self.layer(sheet.layer);
        for hidden in &detail.hidden_layers {
            let name = self.layer(*hidden);
            if let Some(entry) = self.cad.layers.get(&name) {
                viewport.freeze_layer(entry.handle);
            }
        }
        Some(EntityType::Viewport(Box::new(viewport)))
    }
}
