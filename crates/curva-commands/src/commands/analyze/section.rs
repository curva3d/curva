//! The `Section` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::bodies_of;
use crate::commands::support::*;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_kernel::{Curve, cross, sub, unit};

/// `Section`: curves where a vertical plane through a line cuts surfaces and solids: the line's
/// two points, the plane standing up out of the construction plane.
#[derive(Default)]
pub struct Section;

impl Recipe for Section {
    const NAME: &'static str = "section";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.section.objects").bodies()];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.section.start"));
        }
        if let Some(a) = point(cx, 1) {
            steps.push(StepDef::point("prompt.section.end").from(a));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b)) = (point(cx, 1), point(cx, 2)) else {
            return Ok(Made::default());
        };
        let normal =
            unit(cross(sub(b, a), up(cx))).ok_or_else(|| Message::new("error.reference_point"))?;
        let mut made = Made::default();
        for (id, body) in bodies_of(cx.doc, objects(cx, 0)) {
            let cut = body.section(a, normal).map_err(|e| failed(&e))?;
            made.derived.extend(added_curves(cut, id));
        }
        made.guides = Curve::line(a, b).ok().into_iter().collect();
        made.message = Some(Message::with(
            "done.section",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    fn line(a: [f64; 3], b: [f64; 3]) -> Curve {
        Curve::line(a, b).unwrap()
    }

    fn curves_made(doc: &Document, before: usize) -> Vec<Curve> {
        doc.state().objects[before..]
            .iter()
            .filter_map(|o| o.curve().cloned())
            .collect()
    }

    #[test]
    fn section_contour_intersect_and_project() {
        let mut doc = Document::default();
        let cube = doc.add_body(Body::cuboid([0.0; 3], [2.0, 3.0, 4.0]).unwrap());
        doc.select(&[cube]);
        run(&mut doc, &["section", "1,-1", "1,5"]);
        let cut = curves_made(&doc, 1);
        assert_eq!(cut.len(), 1);
        assert!(
            (cut[0].length().unwrap() - 14.0).abs() < 1e-6,
            "{}",
            cut[0].length().unwrap()
        );
        let before = doc.state().objects.len();
        doc.select(&[cube]);
        run(&mut doc, &["contour", "0,0,0", "0,0,1", "1"]);
        // Planes at z = 0, 1, 2, 3, 4.
        assert_eq!(curves_made(&doc, before).len(), 5);
        let other = doc.add_body(Body::cuboid([1.0, 1.0, 1.0], [2.0, 3.0, 4.0]).unwrap());
        let before = doc.state().objects.len();
        doc.select(&[cube, other]);
        run(&mut doc, &["intersect"]);
        assert!(!curves_made(&doc, before).is_empty());
        let mut doc = Document::default();
        run(&mut doc, &["plane", "0,0", "5,5"]);
        let floor = doc.state().objects[0].id;
        let wire = doc.add(line([1.0, 1.0, 3.0], [4.0, 1.0, 3.0]));
        let mut processor = crate::Processor::default();
        doc.select(&[wire]);
        processor.submit(&mut doc, "project");
        doc.select(&[floor]);
        processor.submit(&mut doc, "");
        let shadow = curves_made(&doc, 2);
        assert_eq!(shadow.len(), 1);
        assert!(
            shadow[0]
                .sample()
                .unwrap()
                .iter()
                .all(|p| p[2].abs() < 1e-9)
        );
    }

    #[test]
    fn contour_can_group_the_sections_of_each_plane() {
        // Rhino 8, -Contour GroupObjectsByContourPlane=Yes on two boxes side by side: one group
        // for each plane, holding the sections of both.
        let mut doc = Document::default();
        let cuboid = |x: f64| Body::cuboid([x, 0.0, 0.0], [x + 2.0, 2.0, 2.0]).unwrap();
        let both = [doc.add_body(cuboid(0.0)), doc.add_body(cuboid(5.0))];
        doc.select(&both);
        let typed = [
            "contour",
            "GroupObjectsByContourPlane",
            "0,0,0",
            "0,0,1",
            "1",
        ];
        run(&mut doc, &typed);
        let groups: Vec<_> = doc.state().objects[2..].iter().map(|o| o.group).collect();
        assert_eq!(groups.len(), 6);
        for plane in groups.chunks(2) {
            assert!(plane[0].is_some() && plane[0] == plane[1], "{groups:?}");
        }
        assert!(
            groups[0] != groups[2] && groups[2] != groups[4],
            "{groups:?}"
        );
    }

    #[test]
    fn a_plane_with_one_curve_is_left_out_of_any_group() {
        // Rhino 8: boxes 0 to 2 and 1 to 4 high, one group for each plane holding several curves,
        // and none for a plane holding one.
        let mut doc = Document::default();
        let low = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let high = doc.add_body(Body::cuboid([5.0, 0.0, 1.0], [2.0, 2.0, 3.0]).unwrap());
        doc.select(&[low, high]);
        run(
            &mut doc,
            &[
                "contour",
                "GroupObjectsByContourPlane",
                "0,0,0",
                "0,0,1",
                "1",
            ],
        );
        let made: Vec<_> = doc.state().objects[2..]
            .iter()
            .map(|o| (o.curve().unwrap().sample().unwrap()[0][2].round(), o.group))
            .collect();
        let mut lone = 0;
        for (z, group) in &made {
            let same = made.iter().filter(|(other, _)| other == z).count();
            lone += usize::from(same == 1);
            assert_eq!(group.is_some(), same > 1, "{made:?}");
            assert!(
                made.iter().filter(|(o, _)| o == z).all(|(_, g)| g == group),
                "{made:?}"
            );
        }
        assert_eq!(lone, 3, "{made:?}");
    }

    #[test]
    fn touching_boxes_keep_each_outline_on_every_plane() {
        // Two boxes sharing the face at x = 2: each plane cuts each box in a 2 × 2 square, whose
        // outline is 8 long, and the square of a box is not merged with its neighbour's. The
        // shared face's edges are each met once per face (solidcore's shared_for_each_face), so
        // this is where a copy dropped by mistake would show.
        let mut doc = Document::default();
        let left = doc.add_body(Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        let right = doc.add_body(Body::cuboid([2.0, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap());
        doc.select(&[left, right]);
        let before = doc.state().objects.len();
        run(&mut doc, &["contour", "0,0,0", "0,0,1", "1"]);
        // Planes at z = 0, 1 and 2: two outlines on each.
        let made = &doc.state().objects[before..];
        assert_eq!(made.len(), 6, "{:?}", made.len());
        for o in made {
            let length = o.curve().unwrap().length().unwrap();
            assert!((length - 8.0).abs() < 1e-6, "{length}");
        }
    }
}
