//! `Volume`: measures closed solids and closed meshes, each and in total, as in Rhino (#925).

use crate::commands::support::{figures, measured_bodies};
use crate::commands::{ask_objects, geometry_failed};
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct Volume;

impl Command for Volume {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let chosen = crate::commands::support::chosen(doc, &answer);
        // A built wall or door counts by its solids, as Rhino measures what the wall is.
        let bodies = measured_bodies(doc, &chosen);
        let meshes: Vec<&curva_mesh::Mesh> = doc
            .state()
            .objects
            .iter()
            .filter(|o| chosen.contains(&o.id))
            .filter_map(|o| o.shape.mesh())
            .collect();
        if bodies.is_empty() && meshes.is_empty() {
            return ask_objects("prompt.volume.objects");
        }
        if bodies.iter().any(|(_, body)| !body.is_solid()) {
            return Step::Failed(Message::new("error.volume_needs_solids"));
        }
        let mut each = Vec::new();
        for (_, body) in &bodies {
            match body.volume() {
                Ok(volume) => each.push(volume),
                Err(error) => return geometry_failed(&error),
            }
        }
        for mesh in meshes {
            // Rhino counts a mesh whose faces point inwards by its size, too.
            match mesh.volume() {
                Some(volume) => each.push(volume.abs()),
                None => return Step::Failed(Message::new("error.volume_needs_solids")),
            }
        }
        let total: f64 = each.iter().sum();
        let unit = doc.state().unit.symbol().to_owned();
        let message = if each.len() == 1 {
            Message::with("done.volume", vec![figures(total), unit])
        } else {
            let listed: Vec<String> = each.iter().map(|v| figures(*v)).collect();
            Message::with(
                "done.volumes",
                vec![listed.join(", "), figures(total), unit],
            )
        };
        Step::Done(Some(message))
    }
}

#[cfg(test)]
mod tests {
    use super::figures;
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn it_measures_a_cube_and_a_cylinder_and_adds_them() {
        let mut doc = Document::default();
        let cube = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap());
        let ring = Curve::circle([30.0, 0.0, 0.0], 5.0).unwrap();
        let cylinder = doc.add_body(Body::extruded(&[ring], [0.0, 0.0, 1.0], 10.0, true).unwrap());
        doc.select(&[cube]);
        let log = run(&mut doc, &["volume"]).log().to_vec();
        assert!(log.iter().any(|line| line.contains("1000 ")), "{log:?}");
        doc.select(&[cube, cylinder]);
        let log = run(&mut doc, &["volume"]).log().to_vec();
        assert!(
            log.iter()
                .any(|line| line.contains("785.398") && line.contains("1785.4 ")),
            "{log:?}"
        );
    }

    #[test]
    fn an_open_surface_is_refused() {
        let mut doc = Document::default();
        let square = Curve::polyline(
            vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            true,
        )
        .unwrap();
        let id = doc.add_body(Body::planar(&[square]).unwrap());
        doc.select(&[id]);
        let log = run(&mut doc, &["volume"]).log().to_vec();
        assert!(log.iter().any(|line| line.contains("closed")), "{log:?}");
    }

    /// Rhino 8, `MeshBox 0,0,0 2,2,0 2` at 10 faces a side, 5 December 2026 (#925): Volume 8,
    /// and both centroids at 1,1,1.
    #[test]
    fn a_closed_mesh_is_measured_as_in_rhino() {
        let mut doc = Document::default();
        run(&mut doc, &["meshbox", "0,0,0", "2,2,0", "2"]);
        let mesh = doc.state().objects.last().unwrap().id;
        doc.select(&[mesh]);
        let log = run(&mut doc, &["volume"]).log().to_vec();
        assert!(
            log.iter().any(|line| line.contains("Volume: 8 ")),
            "{log:?}"
        );
        for command in ["volumecentroid", "areacentroid"] {
            doc.select(&[mesh]);
            let log = run(&mut doc, &[command]).log().to_vec();
            assert!(
                log.iter()
                    .any(|line| line.contains("1.0000, 1.0000, 1.0000")),
                "{command}: {log:?}"
            );
        }
    }

    #[test]
    fn six_significant_figures() {
        assert_eq!(figures(785.398_163), "785.398");
        assert_eq!(figures(1000.0), "1000");
        assert_eq!(figures(0.001_234_567), "0.00123457");
    }

    /// A library wall 5000 long, 2700 high, 230 thick, with a standard 900 × 2100 door cut through
    /// it: 5000 × 230 × 2700 − 900 × 2100 × 230 = 2 670 300 000 mm³, which is 2.6703 m³.
    #[test]
    fn a_wall_with_its_door_is_measured_by_its_solids() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        run(&mut doc, &["door", "2500,0"]);
        doc.select(&[wall]);
        let log = run(&mut doc, &["volume"]).log().to_vec();
        assert!(
            log.iter().any(|line| line.contains("2670300000 mm³")),
            "{log:?}"
        );
        doc.set_unit(curva_document::Unit::Metres, true);
        doc.select(&[wall]);
        let log = run(&mut doc, &["volume"]).log().to_vec();
        assert!(log.iter().any(|line| line.contains("2.6703 m³")), "{log:?}");
    }
}
