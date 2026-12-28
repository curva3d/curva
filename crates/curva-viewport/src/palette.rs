//! The viewport's colours for the light and dark themes, and the grid drawn in them.

use crate::{CPlane, Outlines, Vertex, grid_segment};
use curva_kernel::Point;

/// The viewport's colours for a theme: its background, the grid and axes, and the colour that
/// objects on a layer still in the standard colour take, so they read on either background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The 3D background.
    pub background: [f32; 3],
    /// A minor grid line, every unit, already blended over the background.
    pub minor: [f32; 3],
    /// A major grid line, every 10 units, already blended over the background.
    pub major: [f32; 3],
    /// The X axis, softened.
    pub x_axis: [f32; 3],
    /// The Y axis, softened.
    pub y_axis: [f32; 3],
    /// What the standard layer colour becomes.
    pub ink: [f32; 3],
}

/// `line` laid over `background` at `amount`, as a see-through line would look.
pub(crate) const fn over(background: [f32; 3], line: [f32; 3], amount: f32) -> [f32; 3] {
    [
        background[0] + (line[0] - background[0]) * amount,
        background[1] + (line[1] - background[1]) * amount,
        background[2] + (line[2] - background[2]) * amount,
    ]
}

/// `0xRRGGBB` as a colour.
pub(crate) const fn hex(rgb: u32) -> [f32; 3] {
    [
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
    ]
}

impl Palette {
    /// The dark theme: faint light lines over `#525459`, the middle of the grey the view
    /// shades through (spec `ui-frame.md` §3).
    pub const DARK: Self = Self {
        background: hex(0x52_5459),
        minor: over(hex(0x52_5459), [1.0; 3], 0.035),
        major: over(hex(0x52_5459), [1.0; 3], 0.09),
        x_axis: over(hex(0x52_5459), [0.86, 0.33, 0.30], 0.6),
        y_axis: over(hex(0x52_5459), [0.38, 0.78, 0.42], 0.6),
        ink: crate::STANDARD_INK,
    };

    /// The light theme: faint dark lines over `#f1f3f5`, and dark curves.
    pub const LIGHT: Self = Self {
        background: hex(0xf1_f3f5),
        minor: over(hex(0xf1_f3f5), [0.0; 3], 0.03),
        major: over(hex(0xf1_f3f5), [0.0; 3], 0.07),
        x_axis: over(hex(0xf1_f3f5), [0.80, 0.25, 0.22], 0.6),
        y_axis: over(hex(0xf1_f3f5), [0.25, 0.62, 0.30], 0.6),
        ink: hex(0x1f_1e1d),
    };
}

/// How far the grid reaches each way from the plane's origin, in lines.
pub(crate) const GRID_REACH: i32 = 100;

/// How a grid is drawn: in which colours, and how far apart its lines are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLook {
    /// Its colours and the axes'.
    pub palette: Palette,
    /// Units between two lines.
    pub spacing: f64,
    /// Every how many lines a major one comes.
    pub major_every: i32,
}

impl GridLook {
    /// A line every unit and a major one every 10, in `palette`.
    #[must_use]
    pub const fn new(palette: Palette) -> Self {
        Self {
            palette,
            spacing: 1.0,
            major_every: 10,
        }
    }

    /// The same grid with its lines `spacing` units apart and a major one every `major_every`.
    #[must_use]
    pub const fn spaced(self, spacing: f64, major_every: i32) -> Self {
        Self {
            spacing,
            major_every,
            ..self
        }
    }
}

/// The spacing of a grid's lines for a view `distance` away, from the unit's own `base`
/// spacing: `base` times a power of ten, chosen so that between about 10 and 100 lines
/// span the distance, and never finer than a thousandth of `base`. The grid then reads at
/// every distance: a line every metre at the start, and wider apart when the view is pulled
/// back. Snap spacing is set apart from this and is not changed by it.
#[must_use]
pub fn grid_spacing_for(base: f64, distance: f64) -> f64 {
    let mut spacing = base;
    while distance / spacing > 100.0 {
        spacing *= 10.0;
    }
    while distance / spacing < 10.0 && spacing > base * 1e-3 {
        spacing /= 10.0;
    }
    spacing
}

impl Palette {
    /// The light theme's grid and axes laid over `background` instead of its own, for a light
    /// background of a display mode's own: white paper, or the Massing sky.
    #[must_use]
    pub const fn light_over(background: [f32; 3]) -> Self {
        Self {
            background,
            minor: over(background, [0.0; 3], 0.03),
            major: over(background, [0.0; 3], 0.07),
            x_axis: over(background, [0.80, 0.25, 0.22], 0.6),
            y_axis: over(background, [0.25, 0.62, 0.30], 0.6),
            ink: Self::LIGHT.ink,
        }
    }

    /// The same palette with its major grid lines in `colour` and its minor ones halfway between
    /// that and `background`, for a grid colour the user chose.
    #[must_use]
    pub const fn with_grid(self, colour: [f32; 3], background: [f32; 3]) -> Self {
        Self {
            major: colour,
            minor: over(background, colour, 0.5),
            ..self
        }
    }
}

/// The grid and axes of a plane as line segments, as Serpentine3D draws them: lines
/// `look.spacing` apart with a major one every `look.major_every`, 100 lines out each way, with
/// softened axes; measured from `origin`, as the scene they are drawn with
/// ([`crate::SceneParts::origin`]).
#[must_use]
pub fn grid_lines_in(plane: &CPlane, look: &GridLook, origin: Point) -> Vec<Vertex> {
    let on_plane = |u: f64, v: f64| {
        let along = |axis: usize| plane.origin[axis] + plane.x[axis] * u + plane.y[axis] * v;
        crate::narrow_from([along(0), along(1), along(2)], origin)
    };
    let palette = &look.palette;
    let every = look.major_every.max(1);
    let mut out = Vec::new();
    let reach = f64::from(GRID_REACH) * look.spacing;
    // Minor lines first, so the major ones draw over them where they meet.
    for major in [false, true] {
        for step in -GRID_REACH..=GRID_REACH {
            if step == 0 || (step % every == 0) != major {
                continue;
            }
            let colour = if major { palette.major } else { palette.minor };
            let at = f64::from(step) * look.spacing;
            grid_segment(&mut out, on_plane(at, -reach), on_plane(at, reach), colour);
            grid_segment(&mut out, on_plane(-reach, at), on_plane(reach, at), colour);
        }
    }
    grid_segment(
        &mut out,
        on_plane(-reach, 0.0),
        on_plane(reach, 0.0),
        palette.x_axis,
    );
    grid_segment(
        &mut out,
        on_plane(0.0, -reach),
        on_plane(0.0, reach),
        palette.y_axis,
    );
    out
}

impl Outlines {
    /// The same outlines with objects in the standard layer colour drawn in `ink` instead, so
    /// they read on a light background. Surfaces stay light, with their edges in `ink`: on a light
    /// background a solid is a pale thing with dark edges, as on paper, never a dark one.
    #[must_use]
    pub fn inked(mut self, ink: [f32; 3]) -> Self {
        let standard_face = if ink == STANDARD_INK {
            STANDARD_FACE_ON_DARK
        } else {
            STANDARD_FACE_ON_LIGHT
        };
        for colour in &mut self.colours {
            if *colour == STANDARD_INK {
                *colour = ink;
            }
        }
        for faces in &mut self.faces {
            if faces.colour == STANDARD_INK {
                faces.colour = standard_face;
            }
        }
        self.ink = Some(ink);
        self
    }

    /// The colour of the lines drawn from `faces`, its silhouette and its wires: its own, but the
    /// ink where the faces are shaded in the standard colour, as its edges are.
    pub(crate) fn line_colour(&self, faces: &crate::outlines::Faces) -> [f32; 3] {
        match self.ink {
            Some(ink)
                if [STANDARD_FACE_ON_DARK, STANDARD_FACE_ON_LIGHT].contains(&faces.colour) =>
            {
                ink
            }
            _ => faces.colour,
        }
    }
}

/// The standard layer colour, which objects take until their layer is given another.
pub const STANDARD_INK: [f32; 3] = curva_document::STANDARD_COLOUR;

/// What surfaces in the standard layer colour are shaded from, on a dark and on a light background.
/// Not colours to be seen: they are lighter than white, so that under Curva's light a plain solid's
/// three sides have the greys of the owner's drawing (`ui-frame.md` §3), while objects with a
/// colour of their own keep it.
const STANDARD_FACE_ON_DARK: [f32; 3] = [1.045, 1.065, 1.10];
const STANDARD_FACE_ON_LIGHT: [f32; 3] = [1.235, 1.25, 1.285];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_a_light_background_a_solid_is_light_with_dark_edges() {
        let mut document = curva_document::Document::default();
        let cube = curva_kernel::Body::cuboid([0.0; 3], [1.0; 3]).unwrap();
        document.add_body(cube);
        let ink = [0.1; 3];
        let drawn = Outlines::of(document.state()).inked(ink);
        assert!(drawn.colours.iter().all(|colour| *colour == ink));
        assert!(!drawn.faces.is_empty());
        for faces in &drawn.faces {
            assert!(faces.colour.iter().all(|part| *part > 0.8));
        }
    }

    /// A ball on paper was outlined in white, so it could not be seen on a sheet.
    #[test]
    fn on_paper_a_ball_is_outlined_in_ink_and_a_coloured_one_in_its_colour() {
        let mut document = curva_document::Document::default();
        let ball = curva_kernel::Body::sphere([0.0; 3], 1.0).unwrap();
        document.add_body(ball);
        let ink = [0.1; 3];
        let mut drawn = Outlines::of(document.state()).inked(ink);
        let outline = |drawn: &Outlines| {
            let turns = crate::turns::turns_of(drawn, &std::collections::HashMap::new(), [0.0; 3]);
            assert!(!turns.is_empty());
            turns[0].colour
        };
        assert_eq!(outline(&drawn), ink);
        drawn.faces[0].colour = [0.8, 0.2, 0.1];
        assert_eq!(outline(&drawn), [0.8, 0.2, 0.1]);
    }

    #[test]
    fn the_grid_spacing_follows_the_view_distance_in_powers_of_ten() {
        // The start view: 60 m away in a millimetre model gives 1 m lines.
        assert_eq!(grid_spacing_for(10.0, 60_000.0), 1_000.0);
        // Pulled back to 600 m, and to 6 km.
        assert_eq!(grid_spacing_for(10.0, 600_000.0), 10_000.0);
        assert_eq!(grid_spacing_for(10.0, 6_000_000.0), 100_000.0);
        // Zoomed in to 6 m: 0.1 m lines.
        assert_eq!(grid_spacing_for(10.0, 6_000.0), 100.0);
        // A metre model keeps its metre base.
        assert_eq!(grid_spacing_for(1.0, 60.0), 1.0);
        // Never finer than a thousandth of the base.
        assert_eq!(grid_spacing_for(10.0, 0.001), 0.01);
        // The reach always covers the distance.
        for exp in -2..9 {
            let distance = 10f64.powi(exp) * 3.0;
            let spacing = grid_spacing_for(10.0, distance);
            assert!(100.0 * spacing >= distance, "reach short at {distance}");
        }
    }

    #[test]
    fn a_spaced_grid_puts_its_lines_on_the_spacing_and_its_majors_where_asked() {
        let look = GridLook::new(Palette::DARK).spaced(10.0, 10);
        let lines = grid_lines_in(&CPlane::WORLD_XY, &look, [0.0; 3]);
        assert!(!lines.is_empty());
        for vertex in &lines {
            let [x, y, _] = vertex.position;
            assert!(x.abs() <= 1000.0 + 1e-3 && y.abs() <= 1000.0 + 1e-3);
            let on_line = |v: f32| (v / 10.0 - (v / 10.0).round()).abs() < 1e-4;
            assert!(on_line(x) || on_line(y), "{x}, {y} off the spacing");
            if vertex.colour == Palette::DARK.major {
                let on_major = |v: f32| (v / 100.0 - (v / 100.0).round()).abs() < 1e-4;
                assert!(on_major(x) || on_major(y));
            }
        }
    }

    #[test]
    fn a_chosen_grid_colour_makes_the_major_lines_and_softer_minor_ones() {
        let palette = Palette::DARK.with_grid([1.0, 0.0, 0.0], [0.0; 3]);
        assert_eq!(palette.major, [1.0, 0.0, 0.0]);
        assert_eq!(palette.minor, [0.5, 0.0, 0.0]);
        assert_eq!(palette.x_axis, Palette::DARK.x_axis);
    }
}
