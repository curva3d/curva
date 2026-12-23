//! A section's lines sorted into those on its cut and those beyond it. An edge on a cut plane is part of
//! the cut: its start, middle and end all lie within the document's tolerance of that plane. Every other
//! edge is beyond. The cut edges take the view's cut width and colour and are drawn last, on top.

use super::super::PrintColour;
use super::super::Style;
use super::CutStyle;
use curva_document::clipping::PlaneCut;
use curva_kernel::Point;

/// How a section's lines are drawn: the cut planes they are sorted by, the tolerance and the view's looks.
pub(super) struct SectionLook<'a> {
    /// The planes that cut the section (one for each piece of a jogged section).
    pub(super) cuts: &'a [PlaneCut],
    /// How far a point may lie from a plane and still be on it, in model units.
    pub(super) tolerance: f64,
    /// The view's cut style, or `None` where there is no view.
    pub(super) cut_style: Option<CutStyle>,
    /// The colour mode the lines are drawn in.
    pub(super) colour_mode: PrintColour,
    /// Model units per metre, which the beyond depth is counted in.
    pub(super) metre: f64,
}

/// Whether a line lies on one of the cut planes: its start, middle and end are all within `tolerance` of
/// it. A line that crosses a plane, or runs parallel to one off it, is not on the cut.
pub(super) fn on_a_cut(points: &[Point], cuts: &[PlaneCut], tolerance: f64) -> bool {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return false;
    };
    let samples = [*first, points[points.len() / 2], *last];
    cuts.iter().any(|cut| {
        samples
            .iter()
            .all(|point| signed_distance(*point, cut).abs() <= tolerance)
    })
}

/// The distance from the nearest cut plane of a line's middle point: how far beyond the cut it lies.
/// Infinite when there is no plane or no point.
pub(super) fn beyond_distance(points: &[Point], cuts: &[PlaneCut]) -> f64 {
    let Some(middle) = points.get(points.len() / 2) else {
        return f64::INFINITY;
    };
    cuts.iter()
        .map(|cut| signed_distance(*middle, cut).abs())
        .fold(f64::INFINITY, f64::min)
}

/// The distance of a point from a cut plane, along the side kept (`keep` is of length 1).
fn signed_distance(point: Point, cut: &PlaneCut) -> f64 {
    (0..3)
        .map(|axis| (point[axis] - cut.origin[axis]) * cut.keep[axis])
        .sum()
}

/// The style of a line beyond the cut. With a view's beyond, it takes that width and colour, and is left out
/// when the beyond does not show or the line lies past its depth. With no view, it keeps its object's style.
fn beyond_look(points: &[Point], object: &Style, look: &SectionLook<'_>) -> Option<Style> {
    let Some(beyond) = look.cut_style.and_then(|cut| cut.beyond) else {
        return Some(Style {
            colour: object.colour,
            width: object.width,
            dashes: object.dashes.clone(),
        });
    };
    let depth = f64::from(beyond.depth) * look.metre;
    let distance = beyond_distance(points, look.cuts);
    if !beyond.shown || distance > depth {
        return None;
    }
    let mut colour = look.colour_mode.ink(beyond.colour.to_f32());
    if beyond.fade && depth > 0.0 {
        colour = faded(colour, distance / depth);
    }
    Some(Style {
        colour,
        width: f64::from(beyond.width),
        dashes: object.dashes.clone(),
    })
}

/// A beyond colour lightened toward white in three steps, by how far its line lies: `share` is the
/// distance over the depth, from 0 at the cut to 1 at the depth. The first third is the colour itself.
pub(super) fn faded(colour: [f32; 3], share: f64) -> [f32; 3] {
    let step = ((share.clamp(0.0, 1.0) * 3.0).floor() as u32).min(2);
    let amount = step as f32 * 0.25;
    colour.map(|channel| channel + (1.0 - channel) * amount)
}

/// The style of one section line and whether it is part of the cut. A line on the cut takes the view's cut
/// width and colour, or the paper's cut weight where there is no view.
pub(super) fn cut_look(
    points: &[Point],
    object: &Style,
    look: &SectionLook<'_>,
) -> Option<(Style, bool)> {
    if !on_a_cut(points, look.cuts, look.tolerance) {
        return beyond_look(points, object, look).map(|style| (style, false));
    }
    let style = match look.cut_style {
        Some(cut) => Style {
            colour: look.colour_mode.ink(cut.colour),
            width: cut.width,
            dashes: object.dashes.clone(),
        },
        None => Style {
            colour: object.colour,
            width: super::super::paper_weights::CUT_OUTLINE_MM,
            dashes: object.dashes.clone(),
        },
    };
    Some((style, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::clipping::SectionFill;

    /// A cut plane through the origin, kept on the +X side.
    fn plane_at_x(x: f64) -> PlaneCut {
        PlaneCut {
            frame: 0,
            origin: [x, 0.0, 0.0],
            keep: [1.0, 0.0, 0.0],
            section: SectionFill::None,
        }
    }

    /// A metre model's tolerance, as the Metres unit gives.
    const TOLERANCE: f64 = 0.001;

    /// An edge lying on the cut plane is part of the cut.
    #[test]
    fn an_edge_on_the_plane_is_on_the_cut() {
        let edge = [[500.0, 0.0, 0.0], [500.0, 1000.0, 0.0]];
        assert!(on_a_cut(&edge, &[plane_at_x(500.0)], TOLERANCE));
    }

    /// An edge crossing the plane is not on the cut: its ends lie on either side.
    #[test]
    fn an_edge_crossing_the_plane_is_not_on_the_cut() {
        let edge = [[400.0, 0.0, 0.0], [600.0, 0.0, 0.0]];
        assert!(!on_a_cut(&edge, &[plane_at_x(500.0)], TOLERANCE));
    }

    /// An edge parallel to the plane but behind it is beyond the cut, not on it.
    #[test]
    fn a_parallel_edge_behind_the_plane_is_beyond() {
        let edge = [[700.0, 0.0, 0.0], [700.0, 1000.0, 0.0]];
        assert!(!on_a_cut(&edge, &[plane_at_x(500.0)], TOLERANCE));
        assert!((beyond_distance(&edge, &[plane_at_x(500.0)]) - 200.0).abs() < 1e-9);
    }

    /// With no planes, nothing is on the cut.
    #[test]
    fn with_no_planes_nothing_is_on_the_cut() {
        assert!(!on_a_cut(&[[0.0; 3], [1.0, 0.0, 0.0]], &[], TOLERANCE));
    }

    /// A point off the plane by more than the tolerance is not on it; one within it is.
    #[test]
    fn the_tolerance_decides_how_near_is_on_the_plane() {
        let near = [[500.0005, 0.0, 0.0], [500.0005, 10.0, 0.0]];
        let far = [[500.5, 0.0, 0.0], [500.5, 10.0, 0.0]];
        assert!(on_a_cut(&near, &[plane_at_x(500.0)], TOLERANCE));
        assert!(!on_a_cut(&far, &[plane_at_x(500.0)], TOLERANCE));
    }

    /// A section look with the built-in Wireframe view's cut style, with `beyond` set as given.
    fn look_with<'a>(
        cuts: &'a [PlaneCut],
        beyond: curva_document::style::Beyond,
    ) -> SectionLook<'a> {
        let mut cut =
            CutStyle::of_view(&curva_document::style::ViewStyle::built_in("Wireframe").unwrap());
        cut.beyond = Some(beyond);
        SectionLook {
            cuts,
            tolerance: TOLERANCE,
            metre: 1000.0,
            cut_style: Some(cut),
            colour_mode: PrintColour::Display,
        }
    }

    fn beyond_settings(shown: bool, depth: f32) -> curva_document::style::Beyond {
        let mut beyond = curva_document::style::ViewStyle::built_in("Wireframe")
            .unwrap()
            .drawings
            .beyond;
        beyond.shown = shown;
        beyond.depth = depth;
        beyond
    }

    fn object_style() -> Style {
        Style {
            colour: [0.0; 3],
            width: 0.5,
            dashes: Vec::new(),
        }
    }

    /// With the view's beyond off, a line beyond the cut is left out.
    #[test]
    fn a_beyond_that_is_off_leaves_its_lines_out() {
        let cuts = [plane_at_x(500.0)];
        let edge = [[700.0, 0.0, 0.0], [700.0, 1000.0, 0.0]];
        let look = look_with(&cuts, beyond_settings(false, 10.0));
        assert!(cut_look(&edge, &object_style(), &look).is_none());
    }

    /// A beyond line past the depth is left out; one within it is drawn with the beyond width.
    #[test]
    fn a_beyond_line_past_its_depth_is_left_out() {
        let cuts = [plane_at_x(500.0)];
        let edge = [[700.0, 0.0, 0.0], [700.0, 1000.0, 0.0]];
        let shallow = look_with(&cuts, beyond_settings(true, 0.1));
        assert!(cut_look(&edge, &object_style(), &shallow).is_none());
        let deep = look_with(&cuts, beyond_settings(true, 0.5));
        let (style, on_cut) = cut_look(&edge, &object_style(), &deep).expect("within the depth");
        assert!(!on_cut);
        assert!((style.width - f64::from(beyond_settings(true, 0.5).width)).abs() < 1e-9);
    }

    /// The fade keeps the colour near the cut and lightens it in steps with distance.
    #[test]
    fn a_faded_beyond_lightens_in_steps_with_distance() {
        assert_eq!(faded([0.0; 3], 0.0), [0.0; 3]);
        assert_eq!(faded([0.0; 3], 0.3), [0.0; 3]);
        assert_eq!(faded([0.0; 3], 0.4), [0.25; 3]);
        assert_eq!(faded([0.0; 3], 1.0), [0.5; 3]);
    }

    /// A beyond line near the cut keeps its colour; one near the depth is lighter, when the beyond fades.
    #[test]
    fn a_beyond_line_fades_with_its_distance_when_the_style_asks() {
        let cuts = [plane_at_x(500.0)];
        let mut beyond = beyond_settings(true, 0.5);
        beyond.fade = true;
        let look = look_with(&cuts, beyond);
        let near = [[520.0, 0.0, 0.0], [520.0, 10.0, 0.0]];
        let far = [[900.0, 0.0, 0.0], [900.0, 10.0, 0.0]];
        let (near_style, _) = cut_look(&near, &object_style(), &look).expect("near");
        let (far_style, _) = cut_look(&far, &object_style(), &look).expect("far");
        assert_eq!(near_style.colour, [0.0; 3]);
        assert_eq!(far_style.colour, [0.5; 3]);
    }
}
