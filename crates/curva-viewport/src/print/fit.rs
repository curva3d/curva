//! A page drawn smaller or larger, to fit a chosen paper: the page is scaled, centred on the paper
//! and turned to the paper's orientation when its own is the other way round. Text and drawn
//! shapes scale with the page; line widths and dashes scale only when asked (the print panel's
//! "Scale line widths").

use super::margin::{printable_area, printable_origin};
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

/// The same page drawn at `fit_scale` on the paper, centred, with lines' widths and dashes scaled
/// as well when `scale_widths` is set. The page takes the paper's size.
#[must_use]
pub fn fit_page(page: &Page, paper: [f64; 2], scale_widths: bool) -> Page {
    let paper = oriented(page.size, paper);
    let k = fit_scale(page.size, paper);
    let offset = [
        (paper[0] - page.size[0] * k) / 2.0,
        (paper[1] - page.size[1] * k) / 2.0,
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

/// The same page drawn as large as fits the printable area of `paper` (the paper less `margin` on
/// each edge), centred on the paper, which takes the page's orientation. The page takes the
/// paper's size.
#[must_use]
pub fn fit_within(page: &Page, paper: [f64; 2], margin: f64, scale_widths: bool) -> Page {
    let paper = oriented(page.size, paper);
    let inner = fit_page(page, printable_area(paper, margin), scale_widths);
    let shift = printable_origin(margin);
    let marks = inner
        .marks
        .iter()
        .map(|mark| fit_mark(mark, &|p| shifted(p, shift), 1.0, false))
        .collect();
    Page {
        name: page.name.clone(),
        size: paper,
        marks,
    }
}

/// The same page at its own size, centred on `paper`, which takes the page's orientation. Nothing
/// is scaled: a sheet at a fixed scale keeps it, whether or not it fits (see [`fits_within`]).
#[must_use]
pub fn place_at_size(page: &Page, paper: [f64; 2]) -> Page {
    let paper = oriented(page.size, paper);
    let shift = [
        (paper[0] - page.size[0]) / 2.0,
        (paper[1] - page.size[1]) / 2.0,
    ];
    let marks = page
        .marks
        .iter()
        .map(|mark| fit_mark(mark, &|p| shifted(p, shift), 1.0, false))
        .collect();
    Page {
        name: page.name.clone(),
        size: paper,
        marks,
    }
}

/// Whether a page of `size` millimetres is no larger than the printable area of `paper` with
/// `margin` kept clear on each edge, in either orientation of the page.
#[must_use]
pub fn fits_within(size: [f64; 2], paper: [f64; 2], margin: f64) -> bool {
    let area = printable_area(oriented(size, paper), margin);
    size[0] <= area[0] + 1e-9 && size[1] <= area[1] + 1e-9
}

/// Where a page lands on its paper when it prints, in paper millimetres from the paper's
/// lower-left corner: the paper, the printable area the margin leaves, and the sheet itself. The
/// print preview draws from this, so it shows what the print job makes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// The paper's size, turned to the page's orientation.
    pub paper: [f64; 2],
    /// Where the printable area starts, and its size.
    pub printable_origin: [f64; 2],
    /// The printable area's size, in millimetres.
    pub printable: [f64; 2],
    /// Where the sheet's lower-left corner lands, and its size on the paper.
    pub sheet_origin: [f64; 2],
    /// The sheet's size on the paper, in millimetres.
    pub sheet: [f64; 2],
}

/// Where `page` lands on `paper` with `margin` kept clear. A fitted page (`fixed` is false) is
/// drawn as large as its printable area allows and centred in it, as [`fit_within`] does; a page
/// at a fixed scale keeps its size and is centred on the whole paper, as [`place_at_size`] does.
#[must_use]
pub fn placement(page: [f64; 2], paper: [f64; 2], margin: f64, fixed: bool) -> Placement {
    let paper = oriented(page, paper);
    let printable_origin = printable_origin(margin);
    let printable = printable_area(paper, margin);
    if fixed {
        let sheet_origin = [(paper[0] - page[0]) / 2.0, (paper[1] - page[1]) / 2.0];
        return Placement {
            paper,
            printable_origin,
            printable,
            sheet_origin,
            sheet: page,
        };
    }
    let k = fit_scale(page, printable);
    let sheet = [page[0] * k, page[1] * k];
    let sheet_origin = [
        printable_origin[0] + (printable[0] - sheet[0]) / 2.0,
        printable_origin[1] + (printable[1] - sheet[1]) / 2.0,
    ];
    Placement {
        paper,
        printable_origin,
        printable,
        sheet_origin,
        sheet,
    }
}

/// `p` moved by `by`.
fn shifted(p: [f64; 2], by: [f64; 2]) -> [f64; 2] {
    [p[0] + by[0], p[1] + by[1]]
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
        let wide = fit_page(&page([400.0, 200.0]), [200.0, 100.0], true);
        assert_eq!(wide.size, [200.0, 100.0]);
        // A tall page of 200 by 400 on a landscape paper of 200 by 100: the paper turns, half size.
        let tall = fit_page(&page([200.0, 400.0]), [200.0, 100.0], true);
        assert_eq!(tall.size, [100.0, 200.0], "the paper turns to the page");
        assert!((fit_scale([200.0, 400.0], [100.0, 200.0]) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn line_widths_scale_only_when_asked() {
        let scaled = fit_page(&page([200.0, 100.0]), [100.0, 50.0], true);
        let kept = fit_page(&page([200.0, 100.0]), [100.0, 50.0], false);
        let width = |p: &Page| match &p.marks[0] {
            Mark::Line { width, .. } => *width,
            _ => unreachable!(),
        };
        assert!((width(&scaled) - 0.25).abs() < 1e-9, "scaled to half");
        assert!((width(&kept) - 0.5).abs() < 1e-9, "kept as set");
    }

    #[test]
    fn text_scales_with_the_page_whichever_the_line_choice() {
        let kept = fit_page(&page([200.0, 100.0]), [100.0, 50.0], false);
        match &kept.marks[1] {
            Mark::Text { letters, .. } => assert!((letters - 2.0).abs() < 1e-9),
            _ => unreachable!(),
        }
    }
}
