//! `Guide`, a labelled reference line (spec `visualarq-documentation.md` §2). Two clicks make a
//! line on the layer Guides, and its label is kept with it as user text under
//! `.curva.va.guide.label`. Labels count on from the last guide in the model: 1, 2, 3, or A, B, C.
//! Each guide also keeps its bottom and top elevation (`.curva.va.guide.bottom` and `.top`), which
//! start 1 m below the lowest level and 4 m above the highest.
//! Several guides can be drawn in one run; Enter ends it. `Grid` makes evenly spaced rows and
//! columns between two corners, numbered on one label and lettered on another (LabelU for the
//! columns, LabelV for the rows). `FromCurves` makes a guide from each picked flat curve, keeping its
//! shape, and says how many it left out.

use crate::commands::annotate::guide_grid::label_after;
use crate::commands::unexpected;
use crate::recipe::OptionDef;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

const LABEL: &str = "Label";
const GRID: &str = "Grid";
const CURVES: &str = "FromCurves";
const LABEL_U: &str = "LabelU";
const LABEL_V: &str = "LabelV";
/// Whether a grid's letters skip I and O. On by default, so a grid never shows a label easily
/// taken for a figure; VisualARQ does not skip them, which is why this is a choice.
const SKIP_IO: &str = "SkipIO";
const GUIDES: &str = "Guides";
pub(crate) use curva_document::guides::{BOTTOM_KEY, LABEL_KEY, TOP_KEY};
use curva_document::guides::{
    LABEL_SHAPE_KEY, LABEL_SHAPES, TEXT_DIRECTION_KEY, TEXT_DIRECTIONS, TEXT_PLACE_KEY, TEXT_PLACES,
};
/// The options that set a guide's text direction, text place and label shape; each cycles.
const TEXT_DIRECTION: &str = "TextDirection";
const TEXT_PLACE: &str = "TextPlace";
const LABEL_SHAPE: &str = "LabelShape";
/// How far below the lowest level and above the highest a new guide starts, in millimetres.
const BELOW_LOWEST: f64 = 1000.0;
const ABOVE_HIGHEST: f64 = 4000.0;
/// The most rows or columns a grid makes.
const GRID_MAX: u64 = 100;
/// How far a curve may lie off one plane and still be a flat guide, in millimetres.
const FLAT: f64 = 1e-3;

/// The options Guide is offered by, on the command line and in Properties.
pub(super) static OPTIONS: &[OptionDef] = &[
    OptionDef::name(LABEL, "1"),
    OptionDef::act(GRID),
    OptionDef::act(CURVES),
    OptionDef::name(LABEL_U, "1"),
    OptionDef::name(LABEL_V, "1"),
    OptionDef::act(TEXT_DIRECTION),
    OptionDef::act(TEXT_PLACE),
    OptionDef::act(LABEL_SHAPE),
];

/// The label after `prev`: a number counts up, a letter counts on, and anything else is kept.
fn next_label(prev: &str) -> String {
    if let Ok(n) = prev.parse::<u64>() {
        return (n + 1).to_string();
    }
    let mut chars = prev.chars();
    match (chars.next(), chars.next()) {
        (Some(c @ 'A'..='Y'), None) | (Some(c @ 'a'..='y'), None) => {
            char::from(c as u8 + 1).to_string()
        }
        _ => prev.to_owned(),
    }
}

/// The label of the last guide in the model, if there is one.
fn last_label(doc: &Document) -> Option<String> {
    doc.state()
        .objects
        .iter()
        .rev()
        .find_map(|object| object.user_text.get(LABEL_KEY).cloned())
}

/// Which way a grid's labels run: the columns, or the rows.
#[derive(Default, Clone, Copy)]
enum Axis {
    #[default]
    Columns,
    Rows,
}

/// Where the command is waiting for its next answer.
#[derive(Default, Clone, Copy)]
enum Stage {
    #[default]
    Ready,
    /// A guide's first point is placed; its second is asked for.
    Start(Point),
    /// The label is being typed.
    Typing,
    GridStart,
    GridEnd(Point),
    /// Rows and columns are typed, or LabelU or LabelV is chosen first.
    GridCounts(Point, Point),
    /// The first label of the columns or the rows is being typed.
    GridLabel(Axis, Point, Point),
    /// Curves are picked one at a time; Enter ends.
    Curves,
}

/// The running command.
#[derive(Default)]
pub struct Guide {
    stage: Stage,
    /// The label the next guide takes; set on first use from the model's last guide.
    label: Option<String>,
    /// The first label of the grid's columns and of its rows, if they were typed.
    grid_u: Option<String>,
    grid_v: Option<String>,
    /// How many guides this run has made.
    added: usize,
    /// How many picked curves were left out for not being flat.
    skipped: usize,
    /// Whether a grid's letters skip I and O; `None` means on, the default.
    skip_io: Option<bool>,
    /// Indices into the text direction, text place and label shape choices, for the next guide.
    text_direction: usize,
    text_place: usize,
    label_shape: usize,
}

/// The layer guides go on, made the first time one is needed.
fn guides_layer(doc: &mut Document) -> u64 {
    match doc.state().layer_named(GUIDES) {
        Some(id) => id,
        None => doc.add_layer(GUIDES.to_owned()),
    }
}

/// The bottom and top elevation a new guide starts with, in document units: 1 m below the lowest
/// level and 4 m above the highest, as the help gives. Without levels, from 0 m to 4 m.
fn elevations(doc: &Document) -> (f64, f64) {
    let per_unit = doc.state().unit.millimetres();
    let levels = doc.state().levels.list();
    let lowest = levels.iter().map(|l| l.elevation).reduce(f64::min).unwrap_or(0.0);
    let highest = levels.iter().map(|l| l.elevation).reduce(f64::max).unwrap_or(0.0);
    (
        lowest - BELOW_LOWEST / per_unit,
        highest + ABOVE_HIGHEST / per_unit,
    )
}

/// The curve an object is, if it is one.
fn curve_of(doc: &Document, id: u64) -> Option<Curve> {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| match &o.shape {
            Shape::Curve(curve) => Some(curve.clone()),
            _ => None,
        })
}

/// The position of the `k`th of `n` lines spread evenly from `a` to `b`, both ends included.
fn spread(a: f64, b: f64, k: u64, n: u64) -> f64 {
    if n == 1 {
        (a + b) / 2.0
    } else {
        a + (b - a) * k as f64 / (n - 1) as f64
    }
}

/// Rows and columns typed as two whole numbers, `rows columns` or `rows,columns`.
fn counts(words: &str) -> Option<(u64, u64)> {
    let mut parts = words
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty());
    let rows: u64 = parts.next()?.parse().ok()?;
    let columns: u64 = parts.next()?.parse().ok()?;
    let fits = |n: u64| (1..=GRID_MAX).contains(&n);
    (parts.next().is_none() && fits(rows) && fits(columns)).then_some((rows, columns))
}

impl Guide {
    /// The label the next guide takes, from the model's last guide the first time.
    fn label(&mut self, doc: &Document) -> String {
        self.label
            .get_or_insert_with(|| {
                last_label(doc).map_or_else(|| "1".to_owned(), |l| next_label(&l))
            })
            .clone()
    }

    /// Adds `curve` as a guide on the Guides layer, with `label`.
    fn put_as(&mut self, doc: &mut Document, curve: Curve, label: &str) {
        let layer = guides_layer(doc);
        let id = doc.add_shape_on(Shape::Curve(curve), Some(layer));
        doc.set_user_text(&[id], LABEL_KEY, label);
        doc.set_user_text(&[id], TEXT_DIRECTION_KEY, TEXT_DIRECTIONS[self.text_direction]);
        doc.set_user_text(&[id], TEXT_PLACE_KEY, TEXT_PLACES[self.text_place]);
        doc.set_user_text(&[id], LABEL_SHAPE_KEY, LABEL_SHAPES[self.label_shape]);
        let (bottom, top) = elevations(doc);
        doc.set_user_text(&[id], BOTTOM_KEY, &bottom.to_string());
        doc.set_user_text(&[id], TOP_KEY, &top.to_string());
        self.added += 1;
    }

    /// Adds `curve` as a guide with the next label, and counts the label on.
    fn put(&mut self, doc: &mut Document, curve: Curve) {
        let label = self.label(doc);
        self.put_as(doc, curve, &label);
        self.label = Some(next_label(&label));
    }

    /// The rows, then the columns, of a grid between two corners. Each runs its own labels on from
    /// its first, LabelV for the rows and LabelU for the columns, and both start at the next label
    /// if they were not typed.
    fn grid(&mut self, doc: &mut Document, a: Point, b: Point, (rows, columns): (u64, u64)) {
        let base = self.label(doc);
        let skip = self.skip_io.unwrap_or(true);
        let first_v = self.grid_v.take().unwrap_or_else(|| base.clone());
        for k in 0..rows {
            let y = spread(a[1], b[1], k, rows);
            if let Ok(line) = Curve::line([a[0], y, a[2]], [b[0], y, a[2]]) {
                let label =
                    label_after(&first_v, k as usize, skip).unwrap_or_else(|| first_v.clone());
                self.put_as(doc, line, &label);
            }
        }
        let first_u = self.grid_u.take().unwrap_or(base);
        for k in 0..columns {
            let x = spread(a[0], b[0], k, columns);
            if let Ok(line) = Curve::line([x, a[1], a[2]], [x, b[1], a[2]]) {
                let label =
                    label_after(&first_u, k as usize, skip).unwrap_or_else(|| first_u.clone());
                self.put_as(doc, line, &label);
            }
        }
    }

    /// Puts the lines of a grid made from a base point as guides: the rows, then the columns, each
    /// numbered from the next label and counting on as a grid does, skipping I and O unless turned off.
    pub(super) fn place_grid(&mut self, doc: &mut Document, rows: Vec<Curve>, columns: Vec<Curve>) {
        let base = self.label(doc);
        let skip = self.skip_io.unwrap_or(true);
        for (k, line) in rows.into_iter().chain(columns).enumerate() {
            let label = label_after(&base, k, skip).unwrap_or_else(|| base.clone());
            self.put_as(doc, line, &label);
        }
    }

    fn ask(&mut self, doc: &Document) -> Step {
        let label = self.label(doc);
        let request = match self.stage {
            Stage::Ready => Request {
                allow_empty: self.added > 0,
                options: vec![LABEL, GRID, CURVES, TEXT_DIRECTION, TEXT_PLACE, LABEL_SHAPE],
                option_labels: vec![
                    format!("{LABEL}={label}"),
                    GRID.to_owned(),
                    CURVES.to_owned(),
                    format!("{TEXT_DIRECTION}={}", TEXT_DIRECTIONS[self.text_direction]),
                    format!("{TEXT_PLACE}={}", TEXT_PLACES[self.text_place]),
                    format!("{LABEL_SHAPE}={}", LABEL_SHAPES[self.label_shape]),
                ],
                ..Request::new("prompt.guide.start", Kind::Point)
            },
            Stage::Start(a) => Request {
                from: Some(a),
                ..Request::new("prompt.guide.end", Kind::Point)
            },
            // The processor delivers a typed option value only to a `prompt.option.` question.
            Stage::Typing => Request::new("prompt.option.label", Kind::Path),
            Stage::GridStart => Request::new("prompt.guide.grid_start", Kind::Point),
            Stage::GridEnd(a) => Request {
                from: Some(a),
                corner: true,
                ..Request::new("prompt.guide.grid_end", Kind::Point)
            },
            Stage::GridCounts(..) => {
                let u = self.grid_u.clone().unwrap_or_else(|| label.clone());
                let v = self.grid_v.clone().unwrap_or_else(|| label.clone());
                let io = if self.skip_io.unwrap_or(true) {
                    "on"
                } else {
                    "off"
                };
                Request {
                    options: vec![LABEL_U, LABEL_V, SKIP_IO],
                    option_labels: vec![
                        format!("{LABEL_U}={u}"),
                        format!("{LABEL_V}={v}"),
                        format!("{SKIP_IO}={io}"),
                    ],
                    ..Request::new("prompt.guide.grid_counts", Kind::Path)
                }
            }
            Stage::GridLabel(Axis::Columns, ..) => {
                Request::new("prompt.option.label_u", Kind::Path)
            }
            Stage::GridLabel(Axis::Rows, ..) => Request::new("prompt.option.label_v", Kind::Path),
            Stage::Curves => Request {
                allow_empty: self.added > 0,
                ..Request::new("prompt.guide.curves", Kind::Objects)
            },
        };
        Step::Ask(request)
    }

    fn finish(&self) -> Step {
        let message = if self.skipped > 0 {
            Message::with(
                "done.guides_skipped",
                vec![self.added.to_string(), self.skipped.to_string()],
            )
        } else if self.added == 1 {
            Message::new("done.guide")
        } else {
            Message::new("done.guides")
        };
        Step::Done(Some(message))
    }

    /// Makes a guide from each picked curve that is flat, and counts the rest as left out.
    fn curves(&mut self, doc: &mut Document, ids: Vec<u64>) {
        for id in ids {
            let Some(curve) = curve_of(doc, id) else {
                continue;
            };
            if curve.is_planar(FLAT).unwrap_or(false) {
                self.put(doc, curve);
            } else {
                self.skipped += 1;
            }
        }
    }

    /// Whether the command is in the middle of a grid.
    fn in_grid(&self) -> bool {
        matches!(
            self.stage,
            Stage::GridStart | Stage::GridEnd(_) | Stage::GridCounts(..) | Stage::GridLabel(..)
        )
    }

    /// The answers to a single guide, a curve pick, and the choice of what to draw.
    fn guide_step(&mut self, doc: &mut Document, answer: Answer) -> Step {
        let ready = matches!(self.stage, Stage::Ready);
        match answer {
            Answer::Option(LABEL) if ready => {
                self.stage = Stage::Typing;
                self.ask(doc)
            }
            Answer::Option(GRID) if ready => {
                self.stage = Stage::GridStart;
                self.ask(doc)
            }
            Answer::Option(CURVES) if ready => {
                self.stage = Stage::Curves;
                self.ask(doc)
            }
            Answer::Path(words) if matches!(self.stage, Stage::Typing) => {
                let words = words.trim().to_owned();
                if !words.is_empty() {
                    self.label = Some(words);
                }
                self.stage = Stage::Ready;
                self.ask(doc)
            }
            Answer::Point(p) if ready => {
                self.stage = Stage::Start(p);
                self.ask(doc)
            }
            Answer::Point(b) if matches!(self.stage, Stage::Start(_)) => {
                let Stage::Start(a) = self.stage else {
                    return unexpected();
                };
                if let Ok(line) = Curve::line(a, b) {
                    self.put(doc, line);
                }
                self.stage = Stage::Ready;
                self.ask(doc)
            }
            Answer::Objects(ids) if matches!(self.stage, Stage::Curves) => {
                self.curves(doc, ids);
                self.ask(doc)
            }
            Answer::Empty if ready || matches!(self.stage, Stage::Curves) => {
                if self.added > 0 || self.skipped > 0 {
                    self.finish()
                } else {
                    self.ask(doc)
                }
            }
            _ => unexpected(),
        }
    }

    /// The answers to a grid: its two corners, its rows and columns, and their first labels.
    fn grid_step(&mut self, doc: &mut Document, answer: Answer) -> Step {
        match answer {
            Answer::Point(a) if matches!(self.stage, Stage::GridStart) => {
                self.stage = Stage::GridEnd(a);
                self.ask(doc)
            }
            Answer::Point(b) if matches!(self.stage, Stage::GridEnd(_)) => {
                let Stage::GridEnd(a) = self.stage else {
                    return unexpected();
                };
                self.stage = Stage::GridCounts(a, b);
                self.ask(doc)
            }
            Answer::Option(LABEL_U) if matches!(self.stage, Stage::GridCounts(..)) => {
                let Stage::GridCounts(a, b) = self.stage else {
                    return unexpected();
                };
                self.stage = Stage::GridLabel(Axis::Columns, a, b);
                self.ask(doc)
            }
            Answer::Option(LABEL_V) if matches!(self.stage, Stage::GridCounts(..)) => {
                let Stage::GridCounts(a, b) = self.stage else {
                    return unexpected();
                };
                self.stage = Stage::GridLabel(Axis::Rows, a, b);
                self.ask(doc)
            }
            Answer::Option(TEXT_DIRECTION) if matches!(self.stage, Stage::Ready) => {
                self.text_direction = (self.text_direction + 1) % TEXT_DIRECTIONS.len();
                self.ask(doc)
            }
            Answer::Option(TEXT_PLACE) if matches!(self.stage, Stage::Ready) => {
                self.text_place = (self.text_place + 1) % TEXT_PLACES.len();
                self.ask(doc)
            }
            Answer::Option(LABEL_SHAPE) if matches!(self.stage, Stage::Ready) => {
                self.label_shape = (self.label_shape + 1) % LABEL_SHAPES.len();
                self.ask(doc)
            }
            Answer::Option(SKIP_IO) if matches!(self.stage, Stage::GridCounts(..)) => {
                self.skip_io = Some(!self.skip_io.unwrap_or(true));
                self.ask(doc)
            }
            Answer::Path(words) if matches!(self.stage, Stage::GridLabel(..)) => {
                let Stage::GridLabel(axis, a, b) = self.stage else {
                    return unexpected();
                };
                let words = words.trim().to_owned();
                if !words.is_empty() {
                    match axis {
                        Axis::Columns => self.grid_u = Some(words),
                        Axis::Rows => self.grid_v = Some(words),
                    }
                }
                self.stage = Stage::GridCounts(a, b);
                self.ask(doc)
            }
            Answer::Path(words) if matches!(self.stage, Stage::GridCounts(..)) => {
                let Stage::GridCounts(a, b) = self.stage else {
                    return unexpected();
                };
                if let Some(n) = counts(&words) {
                    self.grid(doc, a, b, n);
                    self.stage = Stage::Ready;
                }
                self.ask(doc)
            }
            _ => unexpected(),
        }
    }

    fn guide_or_grid(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(doc),
            Some(answer) if self.in_grid() => self.grid_step(doc, answer),
            Some(answer) => self.guide_step(doc, answer),
        }
    }
}

impl Command for Guide {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        self.guide_or_grid(doc, answer)
    }

    /// The guide so far, from its start out to the cursor.
    fn preview(&self, _doc: &Document, live: &Live) -> Vec<Curve> {
        match (self.stage, live.cursor) {
            (Stage::Start(start), Some(end)) => Curve::line(start, end).ok().into_iter().collect(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LABEL_KEY, next_label};
    use crate::commands::run;
    use crate::{Answer, Command, Step};
    use curva_document::{Document, Shape};
    use curva_kernel::{Curve, Point};

    fn labels(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| o.user_text.get(LABEL_KEY).cloned())
            .collect()
    }

    #[test]
    fn a_guide_is_a_line_with_its_label() {
        let mut doc = Document::default();
        run(&mut doc, &["Guide", "0,0", "10,0", ""]);
        let object = doc.state().objects.last().expect("a guide");
        assert!(matches!(object.shape, Shape::Curve(_)));
        assert_eq!(
            object.user_text.get(LABEL_KEY).map(String::as_str),
            Some("1")
        );
        let layer = doc.state().layer_named("Guides").expect("the Guides layer");
        assert_eq!(object.layer, layer);
    }

    #[test]
    fn a_new_guide_starts_from_1_m_below_to_4_m_above_the_levels() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).expect("a level");
        doc.add_level("First floor", 3000.0).expect("a level");
        run(&mut doc, &["Guide", "0,0", "10,0", ""]);
        let object = doc.state().objects.last().expect("a guide");
        let per_unit = doc.state().unit.millimetres();
        let top: f64 = object.user_text[TOP_KEY].parse().unwrap();
        let bottom: f64 = object.user_text[BOTTOM_KEY].parse().unwrap();
        // Levels are in document units; the offsets are 4 m and 1 m in those units.
        assert!((top - (3000.0 + 4000.0 / per_unit)).abs() < 1e-6, "top {top}");
        assert!((bottom - (0.0 - 1000.0 / per_unit)).abs() < 1e-6, "bottom {bottom}");
    }

    #[test]
    fn a_new_guide_keeps_its_text_and_label_settings() {
        use curva_document::guides::{LABEL_SHAPE_KEY, TEXT_DIRECTION_KEY, TEXT_PLACE_KEY};
        let mut doc = Document::default();
        run(&mut doc, &["Guide", "0,0", "10,0", ""]);
        let object = doc.state().objects.last().expect("a guide");
        assert_eq!(object.user_text[TEXT_DIRECTION_KEY], "Horizontal");
        assert_eq!(object.user_text[TEXT_PLACE_KEY], "Both ends");
        assert_eq!(object.user_text[LABEL_SHAPE_KEY], "None");
    }

    #[test]
    fn several_guides_in_one_run_end_with_enter() {
        let mut doc = Document::default();
        run(&mut doc, &["Guide", "0,0", "10,0", "0,5", "10,5", ""]);
        assert_eq!(labels(&doc), ["1", "2"]);
    }

    #[test]
    fn labels_count_on_from_the_last_guide_across_runs() {
        let mut doc = Document::default();
        run(&mut doc, &["Guide", "0,0", "10,0", ""]);
        run(&mut doc, &["Guide", "0,5", "10,5", ""]);
        assert_eq!(labels(&doc), ["1", "2"]);
    }

    #[test]
    fn a_grid_numbers_its_rows_and_letters_its_columns() {
        let mut doc = Document::default();
        let mut command = super::Guide::default();
        let steps = [
            None,
            Some(Answer::Option("Grid")),
            Some(Answer::Point([0.0; 3])),
            Some(Answer::Point([10.0, 10.0, 0.0])),
            Some(Answer::Option("LabelU")),
            Some(Answer::Path("A".to_owned())),
            Some(Answer::Option("LabelV")),
            Some(Answer::Path("1".to_owned())),
            Some(Answer::Path("2 3".to_owned())),
            Some(Answer::Empty),
        ];
        for answer in steps {
            command.step(&mut doc, answer);
        }
        assert_eq!(labels(&doc), ["1", "2", "A", "B", "C"]);
    }

    #[test]
    fn a_grid_skips_i_and_o_by_default_and_can_keep_them() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["Guide", "Grid", "0,0", "10,10", "LabelV", "A", "9 1", ""],
        );
        assert_eq!(
            labels(&doc),
            ["A", "B", "C", "D", "E", "F", "G", "H", "J", "1"]
        );
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "Guide", "Grid", "0,0", "10,10", "LabelV", "A", "SkipIO", "9 1", "",
            ],
        );
        assert_eq!(
            labels(&doc),
            ["A", "B", "C", "D", "E", "F", "G", "H", "I", "1"]
        );
    }

    #[test]
    fn from_curves_leaves_out_a_curve_that_is_not_flat_and_says_so() {
        let mut doc = Document::default();
        let flat = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).expect("a line"));
        let twisted = doc.add(
            Curve::polyline(
                vec![
                    [0.0, 0.0, 0.0],
                    [10.0, 0.0, 0.0],
                    [10.0, 10.0, 0.0],
                    [0.0, 10.0, 5.0],
                ],
                false,
            )
            .expect("an open polyline"),
        );
        let mut command = super::Guide::default();
        command.step(&mut doc, None);
        command.step(&mut doc, Some(Answer::Option("FromCurves")));
        command.step(&mut doc, Some(Answer::Objects(vec![flat, twisted])));
        let Step::Done(Some(message)) = command.step(&mut doc, Some(Answer::Empty)) else {
            panic!("the command should end with a message");
        };
        assert_eq!(message.key, "done.guides_skipped");
        assert_eq!(message.args, ["1", "1"]);
        assert_eq!(labels(&doc), ["1"]);
    }

    #[test]
    fn letters_count_on_and_other_labels_are_kept() {
        assert_eq!(next_label("A"), "B");
        assert_eq!(next_label("y"), "z");
        assert_eq!(next_label("G3"), "G3");
        assert_eq!(next_label("9"), "10");
    }

    #[test]
    fn a_typed_label_reaches_the_guide() {
        let mut doc = Document::default();
        run(&mut doc, &["Guide", "Label", "A", "0,0", "10,0", ""]);
        assert_eq!(labels(&doc), ["A"]);
    }

    #[test]
    fn typed_grid_labels_reach_the_rows_and_columns() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "Guide", "Grid", "0,0", "10,10", "LabelU", "A", "LabelV", "1", "2 3", "",
            ],
        );
        assert_eq!(labels(&doc), ["1", "2", "A", "B", "C"]);
    }

    #[test]
    fn a_guide_previews_out_to_the_cursor() {
        let doc = Document::default();
        let mut command = super::Guide::default();
        let mut doc_mut = Document::default();
        command.step(&mut doc_mut, None);
        command.step(&mut doc_mut, Some(Answer::Point(Point::default())));
        let live = crate::Live {
            cursor: Some([10.0, 5.0, 0.0]),
            ..crate::Live::default()
        };
        assert_eq!(command.preview(&doc, &live).len(), 1);
    }
}
