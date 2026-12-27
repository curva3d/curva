//! `SelChain`: adds the curves chained end to end with the one picked to the selection, as Rhino
//! 8's does (#851, measured 5 December 2026).
//!
//! - `ChainContinuity` says how curves must meet. `Position` takes a curve with an end within
//!   `GapTolerance` of the chain's end. `Tangency`, the default, wants it to go straight on too,
//!   within `AngleTolerance` degrees. `Curvature` wants it to bend alike there as well: the
//!   curvature vectors at most about 1.5e-8 apart, in the model's units, as Rhino's were.
//! - `Direction` follows the chain from the picked curve's start (`Backward`), its end
//!   (`Forward`) or both, backward first, as Rhino had added the curve behind before asking at a
//!   branch ahead.
//! - Where several curves carry the chain on, Rhino asks "Select connected curve. Press Enter
//!   when done", and so does Curva: a curve picked there carries the chain on, and Enter takes the
//!   one made last, as Rhino's did; then it asks again at the next branch.
//! - A closed curve joins a chain at its seam, but nothing chains from a closed curve picked.
//! - The selection made beforehand does not answer the prompt, and is kept: the chain is added to
//!   it.

use super::support::{clipping_frames, with_added};
use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Curve, Point, Spline, dot, gap, unit};
use std::cell::OnceCell;
use std::collections::HashSet;

const CONTINUITY: &str = "ChainContinuity";
const DIRECTION: &str = "Direction";
const GAP: &str = "GapTolerance";
const ANGLE: &str = "AngleTolerance";

/// How far apart two curvature vectors may be for curves to bend alike where they meet, in the
/// model's units: openNURBS's square root of epsilon. Rhino 8 chained arcs whose curvatures
/// differed by 1e-8, not by 3e-8.
const SAME_BEND: f64 = 1.490_116_119_384_765_6e-8;

/// One end of a curve: where it is, the way the curve leaves it (pointing out of the curve), and
/// how it bends there (its curvature vector, which is the same whichever way the curve runs).
#[derive(Clone, Copy, Debug)]
struct End {
    at: Point,
    out: Point,
    bend: Point,
}

/// The end of `spline` where its parameter ends.
fn end_of(spline: &Spline) -> Option<End> {
    let (at, d1, d2) = spline.end_derivatives();
    let out = unit(d1)?;
    let along = dot(d2, out);
    let speed2 = dot(d1, d1);
    let bend = std::array::from_fn(|k| (d2[k] - along * out[k]) / speed2);
    Some(End { at, out, bend })
}

/// A curve that can be part of a chain: its id, its start and end, and whether it is closed.
struct Piece {
    id: u64,
    ends: [End; 2],
    closed: bool,
}

impl Piece {
    fn of(id: u64, curve: &Curve, tolerance: f64) -> Option<Self> {
        if matches!(curve, Curve::Point { .. }) {
            return None;
        }
        let spline = Spline::of(curve).ok()?;
        let start = end_of(&spline.reversed().clamped().ok()?)?;
        let end = end_of(&spline.clamped().ok()?)?;
        Some(Self {
            id,
            closed: gap(start.at, end.at) <= tolerance,
            ends: [start, end],
        })
    }
}

/// The curves that can be picked, with their ends: hidden and locked ones, and clipping planes'
/// frames, are left out.
/// Also counts the curves that could not be read, which are left out and reported.
fn find_pieces(cx: &Context<'_>) -> (Vec<Piece>, usize) {
    let frames = clipping_frames(cx.doc);
    let open: HashSet<u64> = cx.doc.selectable().into_iter().collect();
    let tolerance = cx.doc.state().unit.tolerance();
    let mut pieces = Vec::new();
    let mut unread = 0;
    for object in cx.doc.state().objects.iter() {
        if !open.contains(&object.id) || frames.contains(&object.id) {
            continue;
        }
        let Some(curve) = object.curve() else {
            continue;
        };
        // A point is never a chain, so it is not counted as unread.
        if matches!(curve, Curve::Point { .. }) {
            continue;
        }
        match Piece::of(object.id, curve, tolerance) {
            Some(piece) => pieces.push(piece),
            None => unread += 1,
        }
    }
    (pieces, unread)
}

/// How curves must meet to carry a chain on, from the options.
struct Rules {
    /// Whether they must go straight on.
    tangent: bool,
    /// Whether they must bend alike too.
    bend: bool,
    gap: f64,
    /// The cosine of the angle tolerance.
    straight: f64,
}

impl Rules {
    fn of(cx: &Context<'_>) -> Self {
        let continuity = cx.name(CONTINUITY);
        Self {
            tangent: !continuity.eq_ignore_ascii_case("Position"),
            bend: continuity.eq_ignore_ascii_case("Curvature"),
            gap: cx.number(GAP),
            straight: cx.number(ANGLE).to_radians().cos(),
        }
    }

    /// Whether a curve whose end is `next` carries on a chain that ends at `from`.
    fn carries_on(&self, from: &End, next: &End) -> bool {
        if gap(from.at, next.at) > self.gap {
            return false;
        }
        // Straight on: the next curve leaves its end the opposite way to the chain.
        if self.tangent && -dot(from.out, next.out) < self.straight {
            return false;
        }
        !self.bend || gap(from.bend, next.bend) <= SAME_BEND
    }
}

/// The curves that carry on a chain ending at `from`, by index into `pieces`, each with the end
/// it meets the chain at: once each, so a closed curve met at its seam is one curve.
fn carrying_on(pieces: &[Piece], taken: &[u64], rules: &Rules, from: &End) -> Vec<(usize, usize)> {
    pieces
        .iter()
        .enumerate()
        .filter_map(|(i, piece)| {
            (0..2)
                .find(|side| rules.carries_on(from, &piece.ends[*side]))
                .map(|side| (i, side))
        })
        // After the ends are compared, so the chain is searched for only the few near it.
        .filter(|(i, _)| !taken.contains(&pieces[*i].id))
        .collect()
}

/// A chain found from the curve picked: the curves it runs through, and, where it branches with
/// no answer yet, the curves that could carry it on.
struct Chain {
    curves: Vec<u64>,
    branch: Vec<u64>,
}

/// `SelChain`.
#[derive(Default)]
pub struct SelChain {
    /// The curves that can be picked, found once a run: the model does not change while it asks.
    /// The pieces, and how many curves could not be read as pieces.
    pieces: OnceCell<(Vec<Piece>, usize)>,
}

impl SelChain {
    /// The chain the answers `values` give: the curve picked, then an answer for each branch met.
    /// `None` when no curve was picked.
    fn chain(&self, cx: &Context<'_>, values: &[Value]) -> Option<Chain> {
        let Some(Value::Objects(ids)) = values.first() else {
            return None;
        };
        let picked = *ids.first()?;
        let (pieces, _) = self.pieces.get_or_init(|| find_pieces(cx));
        let mut chain = Chain {
            curves: vec![picked],
            branch: Vec::new(),
        };
        // Nothing chains from a closed curve: Rhino took a circle alone.
        let Some(first) = pieces.iter().position(|p| p.id == picked && !p.closed) else {
            return Some(chain);
        };
        let rules = Rules::of(cx);
        let mut answers = values[1..].iter();
        let sides: &[usize] = match cx.name(DIRECTION).to_ascii_lowercase().as_str() {
            "forward" => &[1],
            "backward" => &[0],
            _ => &[0, 1],
        };
        for &side in sides {
            let mut at = (first, side);
            loop {
                let from = pieces[at.0].ends[at.1];
                let next = carrying_on(pieces, &chain.curves, &rules, &from);
                let (index, met) = match next.as_slice() {
                    [] => break,
                    [one] => *one,
                    several => match answers.next() {
                        Some(Value::Objects(ids)) => {
                            match several.iter().find(|(i, _)| ids.contains(&pieces[*i].id)) {
                                Some(found) => *found,
                                None => break,
                            }
                        }
                        // Enter takes the curve made last, as Rhino's did.
                        Some(_) => *several.iter().max_by_key(|(i, _)| pieces[*i].id)?,
                        None => {
                            chain.branch = several.iter().map(|(i, _)| pieces[*i].id).collect();
                            return Some(chain);
                        }
                    },
                };
                chain.curves.push(pieces[index].id);
                at = (index, 1 - met);
            }
        }
        Some(chain)
    }

    /// What the preview shows where the chain branches: the chain as Enter would leave it, the
    /// curves so far and the one Enter takes.
    fn as_enter_leaves_it(&self, cx: &Context<'_>, chain: &Chain) -> Vec<Curve> {
        let Some(&last) = chain.branch.iter().max() else {
            return Vec::new();
        };
        let ids: Vec<u64> = chain.curves.iter().copied().chain([last]).collect();
        cx.doc
            .state()
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .filter_map(|o| o.curve().cloned())
            .collect()
    }
}

impl Recipe for SelChain {
    const NAME: &'static str = "SelChain";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::undo(),
        OptionDef::name(CONTINUITY, "Tangency"),
        OptionDef::name(DIRECTION, "Both"),
        OptionDef::tolerance(GAP),
        OptionDef::number(ANGLE, 1.0),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let words: &[&str] = match option {
            CONTINUITY => &["Position", "Tangency", "Curvature"],
            DIRECTION => &["Forward", "Backward", "Both"],
            _ => return None,
        };
        Some(words.iter().map(|w| (*w).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.selchain.curve")
                .curves()
                .one()
                .optional()
                .setting_selection_aside()
                .offering(&[CONTINUITY, DIRECTION, GAP, ANGLE]),
        ];
        // A step for each branch met: those answered, and the one waiting, if any.
        let answered = cx.values.len().saturating_sub(1);
        let waiting = self
            .chain(cx, cx.values)
            .is_some_and(|chain| !chain.branch.is_empty());
        for _ in 0..answered + usize::from(waiting) {
            steps.push(
                StepDef::objects("prompt.selchain.next")
                    .curves()
                    .one()
                    .optional()
                    .offering(&["Undo", CONTINUITY, DIRECTION, GAP, ANGLE]),
            );
        }
        steps
    }

    /// The curve picked first must be one that can be chained, and a curve picked where the chain
    /// branches must carry it on; any other is refused with the reason, and asked again.
    fn accepts(&self, cx: &Context<'_>) -> Result<(), Message> {
        match cx.values.split_last() {
            Some((Value::Objects(ids), [])) => {
                let (pieces, _) = self.pieces.get_or_init(|| find_pieces(cx));
                if ids
                    .iter()
                    .all(|id| pieces.iter().any(|piece| piece.id == *id))
                {
                    Ok(())
                } else {
                    Err(Message::new("error.sel_chain.not_chained"))
                }
            }
            Some((Value::Objects(ids), earlier)) => {
                let carries = self
                    .chain(cx, earlier)
                    .is_some_and(|chain| chain.branch.iter().any(|id| ids.contains(id)));
                if carries {
                    Ok(())
                } else {
                    Err(Message::new("error.sel_chain.not_chained"))
                }
            }
            _ => Ok(()),
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = self.chain(cx, &cx.values[..cx.answered]);
        if cx.previewing {
            return Ok(Made {
                guides: found
                    .map(|chain| self.as_enter_leaves_it(cx, &chain))
                    .unwrap_or_default(),
                ..Made::default()
            });
        }
        Ok(match found {
            Some(chain) => {
                let unread = self.pieces.get().map_or(0, |(_, n)| *n);
                let (selection, added) = with_added(cx.set_aside().to_vec(), chain.curves);
                let message = if unread > 0 {
                    Message::with(
                        "done.select_unread",
                        vec![added.to_string(), unread.to_string()],
                    )
                } else {
                    Message::with("done.select", vec![added.to_string()])
                };
                Made {
                    message: Some(message),
                    edits: vec![Edit::Select(selection)],
                    ..Made::default()
                }
            }
            // Enter with no curve picked ends it, with the selection as it was.
            None => Made {
                edits: vec![Edit::Select(cx.set_aside().to_vec())],
                ..Made::default()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn sorted(mut ids: Vec<u64>) -> Vec<u64> {
        ids.sort_unstable();
        ids
    }

    fn line(doc: &mut Document, a: [f64; 2], b: [f64; 2]) -> u64 {
        doc.add(Curve::line([a[0], a[1], 0.0], [b[0], b[1], 0.0]).unwrap())
    }

    /// An arc about `centre` from the angle `from` counterclockwise to `to`, in degrees.
    fn arc(doc: &mut Document, centre: [f64; 2], radius: f64, from: f64, to: f64) -> u64 {
        let at = |degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            [centre[0] + radius * cos, centre[1] + radius * sin, 0.0]
        };
        let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let centre = [centre[0], centre[1], 0.0];
        doc.add(Curve::arc(centre, at(from), at(to), x, y).unwrap())
    }

    /// Runs SelChain with `options` typed at its prompt, and picks `curve` there.
    fn chain_from(doc: &mut Document, options: &[&str], curve: u64) -> crate::Processor {
        let mut processor = run(doc, &[&["SelChain"], options].concat());
        doc.select(&[curve]);
        processor.submit(doc, "");
        processor
    }

    /// The step is asked again with the reason the last answer was refused.
    fn refused(processor: &crate::Processor) -> bool {
        processor
            .current_request()
            .is_some_and(|request| request.prompt.key == "error.sel_chain.not_chained")
    }

    fn asked_at_a_branch(processor: &crate::Processor) -> bool {
        processor
            .current_request()
            .is_some_and(|request| request.prompt.key == "prompt.selchain.next")
    }

    /// Rhino 8's scene (5 December 2026), its gaps against a tolerance of 0.001.
    struct Scene {
        ca: u64,
        cb: u64,
        cc: u64,
        cd: u64,
        ci: u64,
        ce: u64,
        cf: u64,
        cg: u64,
    }

    /// Ca and Cb in line; Cc turning 45° at Cb's end, then Cd, then Ci a quarter of a degree
    /// off; Ce at 90° where Ca meets Cb, made after Cb; Cf in line 0.0005 behind Ca, and Cg
    /// 0.002 behind Cf.
    fn scene(doc: &mut Document) -> Scene {
        Scene {
            ca: line(doc, [0.0, 100.0], [2.0, 100.0]),
            cb: line(doc, [2.0, 100.0], [4.0, 100.0]),
            cc: line(doc, [4.0, 100.0], [5.0, 101.0]),
            cd: line(doc, [5.0, 101.0], [6.0, 102.0]),
            ci: line(doc, [6.0, 102.0], [7.0, 103.0087]),
            ce: line(doc, [2.0, 100.0], [2.0, 102.0]),
            cf: line(doc, [-0.0005, 100.0], [-2.0, 100.0]),
            cg: line(doc, [-2.002, 100.0], [-4.0, 100.0]),
        }
    }

    const GAP: [&str; 2] = ["GapTolerance", "0.001"];
    const POSITION_FORWARD: [&str; 6] = [
        "GapTolerance",
        "0.001",
        "ChainContinuity",
        "Position",
        "Direction",
        "Forward",
    ];

    #[test]
    fn tangency_follows_straight_joins_and_gaps_within_the_tolerance() {
        let mut doc = Document::default();
        let s = scene(&mut doc);
        chain_from(&mut doc, &GAP, s.ca);
        assert_eq!(sorted(doc.selection()), sorted(vec![s.ca, s.cb, s.cf]));
        doc.select(&[]);
        chain_from(&mut doc, &[], s.cb);
        assert_eq!(sorted(doc.selection()), sorted(vec![s.ca, s.cb, s.cf]));
    }

    #[test]
    fn position_backward_takes_the_curve_behind() {
        let mut doc = Document::default();
        let s = scene(&mut doc);
        let options = [
            &GAP[..],
            &["ChainContinuity", "Position", "Direction", "Backward"],
        ];
        chain_from(&mut doc, &options.concat(), s.ca);
        assert_eq!(sorted(doc.selection()), sorted(vec![s.ca, s.cf]));
    }

    #[test]
    fn where_the_chain_branches_enter_takes_the_curve_made_last() {
        let mut doc = Document::default();
        let s = scene(&mut doc);
        let mut processor = chain_from(&mut doc, &POSITION_FORWARD, s.ca);
        assert!(asked_at_a_branch(&processor));
        processor.submit(&mut doc, "");
        assert_eq!(sorted(doc.selection()), sorted(vec![s.ca, s.ce]));
        // Both ways: the curve behind first, then the branch ahead.
        doc.select(&[]);
        let mut processor = chain_from(&mut doc, &["Direction", "Both"], s.ca);
        assert!(asked_at_a_branch(&processor));
        processor.submit(&mut doc, "");
        assert_eq!(sorted(doc.selection()), sorted(vec![s.ca, s.ce, s.cf]));
    }

    #[test]
    fn the_curve_made_last_is_taken_whichever_way_it_turns() {
        let mut doc = Document::default();
        let ca = line(&mut doc, [0.0, 0.0], [2.0, 0.0]);
        line(&mut doc, [2.0, 0.0], [2.0, 2.0]);
        let straight = line(&mut doc, [2.0, 0.0], [4.0, 0.0]);
        let mut processor = chain_from(&mut doc, &POSITION_FORWARD, ca);
        processor.submit(&mut doc, "");
        assert_eq!(sorted(doc.selection()), sorted(vec![ca, straight]));
    }

    #[test]
    fn a_curve_picked_where_the_chain_branches_carries_it_on() {
        let mut doc = Document::default();
        let s = scene(&mut doc);
        let mut processor = chain_from(&mut doc, &POSITION_FORWARD, s.ca);
        // One that does not carry the chain on is not taken, and the question is asked again.
        doc.select(&[s.cg]);
        processor.submit(&mut doc, "");
        assert!(refused(&processor));
        doc.select(&[s.cb]);
        processor.submit(&mut doc, "");
        let all = vec![s.ca, s.cb, s.cc, s.cd, s.ci];
        assert_eq!(sorted(doc.selection()), sorted(all));
    }

    #[test]
    fn each_branch_is_asked_about_in_turn() {
        let mut doc = Document::default();
        let ma = line(&mut doc, [0.0, -100.0], [2.0, -100.0]);
        line(&mut doc, [2.0, -100.0], [4.0, -100.0]);
        let mc = line(&mut doc, [2.0, -100.0], [2.0, -98.0]);
        line(&mut doc, [2.0, -98.0], [2.0, -96.0]);
        let me = line(&mut doc, [2.0, -98.0], [4.0, -98.0]);
        let mut processor = chain_from(&mut doc, &POSITION_FORWARD, ma);
        processor.submit(&mut doc, "");
        assert!(asked_at_a_branch(&processor));
        processor.submit(&mut doc, "");
        assert_eq!(sorted(doc.selection()), sorted(vec![ma, mc, me]));
    }

    #[test]
    fn undo_where_the_chain_branches_takes_back_the_curve_picked() {
        let mut doc = Document::default();
        let s = scene(&mut doc);
        let mut processor = chain_from(&mut doc, &POSITION_FORWARD, s.ca);
        processor.submit(&mut doc, "Undo");
        let asked = processor
            .current_request()
            .map(|request| request.prompt.key);
        assert_eq!(asked, Some("prompt.selchain.curve"));
    }

    #[test]
    fn the_preview_at_a_branch_shows_the_chain_as_enter_would_leave_it() {
        let mut doc = Document::default();
        let s = scene(&mut doc);
        let processor = chain_from(&mut doc, &POSITION_FORWARD, s.ca);
        assert_eq!(processor.preview(&doc, None, "").len(), 2);
        // A name option changed there shows at once: the curve behind joins the chain.
        let mut processor = processor;
        processor.submit(&mut doc, "Direction");
        processor.submit(&mut doc, "Both");
        assert!(asked_at_a_branch(&processor));
        assert_eq!(processor.preview(&doc, None, "").len(), 3);
    }

    #[test]
    fn curvature_wants_the_curves_to_bend_alike_where_they_meet() {
        let mut doc = Document::default();
        let l1 = line(&mut doc, [0.0, 200.0], [10.0, 200.0]);
        let a1 = arc(&mut doc, [10.0, 210.0], 10.0, -90.0, 0.0);
        let a2 = arc(&mut doc, [10.0, 210.0], 10.0, 0.0, 45.0);
        let options = ["ChainContinuity", "Curvature", "Direction", "Forward"];
        chain_from(&mut doc, &options, l1);
        assert_eq!(doc.selection(), vec![l1]);
        doc.select(&[]);
        chain_from(&mut doc, &["Direction", "Both"], a1);
        assert_eq!(sorted(doc.selection()), sorted(vec![a1, a2]));
        doc.select(&[]);
        chain_from(&mut doc, &["ChainContinuity", "Tangency"], l1);
        assert_eq!(sorted(doc.selection()), sorted(vec![l1, a1, a2]));
    }

    #[test]
    fn curvatures_must_agree_to_opennurbs_square_root_of_epsilon() {
        // An arc of radius 10, then one of radius 10(1 + d): the curvatures differ by about
        // d/10. Rhino chained curvatures 1e-8 apart, not 3e-8.
        for (d, chains) in [(1e-7, true), (3e-7, false)] {
            let mut doc = Document::default();
            let first = arc(&mut doc, [0.0, 10.0], 10.0, -90.0, 0.0);
            let radius = 10.0 * (1.0 + d);
            let next = arc(&mut doc, [10.0 - radius, 10.0], radius, 0.0, 45.0);
            let options = ["ChainContinuity", "Curvature", "Direction", "Forward"];
            chain_from(&mut doc, &options, first);
            let expected = if chains {
                vec![first, next]
            } else {
                vec![first]
            };
            assert_eq!(
                sorted(doc.selection()),
                sorted(expected),
                "radius changed by {d}"
            );
        }
    }

    #[test]
    fn a_closed_curve_joins_at_its_seam_but_nothing_chains_from_one() {
        let mut doc = Document::default();
        let o1 = doc.add(Curve::circle([0.0, 400.0, 0.0], 5.0).unwrap());
        let square = line(&mut doc, [5.0, 400.0], [15.0, 400.0]);
        let o2 = doc.add(Curve::circle([30.0, 400.0, 0.0], 5.0).unwrap());
        let straight_on = line(&mut doc, [35.0, 400.0], [35.0, 410.0]);
        chain_from(&mut doc, &["ChainContinuity", "Position"], square);
        assert_eq!(sorted(doc.selection()), sorted(vec![o1, square]));
        doc.select(&[]);
        chain_from(&mut doc, &[], o1);
        assert_eq!(doc.selection(), vec![o1]);
        doc.select(&[]);
        chain_from(&mut doc, &["ChainContinuity", "Tangency"], straight_on);
        assert_eq!(sorted(doc.selection()), sorted(vec![o2, straight_on]));
        doc.select(&[]);
        chain_from(&mut doc, &[], o2);
        assert_eq!(doc.selection(), vec![o2]);
    }

    #[test]
    fn a_loop_ends_where_it_began() {
        let mut doc = Document::default();
        let corners = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [0.0, 10.0],
            [0.0, 0.0],
        ];
        let sides: Vec<u64> = corners
            .windows(2)
            .map(|w| line(&mut doc, w[0], w[1]))
            .collect();
        chain_from(&mut doc, &["ChainContinuity", "Position"], sides[0]);
        assert_eq!(sorted(doc.selection()), sorted(sides));
    }

    #[test]
    fn a_curve_alone_stays_selected() {
        let mut doc = Document::default();
        let alone = line(&mut doc, [0.0, 0.0], [1.0, 0.0]);
        chain_from(&mut doc, &[], alone);
        assert_eq!(doc.selection(), vec![alone]);
    }

    #[test]
    fn a_selection_made_beforehand_is_kept_and_not_chained_from() {
        let mut doc = Document::default();
        let s = scene(&mut doc);
        let far = line(&mut doc, [0.0, 80.0], [2.0, 80.0]);
        doc.select(&[far]);
        let mut processor = run(&mut doc, &["SelChain", "GapTolerance", "0.001"]);
        let asked = processor
            .current_request()
            .map(|request| request.prompt.key);
        assert_eq!(asked, Some("prompt.selchain.curve"));
        doc.select(&[s.ca]);
        processor.submit(&mut doc, "");
        assert_eq!(sorted(doc.selection()), sorted(vec![far, s.ca, s.cb, s.cf]));
        // Enter with no curve picked ends it, with the selection as it was; so does Escape.
        doc.select(&[far]);
        run(&mut doc, &["SelChain", ""]);
        assert_eq!(doc.selection(), vec![far]);
        let mut processor = run(&mut doc, &["SelChain"]);
        processor.cancel(&mut doc);
        assert_eq!(doc.selection(), vec![far]);
    }

    #[test]
    fn gap_tolerance_starts_at_the_models_tolerance() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["SelChain"]);
        let shown = |processor: &crate::Processor| {
            processor
                .current_request()
                .map(|request| request.option_labels.join(" "))
                .unwrap_or_default()
        };
        assert!(
            shown(&processor).contains("GapTolerance=0.01 "),
            "{}",
            shown(&processor)
        );
        assert!(shown(&processor).contains("ChainContinuity=Tangency"));
        assert!(shown(&processor).ends_with("AngleTolerance=1"));
        // In metres, the tolerance that goes with them, until one is typed.
        let mut metres = Document::default();
        metres.set_unit(curva_document::Unit::Metres, false);
        let processor = run(&mut metres, &["SelChain"]);
        assert!(shown(&processor).contains("GapTolerance=0.001 "));
        let processor = run(&mut metres, &["SelChain", "GapTolerance", "0.5"]);
        assert!(shown(&processor).contains("GapTolerance=0.5 "));
    }

    #[test]
    fn a_point_does_not_answer_the_prompt() {
        let mut doc = Document::default();
        let point = doc.add(Curve::Point {
            at: [0.0, 0.0, 0.0],
        });
        let processor = chain_from(&mut doc, &[], point);
        let asked = processor
            .current_request()
            .map(|request| request.prompt.key);
        assert_eq!(asked, Some("error.sel_chain.not_chained"));
    }

    #[test]
    fn a_tolerance_refused_ends_it_with_the_selection_as_it_was() {
        let mut doc = Document::default();
        let s = scene(&mut doc);
        doc.select(&[s.cg]);
        run(&mut doc, &["SelChain", "GapTolerance", "-1"]);
        assert_eq!(doc.selection(), vec![s.cg]);
    }
}
