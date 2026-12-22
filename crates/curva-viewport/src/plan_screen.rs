//! A plan page as the viewport draws it: the page's own line marks, turned into the vertices the
//! graphics card draws, with the page's colours and widths. The screen adds nothing a page does
//! not have here: no second set of weights or colours. Dashes and fills come later, and each line
//! is drawn as given, so picking and snapping can join it to its object afterwards.

use crate::lines::{LineKind, NO_OBJECT, Vertex, line_width};
use curva_document::drawing::Mark;

/// The vertices of a page's lines, two to a segment, each segment's ends placed by `to_screen`
/// (the caller's map from the page's millimetres to model units). Fills are not drawn here.
#[must_use]
pub fn page_vertices(marks: &[Mark], to_screen: &dyn Fn([f64; 2]) -> [f32; 3]) -> Vec<Vertex> {
    let mut vertices = Vec::new();
    for mark in marks {
        let Mark::Line {
            points,
            closed,
            colour,
            width,
            ..
        } = mark
        else {
            continue;
        };
        let mut ends: Vec<[f64; 2]> = points.clone();
        if *closed && points.len() > 2 {
            ends.push(points[0]);
        }
        for pair in ends.windows(2) {
            for end in pair {
                vertices.push(Vertex {
                    position: to_screen(*end),
                    colour: *colour,
                    width: line_width(Some(*width), false),
                    object: NO_OBJECT,
                    kind: LineKind::Given,
                    pattern: 0,
                });
            }
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(point: [f64; 2]) -> [f32; 3] {
        [point[0] as f32, point[1] as f32, 0.0]
    }

    fn line(points: Vec<[f64; 2]>, closed: bool) -> Mark {
        Mark::Line {
            points,
            closed,
            colour: [1.0, 0.0, 0.0],
            width: 0.25,
            dashes: Vec::new(),
            source: Some(7),
        }
    }

    #[test]
    fn an_open_line_is_a_segment_for_each_pair_of_points() {
        let marks = [line(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], false)];
        let vertices = page_vertices(&marks, &flat);
        assert_eq!(vertices.len(), 4);
        assert_eq!(vertices[1].position, [1.0, 0.0, 0.0]);
        assert_eq!(vertices[2].position, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_closed_line_runs_back_to_its_first_point() {
        let marks = [line(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], true)];
        let vertices = page_vertices(&marks, &flat);
        assert_eq!(vertices.len(), 6);
        assert_eq!(vertices[5].position, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_page_colour_and_width_are_kept_and_lines_are_drawn_as_given() {
        let marks = [line(vec![[0.0, 0.0], [1.0, 0.0]], false)];
        let vertex = page_vertices(&marks, &flat)[0];
        assert_eq!(vertex.colour, [1.0, 0.0, 0.0]);
        assert_eq!(vertex.width, line_width(Some(0.25), false));
        assert_eq!(vertex.object, NO_OBJECT);
        assert_eq!(vertex.kind, LineKind::Given);
    }

    #[test]
    fn a_fill_is_not_drawn_as_a_line() {
        let marks = [Mark::Fill {
            contours: vec![vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]],
            colour: [0.5; 3],
            source: None,
        }];
        assert!(page_vertices(&marks, &flat).is_empty());
    }
}
