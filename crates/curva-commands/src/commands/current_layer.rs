//! Commands whose output goes on the current layer, not on the layer of the object they read.

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    /// A case makes its inputs on the default layer, sets the current layer to `here`, runs its
    /// command, and returns the ids of its inputs.
    type Case = (
        &'static str,
        fn(&mut Document, &mut Processor, u64) -> Vec<u64>,
    );

    fn section(doc: &mut Document, processor: &mut Processor, here: u64) -> Vec<u64> {
        let cube = doc.add_body(Body::cuboid([0.0; 3], [2.0, 3.0, 4.0]).unwrap());
        doc.select(&[cube]);
        doc.set_current_layer(here);
        for line in ["section", "1,-1", "1,5"] {
            processor.submit(doc, line);
        }
        vec![cube]
    }

    fn contour(doc: &mut Document, processor: &mut Processor, here: u64) -> Vec<u64> {
        let cube = doc.add_body(Body::cuboid([0.0; 3], [2.0, 3.0, 4.0]).unwrap());
        doc.select(&[cube]);
        doc.set_current_layer(here);
        for line in ["contour", "0,0,0", "0,0,1", "1"] {
            processor.submit(doc, line);
        }
        vec![cube]
    }

    fn dup_edge(doc: &mut Document, processor: &mut Processor, here: u64) -> Vec<u64> {
        let cube = doc.add_body(Body::cuboid([0.0; 3], [2.0, 3.0, 4.0]).unwrap());
        doc.select_edges(&[(cube, 0)]);
        doc.set_current_layer(here);
        processor.submit(doc, "dupedge");
        processor.submit(doc, "");
        vec![cube]
    }

    fn curve_and_solid(doc: &mut Document) -> (u64, u64) {
        let curve = doc.add(Curve::line([0.0, 1.0, 10.0], [2.0, 1.0, 10.0]).unwrap());
        let solid = doc.add_body(Body::cuboid([-1.0, -1.0, 0.0], [4.0, 4.0, 2.0]).unwrap());
        (curve, solid)
    }

    fn project(doc: &mut Document, processor: &mut Processor, here: u64) -> Vec<u64> {
        let (curve, solid) = curve_and_solid(doc);
        doc.select(&[curve]);
        doc.set_current_layer(here);
        processor.submit(doc, "project");
        processor.submit(doc, "");
        doc.select(&[solid]);
        processor.submit(doc, "");
        vec![curve, solid]
    }

    fn pull(doc: &mut Document, processor: &mut Processor, here: u64) -> Vec<u64> {
        let (curve, solid) = curve_and_solid(doc);
        doc.select(&[curve]);
        doc.set_current_layer(here);
        processor.submit(doc, "pull");
        processor.submit(doc, "");
        doc.select(&[solid]);
        processor.submit(doc, "");
        vec![curve, solid]
    }

    /// Every case: the objects it makes are on the current layer, and it makes some.
    #[test]
    fn outputs_go_on_the_current_layer() {
        let cases: [Case; 5] = [
            ("Section", section),
            ("Contour", contour),
            ("DupEdge", dup_edge),
            ("Project", project),
            ("Pull", pull),
        ];
        for (name, case) in cases {
            let mut doc = Document::default();
            let mut processor = Processor::default();
            let here = doc.add_layer("Outlines".to_owned());
            let inputs = case(&mut doc, &mut processor, here);
            let made: Vec<_> = doc
                .state()
                .objects
                .iter()
                .filter(|o| !inputs.contains(&o.id))
                .collect();
            assert!(!made.is_empty(), "{name} made nothing");
            for object in made {
                assert_eq!(object.layer, here, "{name} put an output on another layer");
            }
        }
    }
}
