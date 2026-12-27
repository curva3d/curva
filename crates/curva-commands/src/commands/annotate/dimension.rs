//! Linear dimensions, as in Rhino 8 (spec `annotation.md` §3; `rhino-reference.md`): `Dim`
//! (horizontal or vertical), `DimAligned` and `DimRotated`. Two points, then a third where the
//! dimension line goes; the finished dimension previews while it is placed. `Dim` then goes on
//! until Enter: `Continue` starts the next dimension where the last one ended, and `Undo` takes
//! the last dimension off (not yet checked against Rhino 8's help page).
//! `Baseline`, `AnnotationStyle` and `Object` are not built.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_document::annotation::{Annotation, Dimension, DimensionKind};
use curva_kernel::{Curve, Point};

const HORIZONTAL: &str = "Horizontal";
const VERTICAL: &str = "Vertical";
const CONTINUE: &str = "Continue";
const UNDO: &str = "Undo";

/// Which linear dimension the command makes.
#[derive(Clone, Copy, PartialEq)]
enum Making {
    /// `Dim`: horizontal or vertical, by where the line goes unless forced.
    Linear(Option<DimensionKind>),
    /// `DimAligned`.
    Aligned,
    /// `DimRotated`, once its angle is known.
    Rotated(Option<f64>),
}

/// The running command.
pub struct LinearDimension {
    making: Making,
    first: Option<Point>,
    second: Option<Point>,
    /// Where the measured points are tied, if they snapped to objects.
    ties: [Option<curva_document::tie::Tie>; 2],
    /// Each dimension made in this run, with its id and its two measured points, for `Undo`.
    made: Vec<(u64, Point, Point)>,
    /// Whether the next dimension starts where the last one ended (`Continue`, then on).
    chain: bool,
}

impl LinearDimension {
    fn new(making: Making) -> Self {
        Self {
            making,
            first: None,
            second: None,
            ties: [None; 2],
            made: Vec::new(),
            chain: false,
        }
    }

    /// Whether the command goes on after a dimension: `Dim` does, until Enter (`DimAligned` and
    /// `DimRotated` end after one).
    fn repeats(&self) -> bool {
        matches!(self.making, Making::Linear(_))
    }

    /// Where `Continue` starts the next dimension: the end of the last one made.
    fn last_end(&self) -> Option<Point> {
        self.made.last().map(|made| made.2)
    }

    /// The dimension to the points known so far, with its line through `line`.
    fn dimension(&self, doc: &Document, line: Point) -> Option<Dimension> {
        let (first, second) = (self.first?, self.second?);
        let [x, y] = doc.work_plane();
        let kind = match self.making {
            Making::Linear(Some(kind)) => kind,
            Making::Linear(None) => {
                // Moving away up or down from the points measures across; left or right, up.
                let middle: Point = std::array::from_fn(|i| (first[i] + second[i]) / 2.0);
                let off: Point = std::array::from_fn(|i| line[i] - middle[i]);
                let along = |axis: Point| (0..3).map(|i| off[i] * axis[i]).sum::<f64>().abs();
                if along(y) >= along(x) {
                    DimensionKind::Horizontal
                } else {
                    DimensionKind::Vertical
                }
            }
            Making::Aligned => DimensionKind::Aligned,
            Making::Rotated(angle) => DimensionKind::Rotated(angle?),
        };
        Some(Dimension {
            kind,
            first,
            second,
            line,
            x,
            y,
            style: doc.current_annotation_style(),
            text: None,
        })
    }

    fn ask(&self) -> Step {
        let (key, kind) = match (self.making, self.first, self.second) {
            (Making::Rotated(None), ..) => ("prompt.dim.angle", Kind::Number),
            (_, None, _) => ("prompt.dim.first", Kind::Point),
            (_, Some(_), None) => ("prompt.dim.second", Kind::Point),
            _ => ("prompt.dim.line", Kind::Point),
        };
        let mut options = match self.making {
            Making::Linear(_) => vec![HORIZONTAL, VERTICAL],
            _ => Vec::new(),
        };
        if self.repeats() {
            if self.first.is_none() && self.last_end().is_some() {
                options.push(CONTINUE);
            }
            if !self.made.is_empty() {
                options.push(UNDO);
            }
        }
        Step::Ask(Request {
            options,
            from: self.second.or(self.first),
            preview: self.first.into_iter().chain(self.second).collect(),
            ..Request::new(key, kind)
        })
    }
}

impl Command for LinearDimension {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(),
            Some(Answer::Option(HORIZONTAL)) => {
                self.making = Making::Linear(Some(DimensionKind::Horizontal));
                self.ask()
            }
            Some(Answer::Option(VERTICAL)) => {
                self.making = Making::Linear(Some(DimensionKind::Vertical));
                self.ask()
            }
            Some(Answer::Option(CONTINUE)) if self.first.is_none() && self.last_end().is_some() => {
                self.first = self.last_end();
                self.second = None;
                self.chain = true;
                self.ties = [None; 2];
                self.ask()
            }
            Some(Answer::Option(UNDO)) if self.repeats() && !self.made.is_empty() => {
                if let Some((id, first, _)) = self.made.pop() {
                    doc.remove(&[id]);
                    // The removed dimension's start is asked again, as Rhino's Undo does.
                    self.first = Some(first);
                    self.second = None;
                    self.chain = !self.made.is_empty();
                    self.ties = [None; 2];
                }
                self.ask()
            }
            Some(Answer::Empty) if self.second.is_none() && self.repeats() => {
                Step::Done(None)
            }
            Some(Answer::Number(degrees)) if self.making == Making::Rotated(None) => {
                self.making = Making::Rotated(Some(degrees.to_radians()));
                self.ask()
            }
            Some(Answer::Point(p)) if self.first.is_none() => {
                self.first = Some(p);
                self.ties[0] = doc.pick_tie_at(p);
                self.ask()
            }
            Some(Answer::Point(p)) if self.second.is_none() => {
                self.second = Some(p);
                self.ties[1] = doc.pick_tie_at(p);
                self.ask()
            }
            Some(Answer::Point(line)) => {
                let Some(dimension) = self.dimension(doc, line) else {
                    return unexpected();
                };
                if dimension.value() < 1e-9 {
                    return Step::Failed(Message::new("error.dim_zero"));
                }
                let shown = doc.length_text(dimension.value());
                let (Some(first), Some(second)) = (self.first, self.second) else {
                    return unexpected();
                };
                let id = doc.add_annotation(Annotation::Dimension(dimension));
                doc.set_ties(id, self.ties.to_vec());
                if !self.repeats() {
                    return Step::Done(Some(Message::with("done.dim", vec![shown])));
                }
                // The next dimension starts where this one ended while `Continue` is on, and
                // otherwise at a new first point.
                self.made.push((id, first, second));
                self.first = if self.chain { Some(second) } else { None };
                self.second = None;
                self.ties = [if self.chain { self.ties[1] } else { None }, None];
                self.ask()
            }
            Some(_) => unexpected(),
        }
    }

    /// The finished dimension, while its line is placed.
    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let Some(dimension) = live.cursor.and_then(|at| self.dimension(doc, at)) else {
            return Vec::new();
        };
        curva_document::shape::annotation_drawing(
            &Annotation::Dimension(dimension),
            doc.state(),
            doc.space(),
        )
        .lines
    }
}

/// `Dim`.
pub struct Dim(LinearDimension);

impl Default for Dim {
    fn default() -> Self {
        Self(LinearDimension::new(Making::Linear(None)))
    }
}

/// `DimAligned`.
pub struct DimAligned(LinearDimension);

impl Default for DimAligned {
    fn default() -> Self {
        Self(LinearDimension::new(Making::Aligned))
    }
}

/// `DimRotated`.
pub struct DimRotated(LinearDimension);

impl Default for DimRotated {
    fn default() -> Self {
        Self(LinearDimension::new(Making::Rotated(None)))
    }
}

macro_rules! forward {
    ($kind:ty) => {
        impl Command for $kind {
            fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
                self.0.step(doc, answer)
            }
            fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
                self.0.preview(doc, live)
            }
        }
    };
}
forward!(Dim);
forward!(DimAligned);
forward!(DimRotated);

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::{Annotation, DimensionKind};
    use curva_document::{Document, Shape};

    fn only_dimension(doc: &Document) -> curva_document::annotation::Dimension {
        match &doc.state().objects[0].shape {
            Shape::Annotation(Annotation::Dimension(d)) => d.clone(),
            _ => panic!("not a dimension"),
        }
    }

    #[test]
    fn dim_is_horizontal_or_vertical_by_where_its_line_goes() {
        let mut doc = Document::default();
        run(&mut doc, &["Dim", "0,0", "30,40", "15,60"]);
        let d = only_dimension(&doc);
        assert_eq!(d.kind, DimensionKind::Horizontal);
        assert!((d.value() - 30.0).abs() < 1e-9);
        let mut doc = Document::default();
        run(&mut doc, &["Dim", "0,0", "30,40", "60,20"]);
        let d = only_dimension(&doc);
        assert_eq!(d.kind, DimensionKind::Vertical);
        assert!((d.value() - 40.0).abs() < 1e-9);
        let mut doc = Document::default();
        run(&mut doc, &["Dim", "Vertical", "0,0", "30,40", "15,60"]);
        assert_eq!(only_dimension(&doc).kind, DimensionKind::Vertical);
    }

    #[test]
    fn aligned_and_rotated_dimensions_measure_along_their_direction() {
        let mut doc = Document::default();
        run(&mut doc, &["DimAligned", "0,0", "30,40", "0,40"]);
        assert!((only_dimension(&doc).value() - 50.0).abs() < 1e-9);
        let mut doc = Document::default();
        run(&mut doc, &["DimRotated", "90", "0,0", "30,40", "50,20"]);
        assert!((only_dimension(&doc).value() - 40.0).abs() < 1e-9);
    }

    #[test]
    fn a_dimension_draws_its_lines_arrows_and_value() {
        let mut doc = Document::default();
        run(&mut doc, &["Dim", "0,0", "100,0", "50,20"]);
        let Shape::Annotation(annotation) = &doc.state().objects[0].shape else {
            panic!("not annotation");
        };
        let drawing = curva_document::shape::annotation_drawing(annotation, doc.state(), None);
        // Two extension lines, the dimension line, two arrowheads, and the letters of "100.00".
        assert!(drawing.lines.len() > 5);
        assert!(drawing.fills.len() >= 2 + 5);
    }

    fn dimensions(doc: &Document) -> Vec<curva_document::annotation::Dimension> {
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
    fn continue_starts_each_dimension_where_the_last_ended_until_enter() {
        let mut doc = Document::default();
        // The first dimension runs 0 to 30; Continue starts the next at 30 and runs it to 60.
        run(&mut doc, &["Dim", "0,0", "30,0", "15,10", "Continue", "60,0", "45,10", ""]);
        let all = dimensions(&doc);
        assert_eq!(all.len(), 2);
        assert!((all[1].first[0] - 30.0).abs() < 1e-9);
        assert!((all[1].value() - 30.0).abs() < 1e-9);
    }

    #[test]
    fn undo_takes_the_last_dimension_off_and_asks_its_start_again() {
        let mut doc = Document::default();
        run(&mut doc, &["Dim", "0,0", "30,0", "15,10", "Continue", "60,0", "45,10", "Undo", ""]);
        assert_eq!(dimensions(&doc).len(), 1);
    }

    #[test]
    fn a_dimension_keeps_the_ties_of_points_that_snapped_to_an_object_and_follows_it() {
        use curva_document::tie::{Place, Tie};
        let mut doc = Document::default();
        let line = doc.add(curva_kernel::Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [100.0, 0.0, 0.0],
        });
        // The first point snapped to the line's start; the second is typed.
        doc.set_pick_tie(Some(Tie {
            object: line,
            part: None,
            place: Place::Corner(0),
            at: [0.0, 0.0, 0.0],
        }));
        run(&mut doc, &["Dim", "0,0", "100,0", "50,20"]);
        doc.set_pick_tie(None);
        let dimension = doc.state().objects[1].id;
        let ties = doc.ties_of(dimension);
        assert_eq!(ties.len(), 2);
        assert!(ties[0].is_some_and(|t| t.object == line));
        assert!(ties[1].is_none());
        doc.translate(&[line], [-20.0, 0.0, 0.0]);
        doc.refresh_history();
        let Shape::Annotation(Annotation::Dimension(d)) = &doc.state().objects[1].shape else {
            panic!("not a dimension");
        };
        assert!((d.value() - 120.0).abs() < 1e-9);
    }
}
