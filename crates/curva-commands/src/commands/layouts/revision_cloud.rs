//! `RevisionCloud`: a revision cloud on the open sheet, around a closed curve or a rectangle from
//! two corners, with its arc size in paper millimetres and a triangle tag holding its revision's
//! mark (spec `layouts.md` §4). It is Serpentine's, as Rhino has none.

use crate::commands::annotate::text::usual_height;
use crate::commands::organise::set_document_user_text::typed_text;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::sheet::{Revision, RevisionCloud as Cloud, tag_origin};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

/// The arc size asked for when none is typed, in paper millimetres.
const DEFAULT_ARC_MM: f64 = 5.0;

/// The option word that asks for a rectangle from two corners instead of a closed curve.
const RECTANGLE: &str = "Rectangle";

/// The running command: the outline, the revision and the arc size, as they are given.
#[derive(Default)]
pub struct RevisionCloud {
    outline: Option<Vec<Point>>,
    /// The first corner of a rectangle, once it is picked.
    corner: Option<Point>,
    mark: Option<String>,
    arc: Option<f64>,
}

/// The sheet's revision table rows, oldest first; none off a sheet.
fn revisions(doc: &Document) -> &[Revision] {
    match doc.space().and_then(|id| doc.layout(id)) {
        Some(layout) => &layout.revisions,
        None => &[],
    }
}

/// The mark of the sheet's latest revision, if it has one.
fn latest_mark(doc: &Document) -> Option<String> {
    revisions(doc).last().map(|r| r.mark.clone())
}

/// The corners of the rectangle with opposite corners `first` and `other`, in order.
fn rectangle(first: Point, other: Point) -> Vec<Point> {
    vec![
        first,
        [other[0], first[1], first[2]],
        other,
        [first[0], other[1], first[2]],
    ]
}

/// The points of a single closed curve picked on the sheet, with the closing point left out; `None`
/// for anything else.
fn closed_outline(doc: &Document, ids: &[u64]) -> Option<Vec<Point>> {
    let [id] = ids else {
        return None;
    };
    let object = doc.state().objects.iter().find(|o| o.id == *id)?;
    let Shape::Curve(curve) = &object.shape else {
        return None;
    };
    if !curve.is_closed().ok()? {
        return None;
    }
    let mut points = curve.sample().ok()?;
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    (points.len() >= 3).then_some(points)
}

/// The question for the arc size, with its default in paper millimetres.
fn arc_request() -> Request {
    Request {
        prompt: Message::with("prompt.revisioncloud.arc", vec![DEFAULT_ARC_MM.to_string()]),
        allow_empty: true,
        ..Request::new("prompt.revisioncloud.arc", Kind::Number)
    }
}

impl RevisionCloud {
    /// Asks for the revision mark, with the latest one as Enter's answer.
    fn ask_mark(doc: &Document) -> Step {
        let shown = latest_mark(doc).unwrap_or_default();
        Step::Ask(Request {
            prompt: Message::with("prompt.revisioncloud.mark", vec![shown]),
            allow_empty: true,
            ..Request::new("prompt.revisioncloud.mark", Kind::Path)
        })
    }

    /// The outline: a closed curve picked on the sheet, or a rectangle from two corners.
    fn outline_step(&mut self, doc: &Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request {
                options: vec![RECTANGLE],
                ..Request::new("prompt.revisioncloud.outline", Kind::Objects)
            }),
            Some(Answer::Objects(ids)) => match closed_outline(doc, &ids) {
                Some(outline) => {
                    self.outline = Some(outline);
                    Self::ask_mark(doc)
                }
                None => Step::Failed(Message::new("error.revisioncloud.outline")),
            },
            Some(Answer::Option(_)) => {
                Step::Ask(Request::new("prompt.revisioncloud.corner", Kind::Point))
            }
            Some(Answer::Point(at)) => self.corner_step(doc, at),
            Some(_) => unexpected(),
        }
    }

    /// A corner of the rectangle: the first is kept, and the second makes the outline.
    fn corner_step(&mut self, doc: &Document, at: Point) -> Step {
        let Some(first) = self.corner else {
            self.corner = Some(at);
            return Step::Ask(Request {
                from: Some(at),
                corner: true,
                ..Request::new("prompt.revisioncloud.opposite", Kind::Point)
            });
        };
        if (first[0] - at[0]).abs() < 1e-9 || (first[1] - at[1]).abs() < 1e-9 {
            return Step::Failed(Message::new("error.revisioncloud.outline"));
        }
        self.outline = Some(rectangle(first, at));
        Self::ask_mark(doc)
    }

    /// The revision: a mark of the sheet's revision table, or Enter for the latest one.
    fn mark_step(&mut self, doc: &Document, answer: Option<Answer>) -> Step {
        if answer.is_none() {
            return Self::ask_mark(doc);
        }
        let typed = typed_text(answer).trim().to_owned();
        let mark = if typed.is_empty() {
            latest_mark(doc).unwrap_or_default()
        } else {
            typed
        };
        if !revisions(doc).iter().any(|r| r.mark == mark) {
            return Step::Failed(Message::with("error.revisioncloud.no_revision", vec![mark]));
        }
        self.mark = Some(mark);
        Step::Ask(arc_request())
    }

    /// The arc size in paper millimetres, above 0.
    fn arc_step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let arc = match answer {
            None => return Step::Ask(arc_request()),
            Some(Answer::Empty) => DEFAULT_ARC_MM,
            Some(Answer::Number(arc)) => arc,
            Some(_) => return unexpected(),
        };
        if !arc.is_finite() || arc <= 0.0 {
            return Step::Failed(Message::new("error.revisioncloud.arc"));
        }
        self.arc = Some(arc);
        self.finish(doc)
    }

    /// Adds the cloud, with its tag beside it, to the open sheet.
    fn finish(&self, doc: &mut Document) -> Step {
        let (Some(outline), Some(mark), Some(arc)) =
            (self.outline.clone(), self.mark.clone(), self.arc)
        else {
            return unexpected();
        };
        let origin = tag_origin(&outline, arc, doc.state(), doc.space());
        let [x, y] = doc.work_plane();
        let tag = Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: mark.clone(),
            origin,
            x,
            y,
            height: usual_height(doc),
            font: None,
            align: TextAlign::Centre,
            style: doc.current_annotation_style(),
        };
        let cloud = Cloud {
            outline,
            arc,
            mark: mark.clone(),
            tag,
        };
        doc.add_annotation(Annotation::RevisionCloud(cloud));
        Step::Done(Some(Message::with("done.revisioncloud", vec![mark])))
    }
}

impl Command for RevisionCloud {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if doc.space().is_none() {
            return Step::Failed(Message::new("error.sheet_only"));
        }
        if self.outline.is_none() {
            return self.outline_step(doc, answer);
        }
        if self.mark.is_none() {
            return self.mark_step(doc, answer);
        }
        self.arc_step(doc, answer)
    }

    fn preview(&self, _doc: &Document, live: &Live) -> Vec<Curve> {
        let (Some(first), Some(at), None) = (self.corner, live.cursor, &self.outline) else {
            return Vec::new();
        };
        Curve::polyline(rectangle(first, at), true)
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::sheet::RevisionCloud as Cloud;
    use curva_document::{Document, Shape};

    fn clouds(doc: &Document) -> Vec<Cloud> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::RevisionCloud(c)) => Some(c.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_rectangle_gets_a_cloud_linked_to_the_revision_with_its_mark_in_the_tag() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["Revision", "A", "Issued for planning", "LV"]);
        run(&mut doc, &["Revision", "B", "Doors moved", "LV"]);
        run(
            &mut doc,
            &["RevisionCloud", "Rectangle", "10,10", "110,110", "A", "5"],
        );
        let found = clouds(&doc);
        assert_eq!(found.len(), 1, "one cloud on the sheet");
        assert_eq!(found[0].mark, "A");
        assert_eq!(found[0].arc, 5.0);
        assert_eq!(found[0].outline.len(), 4, "the rectangle's corners");
        let parts =
            curva_document::sheet::revision_cloud_parts(&found[0], doc.state(), doc.space());
        assert_eq!(parts.texts.len(), 1, "the tag holds the mark");
        assert_eq!(parts.texts[0].content, "A");
    }

    #[test]
    fn enter_takes_the_latest_revision_and_the_default_arc_size() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["Revision", "A", "Issued", "LV"]);
        run(&mut doc, &["Revision", "B", "Moved", "LV"]);
        run(
            &mut doc,
            &["RevisionCloud", "Rectangle", "0,0", "50,40", "", ""],
        );
        let found = clouds(&doc);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].mark, "B");
        assert_eq!(found[0].arc, 5.0);
    }

    #[test]
    fn a_revision_the_sheet_does_not_have_is_refused() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["Revision", "A", "Issued", "LV"]);
        run(
            &mut doc,
            &["RevisionCloud", "Rectangle", "10,10", "110,110", "C", "5"],
        );
        assert!(clouds(&doc).is_empty(), "no cloud for a revision C");
    }

    #[test]
    fn an_arc_size_must_be_above_zero() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["Revision", "A", "Issued", "LV"]);
        run(
            &mut doc,
            &["RevisionCloud", "Rectangle", "10,10", "110,110", "", "0"],
        );
        assert!(clouds(&doc).is_empty(), "a zero arc size is refused");
    }

    #[test]
    fn the_rectangle_is_previewed_from_its_first_corner_to_the_pointer() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "RevisionCloud");
        processor.submit(&mut doc, "Rectangle");
        processor.submit(&mut doc, "10,10");
        let shown = processor.preview(&doc, Some([110.0, 60.0, 0.0]), "");
        assert!(
            !shown.is_empty(),
            "the rectangle shows before its second corner"
        );
    }
}
