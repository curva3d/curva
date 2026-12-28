//! Linear dimensions, as in Rhino 8 (spec `annotation.md` §3; `rhino-reference.md`): `Dim`
//! (horizontal or vertical), `DimAligned` and `DimRotated`. Two points, then a third where the
//! dimension line goes; the finished dimension previews while it is placed.
//!
//! `Dim` ends after one dimension. `Continue` and `Baseline` are Yes/No options, remembered in the
//! session, and only one is on at a time. With `Continue` on, each next dimension starts at the end
//! of the last, on the same line of measure, until Enter; `Undo` takes the last one off. With
//! `Baseline` on, each next dimension starts at the first point, and its line is further out than
//! the last by the style's spacing: twice the text height plus twice the text gap, times the drawing
//! scale, as the text is scaled. Both are from the chain description, not yet checked against
//! Rhino 8's help page. `AnnotationStyle` and `Object` are not built.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_document::annotation::{Annotation, Dimension, DimensionKind};
use curva_kernel::{Curve, Point};

const HORIZONTAL: &str = "Horizontal";
const VERTICAL: &str = "Vertical";
const CONTINUE: &str = "Continue";
const BASELINE: &str = "Baseline";
const UNDO: &str = "Undo";
/// Remembered in the session: `Continue` and `Baseline`, each 1 when on, 0 when off.
const CONTINUE_KEY: &str = "dim.continue";
const BASELINE_KEY: &str = "dim.baseline";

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

/// How `Dim` goes on after a dimension.
#[derive(Clone, Copy, PartialEq)]
enum Chain {
    /// One dimension, then the command ends.
    Single,
    /// Each dimension starts where the last ended.
    Continue,
    /// Each dimension starts at the first point, further out than the last.
    Baseline,
}

/// A dimension placed in this run, kept for `Undo` and for the baseline's lines.
#[derive(Clone, Copy)]
struct Placed {
    id: u64,
    first: Point,
    second: Point,
    line: Point,
    /// The direction the line is offset in, from the measured points: across for a horizontal
    /// dimension, up for a vertical one.
    axis: Point,
    /// The ties of its two measured points, as they were when it was placed.
    ties: [Option<curva_document::tie::Tie>; 2],
}

/// The running command.
pub struct LinearDimension {
    making: Making,
    first: Option<Point>,
    second: Option<Point>,
    /// Where the measured points are tied, if they snapped to objects.
    ties: [Option<curva_document::tie::Tie>; 2],
    /// Each dimension placed in this run.
    made: Vec<Placed>,
}

impl LinearDimension {
    fn new(making: Making) -> Self {
        Self {
            making,
            first: None,
            second: None,
            ties: [None; 2],
            made: Vec::new(),
        }
    }

    fn linear(&self) -> bool {
        matches!(self.making, Making::Linear(_))
    }

    /// How the command goes on after a dimension: by the remembered `Continue` or `Baseline`.
    fn chain(&self, doc: &Document) -> Chain {
        if !self.linear() {
            return Chain::Single;
        }
        let on = |key: &str| doc.remembered(key).is_some_and(|value| value != 0.0);
        if on(CONTINUE_KEY) {
            Chain::Continue
        } else if on(BASELINE_KEY) {
            Chain::Baseline
        } else {
            Chain::Single
        }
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
            text_offset: None,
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
            Making::Linear(_) => vec![HORIZONTAL, VERTICAL, CONTINUE, BASELINE],
            _ => Vec::new(),
        };
        if self.linear() && !self.made.is_empty() {
            options.push(UNDO);
        }
        Step::Ask(Request {
            options,
            from: self.second.or(self.first),
            preview: self.first.into_iter().chain(self.second).collect(),
            ..Request::new(key, kind)
        })
    }

    /// Flips `Continue` or `Baseline`, as typed, and turns the other one off when this one goes on.
    fn toggle(doc: &mut Document, word: &str) {
        let (mine, other) = if word == CONTINUE {
            (CONTINUE_KEY, BASELINE_KEY)
        } else {
            (BASELINE_KEY, CONTINUE_KEY)
        };
        let on = doc.remembered(mine).is_some_and(|value| value != 0.0);
        doc.remember(mine, if on { 0.0 } else { 1.0 });
        if !on {
            doc.remember(other, 0.0);
        }
    }

    /// Places the dimension through `line`, then asks on as the chain says.
    fn place(&mut self, doc: &mut Document, line: Point) -> Step {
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
        let kind = dimension.kind;
        let axis = if kind == DimensionKind::Horizontal {
            dimension.y
        } else {
            dimension.x
        };
        let chain = self.chain(doc);
        let id = doc.add_annotation(Annotation::Dimension(dimension));
        doc.set_ties(id, self.ties.to_vec());
        if chain == Chain::Single {
            return Step::Done(Some(Message::with("done.dim", vec![shown])));
        }
        // The first baseline dimension sets the kind for the rest of the run, so their lines keep it.
        if chain == Chain::Baseline && self.made.is_empty() {
            self.making = Making::Linear(Some(kind));
        }
        self.made.push(Placed {
            id,
            first,
            second,
            line,
            axis,
            ties: self.ties,
        });
        self.second = None;
        // A point picked on an object keeps its tie, so the chain follows the object when it moves.
        match chain {
            Chain::Continue => {
                self.first = Some(second);
                self.ties = [self.ties[1], None];
            }
            _ => {
                self.first = self.made.first().map(|placed| placed.first);
                self.ties = [self.made.first().and_then(|placed| placed.ties[0]), None];
            }
        }
        self.ask()
    }

    /// The line of the next baseline dimension: the first one's line, moved out by the spacing
    /// for each dimension already placed, on the side the first line was on.
    #[allow(clippy::cast_precision_loss)]
    fn baseline_line(&self, doc: &Document) -> Option<Point> {
        let placed = self.made.first()?;
        let middle: Point = std::array::from_fn(|i| (placed.first[i] + placed.second[i]) / 2.0);
        let off: f64 = (0..3)
            .map(|i| (placed.line[i] - middle[i]) * placed.axis[i])
            .sum();
        let side = if off < 0.0 { -1.0 } else { 1.0 };
        let shift = side * self.made.len() as f64 * baseline_spacing(doc);
        Some(std::array::from_fn(|i| {
            placed.line[i] + placed.axis[i] * shift
        }))
    }
}

/// The spacing between baseline dimension lines: twice the text height and twice the text gap,
/// times the drawing scale, as the text itself is scaled.
fn baseline_spacing(doc: &Document) -> f64 {
    let style = doc.annotation_style(doc.current_annotation_style());
    let paper = doc
        .space()
        .and_then(|space| doc.state().layouts.iter().find(|l| l.id == space))
        .map(|l| l.unit);
    (2.0 * style.text_height + 2.0 * style.text_gap()) * style.scale_to(doc.state().unit, paper)
}

impl Command for LinearDimension {
    fn tags_view(&self) -> bool {
        true
    }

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
            Some(Answer::Option(word @ (CONTINUE | BASELINE))) if self.linear() => {
                Self::toggle(doc, word);
                self.ask()
            }
            Some(Answer::Option(UNDO)) if self.linear() && !self.made.is_empty() => {
                if let Some(placed) = self.made.pop() {
                    doc.remove(&[placed.id]);
                    // The removed dimension's start is asked again, as Rhino's Undo does.
                    self.first = Some(placed.first);
                    self.second = None;
                    self.ties = [placed.ties[0], None];
                }
                self.ask()
            }
            Some(Answer::Empty) if self.second.is_none() && self.linear() => Step::Done(None),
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
                // A baseline dimension after the first has its line worked out, not picked.
                if self.chain(doc) == Chain::Baseline && !self.made.is_empty() {
                    return match self.baseline_line(doc) {
                        Some(line) => self.place(doc, line),
                        None => unexpected(),
                    };
                }
                self.ask()
            }
            Some(Answer::Point(line)) => self.place(doc, line),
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
            fn tags_view(&self) -> bool {
                self.0.tags_view()
            }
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
    use curva_document::annotation::{Annotation, Dimension, DimensionKind};
    use curva_document::{Document, Shape};

    fn only_dimension(doc: &Document) -> Dimension {
        match &doc.state().objects[0].shape {
            Shape::Annotation(Annotation::Dimension(d)) => d.clone(),
            _ => panic!("not a dimension"),
        }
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

    #[test]
    fn a_plain_dim_ends_after_one_dimension() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["Dim", "0,0", "30,0", "15,10"]);
        assert_eq!(dimensions(&doc).len(), 1);
        assert!(!processor.is_running());
    }

    #[test]
    fn continue_starts_each_dimension_where_the_last_ended_until_enter() {
        let mut doc = Document::default();
        // Continue is remembered: the first dimension runs 0 to 30, the next 30 to 60.
        run(
            &mut doc,
            &[
                "Dim", "Continue", "0,0", "30,0", "15,10", "60,0", "45,10", "",
            ],
        );
        let all = dimensions(&doc);
        assert_eq!(all.len(), 2);
        assert!((all[1].first[0] - 30.0).abs() < 1e-9);
        assert!((all[1].value() - 30.0).abs() < 1e-9);
    }

    #[test]
    fn undo_takes_the_last_dimension_off_and_asks_its_start_again() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "Dim", "Continue", "0,0", "30,0", "15,10", "60,0", "45,10", "Undo", "",
            ],
        );
        assert_eq!(dimensions(&doc).len(), 1);
    }

    #[test]
    fn baseline_starts_each_dimension_at_the_first_point_and_further_out() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["Dim", "Baseline", "0,0", "30,0", "15,10", "60,0", ""],
        );
        let all = dimensions(&doc);
        assert_eq!(all.len(), 2);
        assert!(all[1].first[0].abs() < 1e-9);
        assert!((all[1].value() - 60.0).abs() < 1e-9);
        // Each line is further out than the last, by the spacing (greater than nothing).
        assert!(all[1].line[1] > all[0].line[1]);
    }

    #[test]
    fn baseline_turns_continue_off() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["Dim", "Continue", "Baseline", "0,0", "30,0", "15,10"],
        );
        assert_eq!(dimensions(&doc).len(), 1);
    }

    #[test]
    fn a_baseline_chain_keeps_the_tie_of_its_first_point() {
        use curva_document::tie::{Place, Tie};
        let mut doc = Document::default();
        let line = doc.add(curva_kernel::Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [100.0, 0.0, 0.0],
        });
        doc.set_pick_tie(Some(Tie {
            object: line,
            part: None,
            place: Place::Corner(0),
            at: [0.0, 0.0, 0.0],
        }));
        run(
            &mut doc,
            &["Dim", "Baseline", "0,0", "30,0", "15,10", "60,0", ""],
        );
        doc.set_pick_tie(None);
        let ids: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Annotation(Annotation::Dimension(_))))
            .map(|o| o.id)
            .collect();
        assert_eq!(ids.len(), 2);
        assert!(doc.ties_of(ids[1])[0].is_some_and(|t| t.object == line));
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
