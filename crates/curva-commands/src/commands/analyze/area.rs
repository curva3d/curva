//! `Area`, as in Rhino: measures surfaces, polysurfaces and solids, meshes, and the area inside
//! closed flat curves. For a solid, or a built wall or door, it is the surface area of every face.

use super::length::{UNITS, factor, objects_step, unit_named, units_step};
use crate::commands::support::measured_bodies;
use crate::commands::{curves_of, geometry_failed, objects_or_selection, unexpected};
use crate::{Answer, Command, Message, Step};
use curva_document::{Document, Unit};

/// The running command. `Units` shows the area in a chosen unit, as `Length` does.
#[derive(Default)]
pub struct Area {
    /// Waiting for the unit word after `Units`.
    choosing: bool,
    unit: Option<Unit>,
}

impl Command for Area {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if self.choosing {
            let Some(Answer::Option(word)) = answer else {
                return unexpected();
            };
            let Some(unit) = unit_named(word) else {
                return units_step();
            };
            self.choosing = false;
            self.unit = Some(unit);
            return objects_step("prompt.area.objects");
        }
        if matches!(answer, Some(Answer::Option(UNITS))) {
            self.choosing = true;
            return units_step();
        }
        let Some(chosen) = objects_or_selection(doc, answer) else {
            return objects_step("prompt.area.objects");
        };
        let mut total = 0.0;
        for (_, curve) in curves_of(doc, &chosen) {
            match curve.area() {
                Ok(area) => total += area,
                Err(error) => return geometry_failed(&error),
            }
        }
        // Solids, and the solids of a built wall or door, count every face: the reveals of an
        // opening are faces too.
        let solids = measured_bodies(doc, &chosen);
        for (_, body) in &solids {
            match body.area() {
                Ok(area) => total += area,
                Err(error) => return geometry_failed(&error),
            }
        }
        for object in doc
            .state()
            .objects
            .iter()
            .filter(|o| chosen.contains(&o.id))
        {
            if let Some(mesh) = object.shape.mesh() {
                total += mesh.area();
            }
        }
        // An area is a square of lengths, so it converts by the factor squared.
        let text = match self.unit {
            Some(unit) => curva_document::units::format_area(
                total * factor(doc.state().unit, unit).powi(2),
                unit,
            ),
            None => curva_document::units::format_area(total, doc.state().unit),
        };
        let key = if solids.is_empty() {
            "done.area"
        } else {
            "done.area_solids"
        };
        Step::Done(Some(Message::with(key, vec![text])))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn it_adds_up_closed_curves() {
        let mut doc = Document::default();
        let a = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let b = doc.add(
            Curve::polyline(
                vec![[5.0, 0.0, 0.0], [7.0, 0.0, 0.0], [7.0, 2.0, 0.0]],
                true,
            )
            .unwrap(),
        );
        doc.select(&[a, b]);
        let processor = run(&mut doc, &["area"]);
        assert!(
            processor.log()[0].contains("5.142"),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn it_measures_surfaces_and_solids_as_rhino_does() {
        for (steps, area) in [
            (vec!["box", "0,0,0", "10,5,0", "3"], "190"),
            (vec!["plane", "0,0,0", "10,5,0"], "50"),
        ] {
            let mut doc = Document::default();
            run(&mut doc, &steps);
            let id = doc.state().objects[0].id;
            doc.select(&[id]);
            let processor = run(&mut doc, &["area"]);
            assert!(processor.log()[0].contains(area), "{:?}", processor.log());
        }
    }

    #[test]
    fn a_solid_says_it_is_the_surface_area_of_all_its_faces() {
        let mut doc = Document::default();
        run(&mut doc, &["box", "0,0,0", "10,5,0", "3"]);
        let id = doc.state().objects[0].id;
        doc.select(&[id]);
        let processor = run(&mut doc, &["area"]);
        assert!(
            processor.log()[0]
                .contains("Surface area of all faces, curves and meshes picked: 190.000 mm²"),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn an_open_curve_is_reported() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["area"]);
        assert!(processor.log()[0].contains("not closed"));
    }
}
