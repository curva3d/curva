//! Icons for the panels, shown in a panel's title row in place of the names when its tabs are too
//! many to name (owner, 25 November 2026): solid shapes with thick strokes, larger than the
//! command icons and unlike their thin line drawings, so a panel's tab never looks like a
//! command's button.

use crate::layout::Piece;
use eframe::egui::{self, Color32, Pos2, Stroke};

/// The box every panel icon is drawn in.
const BOX: f32 = 20.0;
/// The stroke's width, in the box's units: twice a command icon's.
const STROKE: f32 = 2.6;
/// The stroke's width of an icon in the top row, finer, as the row holds words too.
const BAR_STROKE: f32 = 1.9;

/// Draws in a 20-unit box scaled into a rectangle.
pub(crate) struct Ink<'a> {
    painter: &'a egui::Painter,
    rect: egui::Rect,
    colour: Color32,
    stroke: f32,
}

impl Ink<'_> {
    fn scale(&self) -> f32 {
        self.rect.width().min(self.rect.height()) / BOX
    }

    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        let scale = self.scale();
        self.rect.center() + egui::vec2((x - BOX / 2.0) * scale, (y - BOX / 2.0) * scale)
    }

    fn stroke(&self) -> Stroke {
        Stroke::new(self.stroke * self.scale(), self.colour)
    }

    fn fill(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|p| self.at(*p)).collect();
        self.painter.add(egui::Shape::convex_polygon(
            points,
            self.colour,
            Stroke::NONE,
        ));
    }

    fn outline(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|p| self.at(*p)).collect();
        self.painter
            .add(egui::Shape::closed_line(points, self.stroke()));
    }

    fn line(&self, a: (f32, f32), b: (f32, f32)) {
        self.painter
            .line_segment([self.at(a), self.at(b)], self.stroke());
    }

    fn block(&self, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) {
        let scale = self.scale();
        self.painter.rect_filled(
            egui::Rect::from_two_pos(self.at((x0, y0)), self.at((x1, y1))),
            1.5 * scale,
            self.colour,
        );
    }

    fn frame(&self, (x0, y0): (f32, f32), (x1, y1): (f32, f32)) {
        let scale = self.scale();
        self.painter.rect_stroke(
            egui::Rect::from_two_pos(self.at((x0, y0)), self.at((x1, y1))),
            2.0 * scale,
            self.stroke(),
            egui::StrokeKind::Middle,
        );
    }

    fn dot(&self, at: (f32, f32), radius: f32) {
        self.painter
            .circle_filled(self.at(at), radius * self.scale(), self.colour);
    }

    fn ring(&self, at: (f32, f32), radius: f32) {
        self.painter
            .circle_stroke(self.at(at), radius * self.scale(), self.stroke());
    }
}

/// Draws a panel's icon.
pub(crate) type PanelIcon = fn(&Ink<'_>);

/// Draws `piece`'s icon, the one the list of panels names, in `rect`, in `colour`.
pub(crate) fn panel_icon(painter: &egui::Painter, rect: egui::Rect, piece: Piece, colour: Color32) {
    (piece.entry().icon)(&Ink {
        painter,
        rect,
        colour,
        stroke: STROKE,
    });
}

/// Draws an icon of the top row in `rect`, in `colour`.
pub(crate) fn bar_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    icon: PanelIcon,
    colour: Color32,
) {
    icon(&Ink {
        painter,
        rect,
        colour,
        stroke: BAR_STROKE,
    });
}

/// Four blocks: the buttons of the operations.
pub(crate) fn command_tabs(ink: &Ink<'_>) {
    ink.block((2.0, 2.0), (9.0, 9.0));
    ink.block((11.0, 2.0), (18.0, 9.0));
    ink.block((2.0, 11.0), (9.0, 18.0));
    ink.block((11.0, 11.0), (18.0, 18.0));
}

/// Two sheets stacked, the top one solid.
pub(crate) fn layers(ink: &Ink<'_>) {
    ink.outline(&[(10.0, 9.0), (19.0, 13.5), (10.0, 18.0), (1.0, 13.5)]);
    ink.fill(&[(10.0, 2.0), (19.0, 6.5), (10.0, 11.0), (1.0, 6.5)]);
}

/// Three sliders.
pub(crate) fn properties(ink: &Ink<'_>) {
    for (y, knob) in [(4.0, 13.0), (10.0, 6.0), (16.0, 11.0)] {
        ink.line((2.0, y), (18.0, y));
        ink.dot((knob, y), 2.8);
    }
}

/// A prompt: a chevron and a line.
pub(crate) fn command(ink: &Ink<'_>) {
    ink.painter.add(egui::Shape::line(
        vec![ink.at((3.0, 5.0)), ink.at((9.0, 10.0)), ink.at((3.0, 15.0))],
        ink.stroke(),
    ));
    ink.block((11.0, 14.0), (18.0, 17.0));
}

/// A four-pointed spark.
pub(crate) fn agent(ink: &Ink<'_>) {
    ink.fill(&[
        (10.0, 1.0),
        (12.5, 7.5),
        (19.0, 10.0),
        (12.5, 12.5),
        (10.0, 19.0),
        (7.5, 12.5),
        (1.0, 10.0),
        (7.5, 7.5),
    ]);
}

/// A screen on its stand.
pub(crate) fn display(ink: &Ink<'_>) {
    ink.frame((2.0, 3.0), (18.0, 13.0));
    ink.block((8.0, 15.0), (12.0, 16.5));
    ink.block((5.0, 16.5), (15.0, 18.0));
}

/// A target: where the pointer is.
pub(crate) fn status(ink: &Ink<'_>) {
    ink.ring((10.0, 10.0), 6.0);
    ink.dot((10.0, 10.0), 2.4);
    ink.line((10.0, 0.5), (10.0, 4.0));
    ink.line((10.0, 16.0), (10.0, 19.5));
    ink.line((0.5, 10.0), (4.0, 10.0));
    ink.line((16.0, 10.0), (19.5, 10.0));
}

/// A magnet, as what points catch on.
pub(crate) fn aids(ink: &Ink<'_>) {
    ink.line((4.0, 3.0), (4.0, 10.0));
    ink.line((16.0, 3.0), (16.0, 10.0));
    let arc: Vec<(f32, f32)> = (0..=8)
        .map(|k| {
            let angle = k as f32 * std::f32::consts::PI / 8.0;
            (10.0 - 6.0 * angle.cos(), 10.0 + 6.0 * angle.sin())
        })
        .collect();
    for pair in arc.windows(2) {
        ink.line(pair[0], pair[1]);
    }
    ink.line((2.2, 6.0), (5.8, 6.0));
    ink.line((14.2, 6.0), (17.8, 6.0));
}

/// A cog: a ring with teeth.
pub(crate) fn settings(ink: &Ink<'_>) {
    ink.ring((10.0, 10.0), 5.5);
    for k in 0..8 {
        let angle = k as f32 * std::f32::consts::TAU / 8.0;
        let (s, c) = angle.sin_cos();
        ink.line(
            (10.0 + 6.0 * c, 10.0 + 6.0 * s),
            (10.0 + 9.0 * c, 10.0 + 9.0 * s),
        );
    }
}

/// A cube, its top solid.
pub(crate) fn blocks(ink: &Ink<'_>) {
    ink.fill(&[(10.0, 1.5), (18.0, 5.5), (10.0, 9.5), (2.0, 5.5)]);
    ink.outline(&[
        (2.0, 5.5),
        (10.0, 9.5),
        (18.0, 5.5),
        (18.0, 14.5),
        (10.0, 18.5),
        (2.0, 14.5),
    ]);
    ink.line((10.0, 9.5), (10.0, 18.5));
}

/// A sheet with a drawing frame on it.
pub(crate) fn layouts(ink: &Ink<'_>) {
    ink.frame((2.0, 4.0), (18.0, 16.0));
    ink.block((5.0, 7.0), (12.0, 13.0));
    ink.block((13.5, 11.0), (15.5, 13.0));
}

/// A dimension: a line between two ticks, with a solid A above.
pub(crate) fn annotation_styles(ink: &Ink<'_>) {
    ink.fill(&[(10.0, 1.5), (14.5, 11.0), (5.5, 11.0)]);
    ink.line((2.0, 15.5), (18.0, 15.5));
    ink.line((2.0, 12.5), (2.0, 18.5));
    ink.line((18.0, 12.5), (18.0, 18.5));
}

/// A printer: its body solid, the sheet coming out.
pub(crate) fn print(ink: &Ink<'_>) {
    ink.frame((6.0, 2.0), (14.0, 7.0));
    ink.block((2.0, 7.0), (18.0, 14.0));
    ink.frame((6.0, 12.0), (14.0, 18.5));
}

/// A note with lines.
pub(crate) fn notes(ink: &Ink<'_>) {
    ink.frame((3.0, 2.0), (17.0, 18.0));
    for y in [7.0, 10.5, 14.0] {
        ink.line((6.0, y), (14.0, y));
    }
}

/// Three floors.
pub(crate) fn levels(ink: &Ink<'_>) {
    for y in [5.0, 10.0, 15.0] {
        ink.line((3.0, y), (17.0, y));
    }
}

/// A build-up: layers side by side, the middle one thick.
pub(crate) fn object_styles(ink: &Ink<'_>) {
    for x in [3.0, 6.0, 13.0, 17.0] {
        ink.line((x, 4.0), (x, 16.0));
    }
    ink.line((3.0, 4.0), (17.0, 4.0));
    ink.line((3.0, 16.0), (17.0, 16.0));
}

/// Three swatches.
pub(crate) fn styles(ink: &Ink<'_>) {
    ink.dot((6.0, 7.0), 4.0);
    ink.ring((14.0, 7.0), 3.5);
    ink.dot((10.0, 14.5), 4.0);
}

/// An eye's outline with its iris, for the saved views.
pub(crate) fn views(ink: &Ink<'_>) {
    ink.outline(&[
        (1.5, 10.0),
        (5.5, 5.5),
        (10.0, 4.0),
        (14.5, 5.5),
        (18.5, 10.0),
        (14.5, 14.5),
        (10.0, 16.0),
        (5.5, 14.5),
    ]);
    ink.dot((10.0, 10.0), 2.8);
}

/// A padlock, closed.
pub(crate) fn locked(ink: &Ink<'_>) {
    ink.block((4.0, 9.0), (16.0, 17.5));
    for (a, b) in [
        ((6.5, 9.0), (6.5, 5.0)),
        ((6.5, 5.0), (8.5, 2.5)),
        ((8.5, 2.5), (11.5, 2.5)),
        ((11.5, 2.5), (13.5, 5.0)),
        ((13.5, 5.0), (13.5, 9.0)),
    ] {
        ink.line(a, b);
    }
}

/// A folder.
pub(crate) fn folder(ink: &Ink<'_>) {
    ink.outline(&[
        (1.5, 4.0),
        (7.5, 4.0),
        (9.5, 6.5),
        (18.5, 6.5),
        (18.5, 16.5),
        (1.5, 16.5),
    ]);
}

/// Two sheets, one over the other, for a folder that makes a view for each level.
pub(crate) fn clone_folder(ink: &Ink<'_>) {
    ink.frame((6.5, 6.5), (18.0, 18.0));
    for (a, b) in [
        ((3.5, 13.5), (2.0, 13.5)),
        ((2.0, 13.5), (2.0, 2.0)),
        ((2.0, 2.0), (13.5, 2.0)),
        ((13.5, 2.0), (13.5, 3.5)),
    ] {
        ink.line(a, b);
    }
}

/// A building cut through, for a section.
pub(crate) fn section_view(ink: &Ink<'_>) {
    ink.outline(&[
        (3.0, 17.0),
        (3.0, 7.5),
        (10.0, 3.0),
        (17.0, 7.5),
        (17.0, 17.0),
    ]);
    ink.line((3.0, 11.5), (17.0, 11.5));
    ink.line((1.0, 17.0), (19.0, 17.0));
}

/// A magnifying glass, for Search.
pub(crate) fn search(ink: &Ink<'_>) {
    ink.ring((8.5, 8.5), 6.0);
    ink.line((13.0, 13.0), (18.0, 18.0));
}

/// A four-pointed spark in outline, for the assistant in the top row.
pub(crate) fn spark(ink: &Ink<'_>) {
    ink.outline(&[
        (10.0, 1.5),
        (12.2, 7.8),
        (18.5, 10.0),
        (12.2, 12.2),
        (10.0, 18.5),
        (7.8, 12.2),
        (1.5, 10.0),
        (7.8, 7.8),
    ]);
}

/// Panels arranged in a window, for Workspaces.
pub(crate) fn workspaces(ink: &Ink<'_>) {
    ink.frame((2.0, 2.0), (8.0, 11.0));
    ink.frame((12.0, 2.0), (18.0, 7.0));
    ink.frame((2.0, 15.0), (8.0, 18.0));
    ink.frame((12.0, 11.0), (18.0, 18.0));
}

/// A key with its cap, for Shortcuts.
pub(crate) fn keys(ink: &Ink<'_>) {
    ink.frame((2.0, 2.0), (18.0, 18.0));
    ink.line((7.5, 5.5), (7.5, 14.5));
    ink.line((12.5, 5.5), (7.5, 10.5));
    ink.line((9.5, 8.8), (12.5, 14.5));
}

/// A letter i in a ring, for About.
pub(crate) fn about(ink: &Ink<'_>) {
    ink.ring((10.0, 10.0), 8.0);
    ink.line((10.0, 9.0), (10.0, 14.5));
    ink.block((9.1, 5.2), (10.9, 7.0));
}

/// A cube with an arrow turning under it, for Orbit.
pub(crate) fn orbit(ink: &Ink<'_>) {
    ink.outline(&[
        (10.0, 1.0),
        (15.5, 4.0),
        (15.5, 9.5),
        (10.0, 12.5),
        (4.5, 9.5),
        (4.5, 4.0),
    ]);
    ink.line((4.5, 4.0), (10.0, 7.0));
    ink.line((15.5, 4.0), (10.0, 7.0));
    ink.line((10.0, 7.0), (10.0, 12.5));
    for (a, b) in [
        ((1.5, 12.0), (4.0, 15.5)),
        ((4.0, 15.5), (10.0, 17.0)),
        ((10.0, 17.0), (16.0, 15.5)),
        ((16.0, 15.5), (18.5, 12.0)),
        ((18.5, 12.0), (19.0, 15.5)),
        ((18.5, 12.0), (15.0, 12.5)),
    ] {
        ink.line(a, b);
    }
}

/// A frame's four corners round a square, for Zoom extents.
pub(crate) fn extents(ink: &Ink<'_>) {
    for (x, dx) in [(2.0, 5.0), (18.0, -5.0)] {
        for (y, dy) in [(2.0, 5.0), (18.0, -5.0)] {
            ink.line((x, y), (x + dx, y));
            ink.line((x, y), (x, y + dy));
        }
    }
    ink.outline(&[(7.0, 7.0), (13.0, 7.0), (13.0, 13.0), (7.0, 13.0)]);
}

/// The window's four corners, round, for the Focus view.
pub(crate) fn focus(ink: &Ink<'_>) {
    for (x, dx) in [(2.5, 1.0), (17.5, -1.0)] {
        for (y, dy) in [(2.5, 1.0), (17.5, -1.0)] {
            ink.line((x + 5.0 * dx, y), (x + 2.0 * dx, y));
            ink.line((x + 2.0 * dx, y), (x + 0.6 * dx, y + 0.6 * dy));
            ink.line((x + 0.6 * dx, y + 0.6 * dy), (x, y + 2.0 * dy));
            ink.line((x, y + 2.0 * dy), (x, y + 5.0 * dy));
        }
    }
}

/// A house, for the view as it started.
pub(crate) fn home(ink: &Ink<'_>) {
    ink.line((1.5, 10.0), (10.0, 2.5));
    ink.line((10.0, 2.5), (18.5, 10.0));
    for (a, b) in [
        ((4.0, 8.5), (4.0, 17.5)),
        ((4.0, 17.5), (16.0, 17.5)),
        ((16.0, 17.5), (16.0, 8.5)),
        ((8.0, 17.5), (8.0, 12.0)),
        ((8.0, 12.0), (12.0, 12.0)),
        ((12.0, 12.0), (12.0, 17.5)),
    ] {
        ink.line(a, b);
    }
}

/// Three dots, for what did not fit.
pub(crate) fn dots(ink: &Ink<'_>) {
    for x in [4.0, 10.0, 16.0] {
        ink.dot((x, 10.0), 1.6);
    }
}

/// A cube, for a view of the model in depth.
pub(crate) fn solid_view(ink: &Ink<'_>) {
    ink.outline(&[
        (10.0, 2.0),
        (17.0, 6.0),
        (17.0, 14.0),
        (10.0, 18.0),
        (3.0, 14.0),
        (3.0, 6.0),
    ]);
    ink.line((3.0, 6.0), (10.0, 10.0));
    ink.line((17.0, 6.0), (10.0, 10.0));
    ink.line((10.0, 10.0), (10.0, 18.0));
}

/// A plan's walls, for a view of the model without depth.
pub(crate) fn flat_view(ink: &Ink<'_>) {
    ink.outline(&[(3.0, 3.0), (17.0, 3.0), (17.0, 17.0), (3.0, 17.0)]);
    ink.line((10.0, 3.0), (10.0, 9.0));
    ink.line((3.0, 11.0), (7.0, 11.0));
}

/// A frame halved, for two views side by side.
pub(crate) fn two_views(ink: &Ink<'_>) {
    ink.outline(&[(2.5, 4.0), (17.5, 4.0), (17.5, 16.0), (2.5, 16.0)]);
    ink.line((10.0, 4.0), (10.0, 16.0));
}

/// A plus, for opening another.
pub(crate) fn plus(ink: &Ink<'_>) {
    ink.line((10.0, 3.5), (10.0, 16.5));
    ink.line((3.5, 10.0), (16.5, 10.0));
}

/// A cross, for closing.
pub(crate) fn cross(ink: &Ink<'_>) {
    ink.line((4.0, 4.0), (16.0, 16.0));
    ink.line((16.0, 4.0), (4.0, 16.0));
}

/// A drawing pin, for keeping something open.
pub(crate) fn pin(ink: &Ink<'_>) {
    ink.line((5.5, 2.0), (14.5, 2.0));
    ink.line((7.5, 2.0), (7.0, 9.0));
    ink.line((12.5, 2.0), (13.0, 9.0));
    ink.line((4.0, 11.5), (16.0, 11.5));
    ink.line((7.0, 9.0), (4.0, 11.5));
    ink.line((13.0, 9.0), (16.0, 11.5));
    ink.line((10.0, 11.5), (10.0, 18.5));
}
