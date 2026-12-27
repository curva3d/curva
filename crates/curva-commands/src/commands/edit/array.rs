//! `Array`, as in Rhino: copies objects into rows, columns and levels: the number of places in X,
//! Y and Z, then the spacing for each direction with more than one. The copies show while the
//! numbers and spacings are typed, up to 200 of them, so a large array stays quick; Enter places
//! them. Rhino's unit cell picked with the mouse, and its `Number` and `Spacing` options, are
//! still to come (`docs/commands/rhino-reference.md`). With `Mode=Fill` the lengths typed are what
//! the whole array covers, rather than the spacing.

use crate::Message;
use crate::commands::edit::support::bounds_of;
use crate::commands::{Change, changed};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::Point;

/// Most copies an array may make, so that a slip of the keyboard cannot freeze Curva.
const MOST_COPIES: usize = 10_000;
/// Most places previewed, so that a large array does not stall the window.
const MOST_PREVIEWED: usize = 200;
/// The option that says what the typed lengths mean, and its two values.
const MODE: &str = "Mode";
const UNIT_CELL: &str = "UnitCell";
const FILL: &str = "Fill";

const COUNT_KEYS: [&str; 3] = [
    "prompt.array.count_x",
    "prompt.array.count_y",
    "prompt.array.count_z",
];
const SPACING_KEYS: [&str; 3] = [
    "prompt.array.spacing_x",
    "prompt.array.spacing_y",
    "prompt.array.spacing_z",
];

const LENGTH_KEYS: [&str; 3] = [
    "prompt.array.length_x",
    "prompt.array.length_y",
    "prompt.array.length_z",
];

/// The space between places, one after another, when `count` of them are to cover `length` and
/// the objects themselves reach `extent`, as Rhino 8 does (measured): the last one ends at the
/// length, or starts there when the length is shorter than the objects.
fn filled(length: f64, extent: f64, count: usize) -> f64 {
    let between = (count - 1).max(1) as f64;
    if length > 0.0 && length <= extent {
        length / between
    } else {
        (length - extent) / between
    }
}

/// How far the objects `ids` reach along each world axis.
fn extents(cx: &Context<'_>, ids: &[u64]) -> [f64; 3] {
    let boxes: Vec<(Point, Point)> = cx
        .doc
        .state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .filter_map(|o| bounds_of(cx.doc, o))
        .collect();
    std::array::from_fn(|axis| {
        let low = boxes
            .iter()
            .map(|b| b.0[axis])
            .fold(f64::INFINITY, f64::min);
        let high = boxes
            .iter()
            .map(|b| b.1[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        (high - low).max(0.0)
    })
}

/// The recipe.
#[derive(Default)]
pub struct Array;

/// Every offset of the array except the first, which is where the originals already are.
fn offsets(counts: [usize; 3], spacing: [f64; 3]) -> impl Iterator<Item = Point> {
    let [nx, ny, nz] = counts;
    (0..nz)
        .flat_map(move |k| (0..ny).flat_map(move |j| (0..nx).map(move |i| (i, j, k))))
        .skip(1)
        .map(move |(i, j, k)| {
            [
                i as f64 * spacing[0],
                j as f64 * spacing[1],
                k as f64 * spacing[2],
            ]
        })
}

/// A typed number of places, if it is one: zero counts as one, as nothing is arrayed that way.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn valid_count(typed: f64) -> Option<usize> {
    (typed >= 0.0 && typed.fract() == 0.0 && typed <= MOST_COPIES as f64)
        .then_some((typed as usize).max(1))
}

/// The numbers of places given so far, one for each direction not yet given.
fn counts(cx: &Context<'_>) -> [usize; 3] {
    std::array::from_fn(|axis| {
        cx.values
            .get(1 + axis)
            .and_then(Value::number)
            .and_then(valid_count)
            .unwrap_or(1)
    })
}

/// The directions that need a spacing: those with more than one place.
fn spaced(counts: [usize; 3]) -> Vec<usize> {
    (0..3).filter(|axis| counts[*axis] > 1).collect()
}

impl Recipe for Array {
    const NAME: &'static str = "array";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::flip(MODE, UNIT_CELL, FILL)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.array.objects").offering(&[])];
        if cx.values.is_empty() {
            return steps;
        }
        steps.extend(
            COUNT_KEYS
                .iter()
                .map(|key| StepDef::number(key).offering(&[MODE])),
        );
        let keys = if cx.name(MODE) == FILL {
            LENGTH_KEYS
        } else {
            SPACING_KEYS
        };
        if cx.values.len() >= 4 {
            steps.extend(
                spaced(counts(cx))
                    .into_iter()
                    .map(|axis| StepDef::number(keys[axis]).offering(&[])),
            );
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        for value in cx.values.iter().skip(1).take(3) {
            if value.number().and_then(valid_count).is_none() {
                return Err(Message::new("error.bad_count"));
            }
        }
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(());
        };
        let places: usize = counts(cx).iter().product();
        if places.saturating_mul(ids.len()) > MOST_COPIES {
            return Err(Message::new("error.too_many_copies"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let counts = counts(cx);
        let mut spacing = [0.0; 3];
        let fill = (cx.name(MODE) == FILL).then(|| extents(cx, ids));
        for (index, axis) in spaced(counts).into_iter().enumerate() {
            // A spacing not typed yet leaves the places together, in either mode.
            let Some(typed) = cx.values.get(4 + index).and_then(Value::number) else {
                continue;
            };
            spacing[axis] = match fill {
                Some(extent) => filled(typed, extent[axis], counts[axis]),
                None => typed,
            };
        }
        let most = if cx.previewing {
            MOST_PREVIEWED
        } else {
            usize::MAX
        };
        let changes: Vec<Change> = offsets(counts, spacing)
            .take(most)
            .map(Change::Move)
            .collect();
        // Hidden objects and those on locked layers never move; the line says how many were left.
        let (kept, left) = super::support::movable(cx.doc, ids);
        let mut made = changed(cx, &kept, &changes, true, |_, _| None);
        made.message = Some(if left > 0 {
            Message::with(
                "done.array_left",
                vec![made.derived.len().to_string(), left.to_string()],
            )
        } else {
            Message::with("done.array", vec![made.derived.len().to_string()])
        });
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, Point};

    fn selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    fn starts(doc: &Document) -> Vec<Point> {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().sample().unwrap()[0])
            .collect()
    }

    /// A wall with its door, arrayed once along x: each copy of the door sits in its own copy of
    /// the wall, and the original door stays in the original wall.
    #[test]
    fn a_wall_with_its_door_arrays_with_a_door_in_each_copy() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        run(&mut doc, &["door", "2500,0"]);
        let door = doc.state().objects.last().unwrap().id;
        doc.select(&[wall, door]);
        run(&mut doc, &["array", "2", "1", "1", "6000"]);
        let doors: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|object| {
                doc.opo_object(object.id)
                    .is_some_and(|opo| opo.opo_type.starts_with("door"))
            })
            .map(|object| object.id)
            .collect();
        assert_eq!(doors.len(), 2);
        let hosts: Vec<u64> = doors
            .iter()
            .map(|id| doc.opo_object(*id).unwrap().host.unwrap().wall)
            .collect();
        assert_ne!(hosts[0], hosts[1]);
        assert!(hosts.contains(&wall));
    }

    /// An object on a locked layer never moves: it is not copied, and the line says it was left.
    #[test]
    fn a_locked_object_is_left_out_and_the_line_says_so() {
        let mut doc = Document::default();
        let base = doc.current_layer();
        let locked = doc.add_layer("Locked".to_owned());
        doc.set_current_layer(locked);
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.set_current_layer(base);
        doc.set_layer_locked(locked, true);
        doc.select(&[id]);
        let processor = run(&mut doc, &["array", "2", "1", "1", "10"]);
        let last = processor.log().len() - 1;
        assert!(
            processor.log()[last].contains("left out"),
            "{:?}",
            processor.log()
        );
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn makes_rows_and_columns_at_the_right_spacing() {
        let mut doc = selected_line();
        run(&mut doc, &["array", "2", "3", "1", "10", "5"]);
        let found = starts(&doc);
        assert_eq!(found.len(), 6);
        assert!(found.contains(&[10.0, 10.0, 0.0]));
        assert!(found.contains(&[0.0, 5.0, 0.0]));
    }

    #[test]
    fn makes_levels_too() {
        let mut doc = selected_line();
        run(&mut doc, &["array", "1", "1", "3", "4"]);
        assert!(starts(&doc).contains(&[0.0, 0.0, 8.0]));
        assert_eq!(starts(&doc).len(), 3);
    }

    #[test]
    fn one_place_on_every_axis_adds_nothing() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["array", "1", "1", "1"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(!processor.is_running());
    }

    #[test]
    fn it_is_one_undo_step() {
        let mut doc = selected_line();
        run(&mut doc, &["array", "3", "1", "1", "2", "undo"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn zero_copies_in_a_direction_arrays_only_the_others() {
        let mut doc = selected_line();
        run(&mut doc, &["array", "0", "3", "0", "5"]);
        let found = starts(&doc);
        assert_eq!(found.len(), 3);
        assert!(found.contains(&[0.0, 10.0, 0.0]));
    }

    #[test]
    fn zero_copies_everywhere_adds_nothing() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["array", "0", "0", "0"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(!processor.is_running());
    }
    #[test]
    fn a_bad_count_makes_nothing() {
        for count in ["2.5", "-1"] {
            let mut doc = selected_line();
            let processor = run(&mut doc, &["array", count]);
            assert_eq!(doc.state().objects.len(), 1);
            assert!(!processor.is_running());
        }
    }

    #[test]
    fn too_many_copies_are_refused() {
        let mut doc = selected_line();
        run(&mut doc, &["array", "1000", "1000", "1", "1", "1"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    /// The figures Rhino 8 gave for a line from (0,0) to (1,2): lengths of -10 and -20 put three
    /// places 5.5 and 11 apart, and a length of 0.5, shorter than the line, puts them 0.25 apart.
    #[test]
    fn fill_mode_spreads_the_copies_over_the_length_typed() {
        for (typed, wanted) in [("10", 4.5), ("-10", -5.5), ("0.5", 0.25)] {
            let mut doc = selected_line();
            run(&mut doc, &["array", "mode", "3", "1", "1", typed]);
            let found = starts(&doc);
            assert!(found.contains(&[wanted, 0.0, 0.0]), "{typed}: {found:?}");
            assert!(
                found.contains(&[2.0 * wanted, 0.0, 0.0]),
                "{typed}: {found:?}"
            );
        }
    }

    #[test]
    fn the_preview_follows_a_typed_spacing_without_changing_the_model() {
        let mut doc = selected_line();
        let mut processor = crate::Processor::default();
        for typed in ["array", "3", "1", "1"] {
            processor.submit(&mut doc, typed);
        }
        let shown = processor.preview(&doc, None, "10");
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[1].sample().unwrap()[0], [20.0, 0.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
