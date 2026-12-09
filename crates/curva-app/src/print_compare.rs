//! The sheet on screen and its PDF read one model (#911, F-01): every line the PDF prints for a
//! detail, inside its frame, lies on a line that the detail draws on screen. This compares the
//! two paths for an uncut detail, where the print should match the screen; a cut one is not
//! compared, as its print still differs (#911, step 1).

#[cfg(test)]
mod tests {
    use crate::sheets::PAPER_INK;
    use curva_document::Document;
    use curva_document::drawing::Mark;
    use curva_document::fields::FieldContext;
    use curva_document::layouts::{Detail, paper_size};
    use curva_kernel::Curve;
    use curva_viewport::print::{PrintColour, layout_page};
    use curva_viewport::{Camera, MeshCache};

    /// The lines a detail draws on screen, as pairs of page points in millimetres, placed as the
    /// print places them: the same camera, measured from the model's middle as the screen is.
    fn screen_lines(
        doc: &Document,
        sheet: u64,
        detail: &Detail,
        frame: [[f64; 2]; 2],
    ) -> Vec<[[f64; 2]; 2]> {
        let [low, high] = frame;
        let to_mm = doc.layout(sheet).unwrap().unit.millimetres();
        let model_mm = doc.state().unit.millimetres();
        let model_height = detail.scale.map_or(detail.distance, |scale| {
            (high[1] - low[1]) * to_mm / scale / model_mm
        });
        let camera = Camera::of_detail(detail, model_height);
        let size = [(high[0] - low[0]) * to_mm, (high[1] - low[1]) * to_mm];
        let corner = [low[0] * to_mm, high[1] * to_mm];
        let model = curva_viewport::detail_model(
            doc.state(),
            &detail.hidden_layers,
            PAPER_INK,
            &mut MeshCache::default(),
        );
        let measured = camera.measured_from(model.origin);
        let place = |v: &curva_viewport::Vertex| {
            let p = v.position.map(f64::from);
            measured
                .project(p, size)
                .map(|[x, y]| [corner[0] + x, corner[1] - y])
        };
        (0..model.lines.len() / 2)
            .filter_map(|i| Some([place(&model.lines[2 * i])?, place(&model.lines[2 * i + 1])?]))
            .collect()
    }

    /// The distance from `p` to the segment `a` to `b`.
    fn distance(p: [f64; 2], [a, b]: [[f64; 2]; 2]) -> f64 {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 == 0.0 {
            0.0
        } else {
            (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
        };
        let (x, y) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
        (x * x + y * y).sqrt()
    }

    /// A circle and a polyline in the model, a detail of them at 1:20, and their sheet's frame.
    fn plan() -> (Document, u64) {
        let mut doc = Document::default();
        doc.add(Curve::circle([1000.0, 500.0, 0.0], 500.0).unwrap());
        doc.add(
            Curve::polyline(
                vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0]],
                false,
            )
            .unwrap(),
        );
        let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [20.0, 20.0, 0.0],
                    [400.0, 20.0, 0.0],
                    [400.0, 277.0, 0.0],
                    [20.0, 277.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.set_space(None);
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [1000.0, 500.0, 0.0],
                distance: 1.0,
                scale: Some(0.05),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        (doc, sheet)
    }

    /// Every point the print draws inside an uncut Wireframe detail's frame is on a line the
    /// detail draws on screen, to within 0.05 mm.
    #[test]
    fn an_uncut_wireframe_detail_prints_the_lines_it_shows() {
        let (doc, sheet) = plan();
        let page =
            layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
        let (detail, frame) = doc.details_on(sheet).remove(0);
        let screen = screen_lines(&doc, sheet, &detail, frame);
        assert!(!screen.is_empty(), "the detail draws lines");
        let to_mm = doc.layout(sheet).unwrap().unit.millimetres();
        let inside = |p: [f64; 2]| {
            let margin = 0.5;
            p[0] > frame[0][0] * to_mm + margin
                && p[0] < frame[1][0] * to_mm - margin
                && p[1] > frame[0][1] * to_mm + margin
                && p[1] < frame[1][1] * to_mm - margin
        };
        let mut checked = 0;
        let mut worst: f64 = 0.0;
        for mark in &page.marks {
            let Mark::Line { points, .. } = mark else {
                continue;
            };
            for p in points.iter().filter(|p| inside(**p)) {
                let nearest = screen
                    .iter()
                    .map(|segment| distance(*p, *segment))
                    .fold(f64::INFINITY, f64::min);
                worst = worst.max(nearest);
                checked += 1;
            }
        }
        assert!(checked > 0, "the print draws lines inside the frame");
        assert!(
            worst <= 0.05,
            "a printed point {worst:.3} mm from any screen line"
        );
    }
}
