//! A plan page as the viewport draws it: the page's own line marks, turned into the vertices the
//! graphics card draws, with the page's colours, widths and dashes. The screen adds nothing a page
//! does not have here: no second set of weights, colours or dashes. Fills come later, and each
//! line is drawn as given, so picking and snapping can join it to its object afterwards.

use crate::lines::{FaceKind, LineKind, MeshVertex, NO_OBJECT, Vertex, line_width};
use crate::patterns::pattern_number;
use curva_document::drawing::Mark;
use curva_document::levels::Level;
use curva_kernel::Point;
use lyon_tessellation::math::point;
use lyon_tessellation::path::Path;
use lyon_tessellation::{BuffersBuilder, FillOptions, FillTessellator, FillVertex, VertexBuffers};

/// The object a page line or fill carries to the screen, so the selection can colour it. A mark from no
/// object, or an id too big for the screen, carries none.
fn screen_object(source: Option<u64>) -> u32 {
    source
        .and_then(|id| u32::try_from(id).ok())
        .unwrap_or(NO_OBJECT)
}

/// The vertices of a page's lines, two to a segment, each end placed by `to_screen` (the caller's
/// map from the page's millimetres to model units). Dashes the graphics card holds are drawn by
/// it; the others are cut here, in millimetres on the page, before they are placed. Fills are not
/// drawn here.
#[must_use]
pub fn page_vertices(marks: &[Mark], to_screen: &dyn Fn([f64; 2]) -> [f32; 3]) -> Vec<Vertex> {
    let mut vertices = Vec::new();
    // A hatch is one item on the page; its lines are made here, for the screen only.
    let hatch_lines: Vec<Mark> = marks
        .iter()
        .filter(|mark| matches!(mark, Mark::Hatch { .. }))
        .flat_map(Mark::strokes)
        .collect();
    let lines = marks
        .iter()
        .filter(|mark| !matches!(mark, Mark::Hatch { .. }));
    for mark in lines.chain(hatch_lines.iter()) {
        let Mark::Line {
            points,
            closed,
            colour,
            width,
            dashes,
            source,
            ..
        } = mark
        else {
            continue;
        };
        let mut ends: Vec<[f64; 2]> = points.clone();
        if *closed && points.len() > 2 {
            ends.push(points[0]);
        }
        let card = pattern_number(dashes);
        let runs = match card {
            Some(_) => vec![ends],
            None if dashes.is_empty() => vec![ends],
            None => dash_runs(&ends, dashes),
        };
        let pattern = card.unwrap_or(0);
        for run in runs {
            for pair in run.windows(2) {
                for end in pair {
                    vertices.push(Vertex {
                        position: to_screen(*end),
                        colour: *colour,
                        width: line_width(Some(*width), false),
                        object: screen_object(*source),
                        kind: LineKind::Given,
                        pattern,
                    });
                }
            }
        }
    }
    vertices
}

/// The parts of a polyline that are drawn with `dashes` (dash and gap lengths, alternating, in the
/// same units as the points), starting with a dash at its first point. A line with no positive
/// length in its dashes is drawn whole.
fn dash_runs(points: &[[f64; 2]], dashes: &[f64]) -> Vec<Vec<[f64; 2]>> {
    if !dashes.iter().any(|d| *d > 0.0) || points.is_empty() {
        return vec![points.to_vec()];
    }
    let mut runs = Vec::new();
    let mut run = vec![points[0]];
    let mut on = true;
    let mut index = 0;
    let mut left = dashes[0];
    for pair in points.windows(2) {
        let mut from = pair[0];
        let delta = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
        let length = delta[0].hypot(delta[1]);
        if length <= 0.0 {
            continue;
        }
        let direction = [delta[0] / length, delta[1] / length];
        let mut travelled = 0.0;
        while travelled < length {
            let step = left.min(length - travelled);
            let next = [from[0] + direction[0] * step, from[1] + direction[1] * step];
            if on {
                run.push(next);
            }
            travelled += step;
            from = next;
            left -= step;
            if left <= 0.0 {
                if on {
                    runs.push(std::mem::take(&mut run));
                } else {
                    run = vec![from];
                }
                on = !on;
                index = (index + 1) % dashes.len();
                left = dashes[index];
            }
        }
    }
    if on && run.len() > 1 {
        runs.push(run);
    }
    runs
}

/// The triangles of a page's fills, three vertices each, in the page's colours. A fill's contours
/// are filled even-odd, as the page's own fill is, so a contour inside another is a hole. Each
/// corner is placed by `to_screen`, as for the lines.
#[must_use]
pub fn page_faces(marks: &[Mark], to_screen: &dyn Fn([f64; 2]) -> [f32; 3]) -> Vec<MeshVertex> {
    let mut faces = Vec::new();
    for mark in marks {
        let Mark::Fill {
            contours,
            colour,
            source,
            ..
        } = mark
        else {
            continue;
        };
        let mut path = Path::builder();
        let mut any = false;
        // The triangles are made in 32 bits, from the fill's own first corner, so they are as exact
        // far from the model's origin as at it.
        let [left, low] = contours
            .iter()
            .find_map(|c| c.first())
            .copied()
            .unwrap_or_default();
        let near = |[x, y]: [f64; 2]| point((x - left) as f32, (y - low) as f32);
        for contour in contours.iter().filter(|c| c.len() >= 3) {
            path.begin(near(contour[0]));
            for corner in &contour[1..] {
                path.line_to(near(*corner));
            }
            path.end(true);
            any = true;
        }
        if !any {
            continue;
        }
        let path = path.build();
        let mut buffers: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
        let filled = FillTessellator::new().tessellate_path(
            &path,
            &FillOptions::even_odd(),
            &mut BuffersBuilder::new(&mut buffers, |vertex: FillVertex| {
                vertex.position().to_array()
            }),
        );
        if filled.is_err() {
            continue;
        }
        for index in &buffers.indices {
            let [x, y] = buffers.vertices[*index as usize];
            faces.push(MeshVertex {
                position: to_screen([left + f64::from(x), low + f64::from(y)]),
                normal: [0.0, 0.0, 1.0],
                colour: *colour,
                object: screen_object(*source),
                kind: FaceKind::Given,
            });
        }
    }
    faces
}

/// The cut a plan of a level is taken at: the level's elevation plus the plan's cut height above
/// it, which the style gives in metres. `unit_mm` is the model's unit in millimetres.
#[must_use]
pub fn level_plan_cut(elevation: f64, plan_height_metres: f32, unit_mm: f64) -> f64 {
    elevation + metres_of(plan_height_metres) * 1000.0 / unit_mm
}

/// A height in metres as the style states it, in 64 bits at the number it was typed as. A plain
/// widening from 32 bits would turn 1.2 into 1.2000000476837158, so the height takes the shortest
/// decimal that is the 32-bit number, which is the one typed.
#[must_use]
pub fn metres_of(height: f32) -> f64 {
    height.to_string().parse().unwrap_or(f64::from(height))
}

/// Where a paper point of a page lies on the screen, in model units: the page is in millimetres on
/// paper, and the model's unit is `unit_mm` millimetres. Measured from `origin`, the point the scene
/// is measured from (`Outlines::drawing_origin`), as the camera and everything else on the screen
/// are; the subtraction is in 64 bits, so a plan far from the model's origin draws as exactly as one
/// at it. The PDF writer takes the same page point through `curva_document::drawing::pdf_point`.
#[must_use]
pub fn page_to_screen(page: [f64; 2], unit_mm: f64, origin: Point) -> [f32; 3] {
    [
        (page[0] / unit_mm - origin[0]) as f32,
        (page[1] / unit_mm - origin[1]) as f32,
        -origin[2] as f32,
    ]
}

/// The cut a viewport's plan shows, answered from its level, or from height zero where the model
/// has no level (a new model starts without one). This is the one place a pane's plan is
/// answered; when the layouts stream comes in, only this function needs to change.
#[must_use]
pub fn pane_plan_cut(level: Option<&Level>, plan_height_metres: f32, unit_mm: f64) -> f64 {
    match level {
        // A level with its own cut height cuts there; a level from before the field has none.
        Some(level) if level.cut_height > 0.0 => level.elevation + level.cut_height,
        _ => level_plan_cut(
            level.map_or(0.0, |level| level.elevation),
            plan_height_metres,
            unit_mm,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(point: [f64; 2]) -> [f32; 3] {
        [point[0] as f32, point[1] as f32, 0.0]
    }

    fn line(points: Vec<[f64; 2]>, closed: bool, dashes: Vec<f64>) -> Mark {
        Mark::Line {
            points,
            closed,
            colour: [1.0, 0.0, 0.0],
            width: 0.25,
            dashes,
            source: Some(7),
            arc: None,
        }
    }

    #[test]
    fn an_open_line_is_a_segment_for_each_pair_of_points() {
        let marks = [line(
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            false,
            Vec::new(),
        )];
        let vertices = page_vertices(&marks, &flat);
        assert_eq!(vertices.len(), 4);
        assert_eq!(vertices[1].position, [1.0, 0.0, 0.0]);
        assert_eq!(vertices[2].position, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_closed_line_runs_back_to_its_first_point() {
        let marks = [line(
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            true,
            Vec::new(),
        )];
        let vertices = page_vertices(&marks, &flat);
        assert_eq!(vertices.len(), 6);
        assert_eq!(vertices[5].position, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_line_from_an_object_carries_its_id_to_the_screen() {
        let mut marks = [line(vec![[0.0, 0.0], [1.0, 0.0]], false, Vec::new())];
        if let Mark::Line { source, .. } = &mut marks[0] {
            *source = Some(7);
        }
        assert_eq!(page_vertices(&marks, &flat)[0].object, 7);
    }

    #[test]
    fn the_page_colour_and_width_are_kept_and_lines_are_drawn_as_given() {
        let marks = [line(vec![[0.0, 0.0], [1.0, 0.0]], false, Vec::new())];
        let vertex = page_vertices(&marks, &flat)[0];
        assert_eq!(vertex.colour, [1.0, 0.0, 0.0]);
        assert_eq!(vertex.width, line_width(Some(0.25), false));
        // The line carries the object it came from (its source id, 7 here), so selection reaches it.
        assert_eq!(vertex.object, 7);
        assert_eq!(vertex.kind, LineKind::Given);
        assert_eq!(vertex.pattern, 0);
    }

    #[test]
    fn a_dashed_line_is_cut_in_its_pages_millimetres() {
        // Dashes of 2 and gaps of 2 along 10 mm: dashes at 0–2, 4–6 and 8–10.
        let runs = dash_runs(&[[0.0, 0.0], [10.0, 0.0]], &[2.0, 2.0]);
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[1], vec![[4.0, 0.0], [6.0, 0.0]]);
    }

    #[test]
    fn a_pattern_the_card_holds_is_its_number_and_the_line_is_not_cut() {
        let marks = [line(vec![[0.0, 0.0], [10.0, 0.0]], false, vec![2.0, 2.0])];
        let vertices = page_vertices(&marks, &flat);
        assert_eq!(vertices.len(), 2);
        assert_ne!(vertices[0].pattern, 0);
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

#[cfg(test)]
mod face_tests {
    use super::*;

    #[test]
    fn a_fill_with_a_hole_covers_its_outline_less_the_hole() {
        let outer = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let hole = vec![[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0]];
        let marks = [Mark::Fill {
            contours: vec![outer, hole],
            colour: [0.5; 3],
            source: None,
        }];
        let faces = page_faces(&marks, &|p| [p[0] as f32, p[1] as f32, 0.0]);
        let area: f64 = faces
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let (a, b, c) = (t[0].position, t[1].position, t[2].position);
                let cross = (f64::from(b[0] - a[0]) * f64::from(c[1] - a[1]))
                    - (f64::from(b[1] - a[1]) * f64::from(c[0] - a[0]));
                cross.abs() / 2.0
            })
            .sum();
        assert!((area - 96.0).abs() < 1e-3, "area {area}");
        assert!(faces.iter().all(|v| v.kind == FaceKind::Given));
    }
}

#[cfg(test)]
mod cut_tests {
    use super::*;

    #[test]
    fn a_level_plan_is_cut_its_plan_height_above_the_level() {
        assert_eq!(level_plan_cut(0.0, 1.2, 1.0), 1200.0);
        assert_eq!(level_plan_cut(3000.0, 1.2, 10.0), 3120.0);
    }

    #[test]
    fn a_pane_with_no_level_cuts_at_the_plan_height_above_zero() {
        assert_eq!(pane_plan_cut(None, 1.2, 1.0), 1200.0);
        let level = Level {
            id: 1,
            name: "Ground".to_string(),
            elevation: 0.0,
            cut_height: 0.0,
            hidden: false,
        };
        assert_eq!(pane_plan_cut(Some(&level), 1.2, 1.0), 1200.0);
    }

    #[test]
    fn a_level_with_its_own_cut_height_cuts_there() {
        let level = Level {
            id: 1,
            name: "First".to_string(),
            elevation: 3.0,
            cut_height: 1.4,
            hidden: false,
        };
        assert!((pane_plan_cut(Some(&level), 1.2, 1.0) - 4.4).abs() < 1e-9);
    }

    /// Fifty kilometres out, a point still lands to a hundredth of a millimetre where the scene is
    /// measured from, and a fill keeps its shape.
    #[test]
    fn a_plan_far_from_the_origin_is_as_exact_as_one_at_it() {
        let origin = [50_000_000.0, -50_000_000.0, 3000.0];
        let at = |page| page_to_screen(page, 1.0, origin);
        let screen = at([50_000_120.25, -49_999_959.5]);
        assert!((screen[0] - 120.25).abs() < 0.01 && (screen[1] - 40.5).abs() < 0.01);
        assert!(
            (screen[2] + 3000.0).abs() < 0.01,
            "on the model's ground plane"
        );
        let corner = |x: f64, y: f64| [origin[0] + x, origin[1] + y];
        let fill = Mark::Fill {
            contours: vec![vec![
                corner(0.0, 0.0),
                corner(1.5, 0.0),
                corner(1.5, 1.5),
                corner(0.0, 1.5),
            ]],
            colour: [0.5; 3],
            source: None,
        };
        let faces = page_faces(&[fill], &at);
        assert_eq!(faces.len(), 6, "two triangles");
        for vertex in faces {
            for value in &vertex.position[..2] {
                let off = value.abs().min((value - 1.5).abs());
                assert!(off < 0.01, "a corner of the square, found {value}");
            }
        }
    }

    /// The screen and the PDF take a paper point to the same place: the screen's model units,
    /// undone to millimetres, give the point back, and the PDF puts it where its own mapping does,
    /// with the page's height flipped to the PDF's top edge.
    #[test]
    fn the_screen_and_the_pdf_put_a_paper_point_in_the_same_place() {
        let unit_mm = 10.0;
        let height = 297.0;
        for page in [[0.0, 0.0], [120.5, 40.25], [210.0, 297.0]] {
            let screen = page_to_screen(page, unit_mm, [0.0; 3]);
            let back = [
                f64::from(screen[0]) * unit_mm,
                f64::from(screen[1]) * unit_mm,
            ];
            assert!((back[0] - page[0]).abs() < 1e-3 && (back[1] - page[1]).abs() < 1e-3);
            let [x, y] = curva_document::drawing::pdf_point(back, height);
            let [px, py] = curva_document::drawing::pdf_point(page, height);
            assert!((x - px).abs() < 1e-3 && (y - py).abs() < 1e-3);
        }
        let [_, bottom] = curva_document::drawing::pdf_point([0.0, 0.0], height);
        assert!((f64::from(bottom) - height * curva_document::drawing::POINTS_PER_MM).abs() < 1e-3);
    }
}
