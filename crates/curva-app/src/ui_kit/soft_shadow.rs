//! Shadows as the drawings have them: black that fades as a true blur does, only around what
//! casts it and never under it. egui fades its shadows evenly, which leaves them too dark halfway
//! out, and draws them behind the panel too. So the kit's frames ask for a plain egui shadow, and
//! just before a frame of the window is painted each is changed for the one made here.

use eframe::egui;
use std::collections::HashMap;

/// Changes egui's shadows for soft ones, in every frame of the window.
#[derive(Default)]
pub(crate) struct SoftShadows {
    /// How dark each point of a shadow is, from 0 to 1, for the shadows seen lately.
    known: HashMap<Cast, Vec<f32>>,
}

/// What a shadow looks like, in eighths of a point: the width, height and corners of what casts
/// it, how far it blurs, and how far right and down it lies.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Cast {
    size: [i32; 2],
    corner: i32,
    blur: i32,
    offset: [i32; 2],
}

const PARTS: f32 = 8.0;
/// Points along each corner of a ring, less one.
const CORNER: usize = 8;
/// Where the rings around the panel stand, from its edge to where nothing of the shadow is left.
const RINGS: [f32; 10] = [0.0, 0.06, 0.13, 0.21, 0.3, 0.4, 0.52, 0.66, 0.82, 1.0];
/// Under the panel's own edge, so that no line shows between it and its shadow.
const TUCKED: f32 = 0.5;
/// Shadows kept before starting afresh; a window has a dozen, more while panels slide.
const MOST_KNOWN: usize = 512;

impl egui::Plugin for SoftShadows {
    fn debug_name(&self) -> &'static str {
        "soft shadows"
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        for clipped in &mut output.shapes {
            self.soften(&mut clipped.shape);
        }
    }
}

impl SoftShadows {
    fn soften(&mut self, shape: &mut egui::Shape) {
        let egui::Shape::Vec(shapes) = shape else {
            return;
        };
        // A frame with a shadow is painted as two: the shadow, then the frame.
        if let [egui::Shape::Rect(shadow), egui::Shape::Rect(frame)] = shapes.as_slice()
            && shadow.blur_width > 0.0
        {
            shapes[0] = self.around(shadow, frame.rect);
            return;
        }
        for inner in shapes {
            self.soften(inner);
        }
    }

    /// The shadow asked for as `shadow`, around the panel at `rect`.
    fn around(&mut self, shadow: &egui::epaint::RectShape, rect: egui::Rect) -> egui::Shape {
        let eighths = |v: f32| (v * PARTS).round() as i32;
        let offset = shadow.rect.center() - rect.center();
        let cast = Cast {
            size: [eighths(rect.width()), eighths(rect.height())],
            corner: eighths(f32::from(shadow.corner_radius.nw).min(rect.size().min_elem() / 2.0)),
            blur: eighths(shadow.blur_width),
            offset: [eighths(offset.x), eighths(offset.y)],
        };
        if self.known.len() > MOST_KNOWN {
            self.known.clear();
        }
        let places = cast.places();
        let dark = self
            .known
            .entry(cast)
            .or_insert_with(|| places.iter().map(|at| cast.darkness(*at)).collect());
        let mut mesh = egui::Mesh::default();
        for (at, dark) in places.iter().zip(dark) {
            mesh.colored_vertex(rect.center() + *at, shadow.fill.gamma_multiply(*dark));
        }
        let around = 4 * (CORNER + 1);
        for ring in 0..RINGS.len() - 1 {
            for step in 0..around {
                let next = (step + 1) % around;
                let [a, b, c, d] = [
                    ring * around + step,
                    ring * around + next,
                    (ring + 1) * around + step,
                    (ring + 1) * around + next,
                ]
                .map(|index| index as u32);
                mesh.add_triangle(a, b, c);
                mesh.add_triangle(b, d, c);
            }
        }
        egui::Shape::mesh(mesh)
    }
}

impl Cast {
    fn half(self) -> egui::Vec2 {
        egui::vec2(self.size[0] as f32, self.size[1] as f32) / (2.0 * PARTS)
    }

    fn offset(self) -> egui::Vec2 {
        egui::vec2(self.offset[0] as f32, self.offset[1] as f32) / PARTS
    }

    fn corner(self) -> f32 {
        self.corner as f32 / PARTS
    }

    /// How far a blur spreads to one side: half of the width it is given by, as in CSS.
    fn spread(self) -> f32 {
        (self.blur as f32 / PARTS / 2.0).max(0.1)
    }

    /// The points of all rings, from the panel's middle.
    fn places(self) -> Vec<egui::Vec2> {
        let reach = 3.0 * self.spread() + self.offset().length() + TUCKED;
        let inner = self.half() - egui::Vec2::splat(self.corner());
        let mut places = Vec::with_capacity(RINGS.len() * 4 * (CORNER + 1));
        for ring in RINGS {
            let radius = (self.corner() - TUCKED + ring * reach).max(0.0);
            for quarter in 0..4 {
                let start = quarter as f32 * std::f32::consts::FRAC_PI_2;
                let middle = start + std::f32::consts::FRAC_PI_4;
                let corner = inner * egui::vec2(middle.cos().signum(), middle.sin().signum());
                for step in 0..=CORNER {
                    let turn = step as f32 / CORNER as f32 * std::f32::consts::FRAC_PI_2;
                    places.push(corner + radius * egui::Vec2::angled(start + turn));
                }
            }
        }
        places
    }

    /// How dark the shadow is at `at`, measured from the panel's middle: the blur of its rounded
    /// shape, worked out in level bands across it.
    fn darkness(self, at: egui::Vec2) -> f32 {
        const BANDS: usize = 5;
        let (half, corner, spread) = (self.half(), self.corner(), self.spread());
        let at = at - self.offset();
        let across = |half: f32| below((half - at.x) / spread) - below((-half - at.x) / spread);
        let level =
            |from: f32, to: f32| below((to - at.y) / spread) - below((from - at.y) / spread);
        let straight = half.y - corner;
        let mut dark = level(-straight, straight) * across(half.x);
        for band in 0..BANDS {
            let [from, to] = [band, band + 1].map(|edge| corner * edge as f32 / BANDS as f32);
            let up = f32::midpoint(from, to);
            let wide = half.x - corner + (corner * corner - up * up).max(0.0).sqrt();
            let both =
                level(straight + from, straight + to) + level(-straight - to, -straight - from);
            dark += both * across(wide);
        }
        dark.clamp(0.0, 1.0)
    }
}

/// The part of a normal spread that lies below `x`.
fn below(x: f32) -> f32 {
    // A close fit (Bowling and others, 2009), within 0.0002 of the true value.
    1.0 / (1.0 + (-(0.07056 * x * x * x + 1.5976 * x)).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: Cast = Cast {
        size: [360 * 8, 400 * 8],
        corner: 22 * 8,
        blur: 22 * 8,
        offset: [0, 6 * 8],
    };

    #[test]
    fn a_shadow_is_half_as_dark_where_its_edge_would_be_and_gone_further_out() {
        let edge = egui::vec2(0.0, 200.0 + 6.0);
        assert!((PANEL.darkness(edge) - 0.5).abs() < 0.01);
        // One spread further out a blur has 16 parts in 100 left; an even fade would have 25.
        assert!((PANEL.darkness(edge + egui::vec2(0.0, 11.0)) - 0.16).abs() < 0.01);
        assert!(PANEL.darkness(edge + egui::vec2(0.0, 33.0)) < 0.01);
    }

    #[test]
    fn nothing_of_it_lies_under_the_panel() {
        let places = PANEL.places();
        let inside = |at: &egui::Vec2| at.x.abs() < 178.0 && at.y.abs() < 178.0;
        assert!(!places.iter().any(inside));
    }

    #[test]
    fn a_frames_shadow_is_changed_and_the_rest_left() {
        let ctx = egui::Context::default();
        ctx.add_plugin(SoftShadows::default());
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            super::super::panel_frame().show(ui, |ui| ui.label("Panel"));
        });
        output.textures_delta.clear();
        let shadowed = output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Vec(shapes)
                if matches!(shapes.as_slice(), [egui::Shape::Mesh(_), egui::Shape::Rect(_)]))
        });
        assert!(shadowed, "the panel's shadow is a soft one");
    }
}
