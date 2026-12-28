//! A page drawn smaller or larger, to fit a chosen paper: the page is scaled, centred on the paper
//! and turned to the paper's orientation when its own is the other way round. Text and drawn
//! shapes scale with the page; line widths and dashes scale only when asked (the print panel's
//! "Scale line widths").

use curva_document::drawing::{Mark, Page, PageArc};

/// The paper's size turned, if needed, to match the page's orientation: wide pages get a wide
/// paper, tall pages a tall one.
fn oriented(page: [f64; 2], paper: [f64; 2]) -> [f64; 2] {
    if (page[0] > page[1]) == (paper[0] > paper[1]) {
        paper
    } else {
        [paper[1], paper[0]]
    }
}

/// The scale a page of `page` millimetres is drawn at to fit `paper` millimetres, as a fraction:
/// 0.5 is half size. A page that already fits is drawn at the scale it fits.
#[must_use]
pub fn fit_scale(page: [f64; 2], paper: [f64; 2]) -> f64 {
    let paper = oriented(page, paper);
    (paper[0] / page[0]).min(paper[1] / page[1])
}

/// The page at its own size, centred on `paper` and not scaled: a sheet drawn at a fixed scale
/// keeps that scale on the paper. The page takes the paper's size.
#[must_use]
pub fn place_at_size(page: &Page, paper: [f64; 2]) -> Page {
    let paper = oriented(page.size, paper);
    let shift = [
        (paper[0] - page.size[0]) / 2.0,
        (paper[1] - page.size[1]) / 2.0,
    ];
    let at = |p: [f64; 2]| [shift[0] + p[0], shift[1] + p[1]];
    let marks = page
        .marks
        .iter()
        .map(|mark| fit_mark(mark, &at, 1.0, false))
        .collect();
    Page {
        name: page.name.clone(),
        size: paper,
        marks,
    }
}

/// The same page drawn at `fit_scale` on the paper, centred, with lines' widths and dashes scaled
/// as well when `scale_widths` is set. The page takes the paper's size.
#[must_use]
pub fn fit_page(page: &Page, paper: [f64; 2], scale_widths: bool, margin: f64) -> Page {
    let paper = oriented(page.size, paper);
    let printable = super::margin::printable_area(paper, margin);
    let k = fit_scale(page.size, printable);
    // Centred on the printable area, which starts one margin in from each edge of the paper.
    let offset = [
        margin + (printable[0] - page.size[0] * k) / 2.0,
        margin + (printable[1] - page.size[1] * k) / 2.0,
    ];
    let at = |p: [f64; 2]| [offset[0] + p[0] * k, offset[1] + p[1] * k];
    let marks = page
        .marks
        .iter()
        .map(|mark| fit_mark(mark, &at, k, scale_widths))
        .collect();
    Page {
        name: page.name.clone(),
        size: paper,
        marks,
    }
}

/// One mark, moved by `at` and scaled by `k`.
fn fit_mark(mark: &Mark, at: &dyn Fn([f64; 2]) -> [f64; 2], k: f64, widths: bool) -> Mark {
    match mark {
        Mark::Line {
            points,
            closed,
            colour,
            width,
            dashes,
            source,
            arc,
        } => Mark::Line {
            points: points.iter().map(|p| at(*p)).collect(),
            closed: *closed,
            colour: *colour,
            width: if widths { width * k } else { *width },
            dashes: if widths {
                dashes.iter().map(|d| d * k).collect()
            } else {
                dashes.clone()
            },
            source: *source,
            arc: arc.as_ref().map(|a| fit_arc(a, at, k)),
        },
        Mark::Fill {
            contours,
            colour,
            source,
        } => Mark::Fill {
            contours: contours
                .iter()
                .map(|contour| contour.iter().map(|p| at(*p)).collect())
                .collect(),
            colour: *colour,
            source: *source,
        },
        Mark::Hatch {
            rings,
            pattern,
            scale,
            base,
            colour,
            width,
            source,
        } => Mark::Hatch {
            rings: rings
                .iter()
                .map(|ring| ring.iter().map(|p| at(*p)).collect())
                .collect(),
            pattern: pattern.clone(),
            scale: scale * k,
            base: at(*base),
            colour: *colour,
            width: if widths { width * k } else { *width },
            source: *source,
        },
        Mark::Text {
            content,
            origin,
            direction,
            letters,
            source,
        } => Mark::Text {
            content: content.clone(),
            origin: at(*origin),
            direction: *direction,
            letters: letters * k,
            source: *source,
        },
    }
}

/// An arc or circle moved by `at` and scaled by `k`.
fn fit_arc(arc: &PageArc, at: &dyn Fn([f64; 2]) -> [f64; 2], k: f64) -> PageArc {
    match arc {
        PageArc::Arc {
            centre,
            radius,
            start_deg,
            sweep_deg,
        } => PageArc::Arc {
            centre: at(*centre),
            radius: radius * k,
            start_deg: *start_deg,
            sweep_deg: *sweep_deg,
        },
        PageArc::Circle { centre, radius } => PageArc::Circle {
            centre: at(*centre),
            radius: radius * k,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::drawing::{Mark, Page};

    fn page(size: [f64; 2]) -> Page {
        Page {
            name: "Sheet".to_owned(),
            size,
            marks: vec![
                Mark::Line {
                    points: vec![[0.0, 0.0], [100.0, 0.0]],
                    closed: false,
                    colour: [0.0; 3],
                    width: 0.5,
                    dashes: vec![2.0, 1.0],
                    source: None,
                    arc: None,
                },
                Mark::Text {
                    content: "T".to_owned(),
                    origin: [10.0, 10.0],
                    direction: [1.0, 0.0],
                    letters: 4.0,
                    source: None,
                },
            ],
        }
    }

    #[test]
    fn a_page_is_drawn_to_fit_its_paper_and_the_paper_turns_to_match() {
        // A wide page of 400 by 200 on a paper of 200 by 100: half size.
        let scale = fit_scale([400.0, 200.0], [200.0, 100.0]);
        assert!((scale - 0.5).abs() < 1e-9, "scale {scale}");
        let wide = fit_page(&page([400.0, 200.0]), [200.0, 100.0], true, 0.0);
        assert_eq!(wide.size, [200.0, 100.0]);
        // A tall page of 200 by 400 on a landscape paper of 200 by 100: the paper turns, half size.
        let tall = fit_page(&page([200.0, 400.0]), [200.0, 100.0], true, 0.0);
        assert_eq!(tall.size, [100.0, 200.0], "the paper turns to the page");
        assert!((fit_scale([200.0, 400.0], [100.0, 200.0]) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn line_widths_scale_only_when_asked() {
        let scaled = fit_page(&page([200.0, 100.0]), [100.0, 50.0], true, 0.0);
        let kept = fit_page(&page([200.0, 100.0]), [100.0, 50.0], false, 0.0);
        let width = |p: &Page| match &p.marks[0] {
            Mark::Line { width, .. } => *width,
            _ => unreachable!(),
        };
        assert!((width(&scaled) - 0.25).abs() < 1e-9, "scaled to half");
        assert!((width(&kept) - 0.5).abs() < 1e-9, "kept as set");
    }

    #[test]
    fn text_scales_with_the_page_whichever_the_line_choice() {
        let kept = fit_page(&page([200.0, 100.0]), [100.0, 50.0], false, 0.0);
        match &kept.marks[1] {
            Mark::Text { letters, .. } => assert!((letters - 2.0).abs() < 1e-9),
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod margin_fit_tests {
    use super::*;
    use curva_document::drawing::Page;

    #[test]
    fn a_margin_keeps_the_drawn_page_inside_the_printable_area() {
        // A 200 by 100 page on A4 landscape (297 by 210) at a 10 mm margin: the printable area is
        // 277 by 190, so the page is drawn at 277 / 200 and starts 10 mm in from the paper's edge.
        let page = Page {
            name: "Plan".to_owned(),
            size: [200.0, 100.0],
            marks: Vec::new(),
        };
        let fitted = fit_page(&page, [210.0, 297.0], true, 10.0);
        assert_eq!(fitted.size, [297.0, 210.0], "the paper turns to the page");
        let k = fit_scale(
            page.size,
            super::super::margin::printable_area([297.0, 210.0], 10.0)[0..2]
                .try_into()
                .unwrap(),
        );
        assert!((k - 1.385).abs() < 1e-3, "scale {k}");
    }
}

#[cfg(test)]
mod true_size_tests {
    use super::*;
    use curva_document::drawing::{Mark, Page};

    #[test]
    fn a_line_of_100_mm_stays_100_mm_when_placed_at_size() {
        let page = Page {
            name: "Plan".to_owned(),
            size: [200.0, 100.0],
            marks: vec![Mark::Line {
                points: vec![[0.0, 0.0], [100.0, 0.0]],
                closed: false,
                colour: [0.0; 3],
                width: 0.25,
                dashes: Vec::new(),
                source: None,
                arc: None,
            }],
        };
        let placed = place_at_size(&page, [297.0, 210.0]);
        assert_eq!(placed.size, [297.0, 210.0]);
        match &placed.marks[0] {
            Mark::Line { points, .. } => {
                assert!(
                    ((points[1][0] - points[0][0]) - 100.0).abs() < 1e-9,
                    "length kept"
                );
            }
            _ => unreachable!(),
        }
    }
}
