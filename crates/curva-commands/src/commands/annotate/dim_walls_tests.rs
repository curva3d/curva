//! `DimWalls` through typed commands: the draft's house, 8000 by 6000 with walls of 300 mm, a door
//! from 1000 to 1900 and a window from 5000 to 6200 on the south side (millimetre model).

use crate::commands::run;
use curva_architecture::walls::WALL_TYPE;
use curva_document::annotation::{Annotation, Dimension};
use curva_document::{Document, Shape};

fn walls_of(doc: &Document) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| {
            doc.opo_object(o.id)
                .is_some_and(|w| w.opo_type == WALL_TYPE)
        })
        .map(|o| o.id)
        .collect()
}

fn dimensions(doc: &Document) -> Vec<Dimension> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Dimension(d)) => Some(d.clone()),
            _ => None,
        })
        .collect()
}

fn house() -> Document {
    let mut doc = Document::default();
    run(&mut doc, &["level", "Ground", ""]);
    run(
        &mut doc,
        &["wallrectangle", "Thickness", "300", "8000,6000", "0,0"],
    );
    run(&mut doc, &["door", "1450,0"]);
    run(&mut doc, &["window", "5600,0"]);
    doc
}

/// The length of a dimension along X.
fn length(d: &Dimension) -> f64 {
    d.second[0] - d.first[0]
}

#[test]
fn the_south_side_draws_the_overall_length_and_the_openings_row() {
    let mut doc = house();
    let walls = walls_of(&doc);
    assert_eq!(walls.len(), 4);
    doc.select(&walls);
    run(&mut doc, &["dimwalls", "", "South"]);
    let dims = dimensions(&doc);
    // The walls row repeats the overall row, so it is left out: one overall dimension and five
    // openings dimensions.
    assert_eq!(dims.len(), 6, "{} dimensions", dims.len());
    // The outer face of the south wall is at -150. The openings row sits at the distance, 1000
    // out from it, nearest the wall; the walls row (skipped) would be a spacing further out, and
    // the overall row the spacing after that, so the overall is at -1850.
    let mut overall: Vec<&Dimension> = dims
        .iter()
        .filter(|d| (d.line[1] + 1850.0).abs() < 1e-6)
        .collect();
    assert_eq!(overall.len(), 1, "overall row");
    assert!((length(overall.remove(0)) - 8000.0).abs() < 1e-6);
    let mut openings: Vec<f64> = dims
        .iter()
        .filter(|d| (d.line[1] + 1150.0).abs() < 1e-6)
        .map(length)
        .collect();
    openings.sort_by(|a, b| a.total_cmp(b));
    let want = [900.0, 1000.0, 1200.0, 1800.0, 3100.0];
    assert_eq!(openings.len(), 5, "{openings:?}");
    for (got, want) in openings.iter().zip(want) {
        assert!((got - want).abs() < 1e-6, "{openings:?}");
    }
    assert!((openings.iter().sum::<f64>() - 8000.0).abs() < 1e-6);
}

#[test]
fn one_undo_removes_every_dimension_of_the_side() {
    let mut doc = house();
    let walls = walls_of(&doc);
    doc.select(&walls);
    run(&mut doc, &["dimwalls", "", "South"]);
    assert_eq!(dimensions(&doc).len(), 6);
    doc.undo();
    assert!(dimensions(&doc).is_empty());
    assert_eq!(walls_of(&doc).len(), 4);
}

#[test]
fn enter_with_no_walls_on_the_level_says_why_and_asks_again() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["dimwalls", ""]);
    let last = processor.log().len() - 1;
    assert!(processor.is_error_line(last), "{:?}", processor.log());
    assert!(dimensions(&doc).is_empty());
}

/// The same house in a metre model: 8 by 6 metres, the walls 0.3 thick, the door centred at 1.45
/// and the window at 5.6. The rows read in metres: the openings at 1.15 from the outer face of the
/// wall (the distance, 1000 mm), the overall at 1.85.
#[cfg(test)]
mod metre_tests {
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::annotation::{Annotation, Dimension};
    use curva_document::{Document, Shape, Unit};

    fn dimensions(doc: &Document) -> Vec<Dimension> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Dimension(d)) => Some(d.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_south_side_in_a_metre_model_gives_the_same_rows_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        run(&mut doc, &["level", "Ground", ""]);
        run(
            &mut doc,
            &["wallrectangle", "Thickness", "0.3", "8,6", "0,0"],
        );
        run(&mut doc, &["door", "1.45,0"]);
        run(&mut doc, &["window", "5.6,0"]);
        let walls: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|w| w.opo_type == WALL_TYPE)
            })
            .map(|o| o.id)
            .collect();
        assert_eq!(walls.len(), 4);
        doc.select(&walls);
        run(&mut doc, &["dimwalls", "", "South"]);
        let dims = dimensions(&doc);
        assert_eq!(dims.len(), 6, "{} dimensions", dims.len());
        let overall: Vec<&Dimension> = dims
            .iter()
            .filter(|d| (d.line[1] + 1.85).abs() < 1e-6)
            .collect();
        assert_eq!(overall.len(), 1, "overall row");
        assert!((overall[0].second[0] - overall[0].first[0] - 8.0).abs() < 1e-6);
        let mut openings: Vec<f64> = dims
            .iter()
            .filter(|d| (d.line[1] + 1.15).abs() < 1e-6)
            .map(|d| d.second[0] - d.first[0])
            .collect();
        openings.sort_by(|a, b| a.total_cmp(b));
        assert_eq!(openings.len(), 5, "{openings:?}");
        for (got, want) in openings.iter().zip([0.9, 1.0, 1.2, 1.8, 3.1]) {
            assert!((got - want).abs() < 1e-6, "{openings:?}");
        }
    }
}
