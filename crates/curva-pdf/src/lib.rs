//! Drawings to PDF (spec `drawing-output.md`): each [`Page`] becomes a PDF page of its size, its
//! lines strokes at their print widths and its shapes fills, all as vectors, written with
//! `krilla`. Paper millimetres become PDF points (1/72 inch), and the page's upward Y becomes
//! PDF's downward one.

pub mod format;
mod svg;
pub use svg::write_svg;

use curva_document::drawing::{Colour, Mark, POINTS_PER_MM, Page, pdf_point};
use curva_document::formats::PageInfo;
use krilla::Data;
use krilla::Document;
use krilla::color::rgb;
use krilla::geom::{Path, PathBuilder, Point, Transform};
use krilla::interactive::destination::XyzDestination;
use krilla::interchange::outline::{Outline, OutlineNode};
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};

/// The width a hairline prints at, in points: the thinnest line printers draw reliably.
const HAIRLINE: f32 = 0.25;

/// Curva's own type, Inter: the font the invisible text is set in.
const INTER: &[u8] = include_bytes!("../../curva-app/fonts/Inter-Regular.ttf");

fn paint(colour: Colour) -> krilla::paint::Paint {
    let [r, g, b] = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    rgb::Color::new(r, g, b).into()
}

/// A path through points in millimetres on a page `height` millimetres tall.
fn path(contours: &[(&[[f64; 2]], bool)], height: f64) -> Option<Path> {
    let at = |p: [f64; 2]| {
        let [x, y] = pdf_point(p, height);
        (x, y)
    };
    let mut builder = PathBuilder::new();
    for (points, closed) in contours {
        let Some((&first, rest)) = points.split_first() else {
            continue;
        };
        let (x, y) = at(first);
        builder.move_to(x, y);
        if rest.is_empty() {
            // A dot: a line of no length, which round caps draw.
            builder.line_to(x, y);
        }
        for p in rest {
            let (x, y) = at(*p);
            builder.line_to(x, y);
        }
        if *closed {
            builder.close();
        }
    }
    builder.finish()
}

/// The marks of one page, drawn in order on its surface.
fn write_marks(surface: &mut Surface<'_>, marks: &[Mark], font: &Font, height: f64) {
    for mark in marks {
        match mark {
            Mark::Line {
                points,
                closed,
                colour,
                width,
                dashes,
                ..
            } => {
                let Some(line) = path(&[(points, *closed)], height) else {
                    continue;
                };
                let width = if *width > 0.0 {
                    (width * POINTS_PER_MM) as f32
                } else {
                    HAIRLINE
                };
                let dash = (!dashes.is_empty()).then(|| StrokeDash {
                    array: dashes
                        .iter()
                        .map(|d| (d.abs() * POINTS_PER_MM) as f32)
                        .collect(),
                    offset: 0.0,
                });
                surface.set_fill(None);
                surface.set_stroke(Some(Stroke {
                    paint: paint(*colour),
                    width,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    dash,
                    ..Stroke::default()
                }));
                surface.draw_path(&line);
            }
            Mark::Text {
                content,
                origin,
                direction,
                letters,
                ..
            } => write_text(
                surface, font, content, *origin, *direction, *letters, height,
            ),
            Mark::Fill {
                contours, colour, ..
            } => {
                let outlines: Vec<(&[[f64; 2]], bool)> =
                    contours.iter().map(|c| (c.as_slice(), true)).collect();
                let Some(shape) = path(&outlines, height) else {
                    continue;
                };
                surface.set_stroke(None);
                surface.set_fill(Some(Fill {
                    paint: paint(*colour),
                    opacity: NormalizedF32::ONE,
                    rule: FillRule::EvenOdd,
                }));
                surface.draw_path(&shape);
            }
        }
    }
}

/// Text in transparent letters over the outlines it has, so a reader can search and copy it and
/// the drawing looks as before. The letters sit where the outlines do: `direction` is their
/// along (page millimetres, y up) and `letters` the height of their capitals.
fn write_text(
    surface: &mut Surface<'_>,
    font: &Font,
    content: &str,
    origin: [f64; 2],
    direction: [f64; 2],
    letters: f64,
    page_height: f64,
) {
    let [cx, cy] = [direction[0] as f32, direction[1] as f32];
    let x = (origin[0] * POINTS_PER_MM) as f32;
    let y = ((page_height - origin[1]) * POINTS_PER_MM) as f32;
    // Page y runs down, so the text's along is (cx, -cy) and its up is (cy, cx).
    surface.push_transform(&Transform::from_row(cx, -cy, cy, cx, x, y));
    surface.set_stroke(None);
    surface.set_fill(Some(Fill {
        paint: paint([0.0; 3]),
        opacity: NormalizedF32::ZERO,
        rule: FillRule::EvenOdd,
    }));
    // In Inter the capitals are about 0.73 of the font size.
    let size = (letters * POINTS_PER_MM / 0.73) as f32;
    surface.draw_text(
        Point::from_xy(0.0, 0.0),
        font.clone(),
        size,
        content,
        false,
        TextDirection::LeftToRight,
    );
    surface.pop();
}

/// The PDF's properties: its title, author and subject, as far as they are set.
fn metadata(info: &PageInfo) -> Metadata {
    Metadata::new()
        .title(info.title.clone())
        .authors(if info.author.is_empty() {
            Vec::new()
        } else {
            vec![info.author.clone()]
        })
        .description(info.subject.clone())
}

/// The PDF of the pages, in order, with no properties set.
///
/// # Errors
///
/// When there are no pages, a page has no size, or the PDF cannot be written.
pub fn write_pdf(pages: &[Page]) -> Result<Vec<u8>, String> {
    write_pdf_with(pages, &PageInfo::default())
}

/// The PDF of the pages, in order, with the title, author and subject of `info`.
///
/// # Errors
///
/// When there are no pages, a page has no size, or the PDF cannot be written.
pub fn write_pdf_with(pages: &[Page], info: &PageInfo) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err("nothing to print".to_owned());
    }
    let mut document = Document::new();
    document.set_metadata(metadata(info));
    let font = Font::new(Data::from(INTER), 0).ok_or("the text font cannot be read")?;
    for page in pages {
        let [width, height] = page.size;
        let settings = PageSettings::from_wh(
            (width * POINTS_PER_MM) as f32,
            (height * POINTS_PER_MM) as f32,
        )
        .ok_or_else(|| format!("page {} has no size", page.name))?;
        let mut sheet = document.start_page_with(settings);
        let mut surface = sheet.surface();
        write_marks(&mut surface, &page.marks, &font, height);
        surface.finish();
        sheet.finish();
    }
    add_bookmarks(&mut document, pages);
    document.finish().map_err(|e| format!("{e:?}"))
}

/// One bookmark per sheet, to the top of its page, so a PDF reader lists the sheets.
fn add_bookmarks(document: &mut Document, pages: &[Page]) {
    let mut outline = Outline::new();
    for (index, page) in pages.iter().enumerate() {
        let top = (page.size[1] * POINTS_PER_MM) as f32;
        let name = if page.name.is_empty() {
            format!("Sheet {}", index + 1)
        } else {
            page.name.clone()
        };
        outline.push_child(OutlineNode::new(
            name,
            XyzDestination::new(index, Point::from_xy(0.0, top)),
        ));
    }
    document.set_outline(outline);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a4() -> Page {
        Page {
            name: "Sheet 1".to_owned(),
            size: [297.0, 210.0],
            marks: vec![
                Mark::Line {
                    points: vec![[10.0, 10.0], [110.0, 10.0]],
                    closed: false,
                    colour: [0.0; 3],
                    width: 0.5,
                    dashes: vec![2.0, 1.0],
                    source: None,
                },
                Mark::Fill {
                    contours: vec![
                        vec![[20.0, 20.0], [60.0, 20.0], [60.0, 60.0], [20.0, 60.0]],
                        vec![[30.0, 30.0], [50.0, 30.0], [50.0, 50.0], [30.0, 50.0]],
                    ],
                    colour: [1.0, 0.0, 0.0],
                    source: None,
                },
            ],
        }
    }

    #[test]
    fn pages_become_a_pdf_of_their_size() {
        let pdf = write_pdf(&[a4(), a4()]).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        let text = String::from_utf8_lossy(&pdf);
        // Two pages, A4 landscape in points.
        assert!(text.contains("/Count 2"), "not two pages");
        assert!(text.contains("841.8"), "not A4 wide");
    }

    /// The same page with every mark naming an object.
    fn with_sources(mut page: Page) -> Page {
        for (n, mark) in page.marks.iter_mut().enumerate() {
            match mark {
                Mark::Line { source, .. }
                | Mark::Fill { source, .. }
                | Mark::Text { source, .. } => *source = Some(n as u64 + 7),
            }
        }
        page
    }

    #[test]
    fn the_objects_marks_come_from_do_not_change_the_pdf() {
        assert_eq!(
            write_pdf(&[a4()]).unwrap(),
            write_pdf(&[with_sources(a4())]).unwrap()
        );
        assert_eq!(svg::write_svg(&a4()), svg::write_svg(&with_sources(a4())));
    }

    #[test]
    fn the_title_author_and_subject_are_set_in_the_pdf() {
        let info = PageInfo {
            title: "Harbour Plan".to_owned(),
            author: "Ana".to_owned(),
            subject: "Set A".to_owned(),
        };
        let plain = write_pdf(&[a4()]).unwrap();
        let titled = write_pdf_with(&[a4()], &info).unwrap();
        assert_ne!(plain, titled, "the properties were not written");
        assert!(String::from_utf8_lossy(&titled).contains("/Title"));
    }

    #[test]
    fn text_is_written_as_text_a_reader_can_search() {
        let mut page = a4();
        page.marks.push(Mark::Text {
            content: "Plan \u{e3} \u{e7} \u{e9} \u{fc}".to_owned(),
            origin: [20.0, 100.0],
            direction: [1.0, 0.0],
            letters: 3.0,
            source: None,
        });
        let pdf = write_pdf(&[page]).unwrap();
        // A font with a map from its glyphs to text is what makes the letters searchable.
        assert!(String::from_utf8_lossy(&pdf).contains("ToUnicode"));
    }

    #[test]
    fn each_sheet_has_a_bookmark() {
        let mut named = a4();
        named.name = "Plan".to_owned();
        let pdf = write_pdf(&[named, a4()]).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Outlines"), "no bookmarks");
    }

    #[test]
    fn no_pages_is_an_error() {
        assert!(write_pdf(&[]).is_err());
    }
}
