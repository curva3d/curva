//! The questions a command asks again while `Copy` repeats its copies, as Rhino 8 asks them
//! (measured on 14 December): an answer that is a number, or a first reference point; a second
//! reference point, which keeps that first one; then more second points until Enter. Each copy is
//! made from the objects as they were, not from the copy before.

use crate::recipe::Value;
use curva_kernel::Point;

/// One answer that makes a copy: a typed number (an angle or a factor), or a pair of reference
/// points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Unit {
    /// A typed number.
    Number(f64),
    /// A first reference point, and the second point it is paired with.
    Pair(Point, Point),
}

/// The question due at some point in the answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// A number or a first reference point: required before any answer; after one, with Copy, it
    /// comes again and Enter ends it.
    Anchor,
    /// The second point of a pair just started: required.
    Second,
    /// A further second point, which keeps the first: Enter ends it.
    Again,
    /// Nothing more is asked.
    Done,
}

/// What the answers make of the copies, and which question each answer answered.
#[derive(Debug, PartialEq)]
pub(crate) struct Walk {
    /// The copies the answers make, in order.
    pub(crate) units: Vec<Unit>,
    /// The question each answer answered, one for each answer, in order.
    pub(crate) asked: Vec<Next>,
    /// The question due after the answers.
    pub(crate) next: Next,
}

/// Reads the answers after the centre (or the base point). Without `copy`, the first answer that
/// makes a copy finishes the command.
pub(crate) fn walk(answers: &[Value], copy: bool) -> Walk {
    let mut units = Vec::new();
    let mut asked = Vec::new();
    let mut next = Next::Anchor;
    let mut first = None;
    for value in answers {
        asked.push(next);
        next = match (next, value, first) {
            (Next::Anchor, Value::Number(degrees), _) => {
                units.push(Unit::Number(*degrees));
                if copy { Next::Anchor } else { Next::Done }
            }
            (Next::Anchor, Value::Point(p), _) => {
                first = Some(*p);
                Next::Second
            }
            (Next::Second | Next::Again, Value::Point(second), Some(p)) => {
                units.push(Unit::Pair(p, *second));
                if copy { Next::Again } else { Next::Done }
            }
            _ => {
                return Walk {
                    units,
                    asked,
                    next: Next::Done,
                };
            }
        };
    }
    Walk { units, asked, next }
}

#[cfg(test)]
mod tests {
    use super::{Next, Unit, walk};
    use crate::recipe::Value;

    #[test]
    fn typed_angles_each_make_a_copy_and_the_question_comes_again() {
        let answers = [Value::Number(30.0), Value::Number(60.0)];
        let walked = walk(&answers, true);
        assert_eq!(walked.units, vec![Unit::Number(30.0), Unit::Number(60.0)]);
        assert_eq!(walked.asked, vec![Next::Anchor, Next::Anchor]);
        assert_eq!(walked.next, Next::Anchor);
    }

    #[test]
    fn a_first_point_asks_for_its_second_and_further_seconds_keep_the_first() {
        let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let walked = walk(&[Value::Point(a)], true);
        assert_eq!(walked.units, vec![]);
        assert_eq!(walked.next, Next::Second);
        let answers = [Value::Point(a), Value::Point(b), Value::Point(c)];
        let walked = walk(&answers, true);
        assert_eq!(walked.units, vec![Unit::Pair(a, b), Unit::Pair(a, c)]);
        assert_eq!(walked.asked, vec![Next::Anchor, Next::Second, Next::Again]);
        assert_eq!(walked.next, Next::Again);
    }

    #[test]
    fn a_point_after_an_angle_copy_starts_a_pair() {
        let (a, b) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let answers = [Value::Number(30.0), Value::Point(a), Value::Point(b)];
        let walked = walk(&answers, true);
        assert_eq!(walked.units, vec![Unit::Number(30.0), Unit::Pair(a, b)]);
        assert_eq!(walked.asked, vec![Next::Anchor, Next::Anchor, Next::Second]);
        assert_eq!(walked.next, Next::Again);
    }

    #[test]
    fn enter_ends_the_copies_and_without_copy_one_answer_finishes() {
        let walked = walk(&[Value::Number(30.0), Value::Empty], true);
        assert_eq!(walked.units, vec![Unit::Number(30.0)]);
        assert_eq!(walked.next, Next::Done);
        let walked = walk(&[Value::Number(30.0), Value::Number(60.0)], false);
        assert_eq!(walked.units, vec![Unit::Number(30.0)]);
        assert_eq!(walked.next, Next::Done);
    }
}
