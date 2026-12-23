//! Icons: views.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn views_1(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "zoom" => pen.magnifier(),
        // A view with what it shows sliding both ways.
        "pan" => {
            pen.rect(2.5, 4.5, 17.0, 13.0);
            pen.line_in((6.0, 11.0), (16.0, 11.0), pen.stroke());
            pen.arrow_head((6.0, 11.0), (16.0, 11.0), pen.stroke());
            pen.arrow_head((16.0, 11.0), (6.0, 11.0), pen.stroke());
        }
        "zoomextents" => {
            pen.magnifier();
            for (a, b, c) in [
                ((5.0, 7.0), (5.0, 5.0), (7.0, 5.0)),
                ((12.0, 5.0), (12.0, 5.0), (12.0, 7.0)),
            ] {
                pen.path_in(&[a, b, c], false, pen.stroke());
            }
        }
        "zoomselected" => {
            pen.magnifier();
            if let Some(painter) = pen.painter {
                painter.circle_filled(pen.at((8.5, 8.5)), 2.4 * pen.scale(), pen.ink);
            }
        }
        "4view" => {
            for (x, y) in [(3.0, 3.0), (12.0, 3.0), (3.0, 12.0), (12.0, 12.0)] {
                pen.rect(x, y, 7.0, 7.0);
            }
        }
        "top" | "front" | "right" => {
            pen.rect(3.0, 3.0, 16.0, 16.0);
            match key {
                "top" => pen.dot(11.0, 11.0),
                "front" => pen.line_in((3.0, 14.0), (19.0, 14.0), pen.stroke()),
                _ => pen.line_in((14.0, 3.0), (14.0, 19.0), pen.stroke()),
            }
        }
        "perspective" => {
            pen.path(&[(6.0, 6.0), (16.0, 6.0), (20.0, 18.0), (2.0, 18.0)], true);
            pen.line_in(
                (11.0, 6.0),
                (11.0, 18.0),
                Stroke::new(1.0 * pen.scale(), pen.ink),
            );
            pen.line_in(
                (4.5, 12.0),
                (17.5, 12.0),
                Stroke::new(1.0 * pen.scale(), pen.ink),
            );
        }
        "cplane" => {
            pen.path(&[(2.0, 15.0), (8.0, 9.0), (20.0, 9.0), (14.0, 15.0)], true);
            pen.line_in(
                (11.0, 12.0),
                (17.0, 12.0),
                Stroke::new(1.5 * pen.scale(), theme::ICON_X_AXIS),
            );
            pen.line_in(
                (11.0, 12.0),
                (11.0, 3.0),
                Stroke::new(1.5 * pen.scale(), theme::ICON_Z_AXIS),
            );
        }
        _ => return false,
    }
    true
}

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn views_2(pen: &Pen<'_>, key: &str) -> bool {
    let thin = |w: f32| pen.width(w);
    match key {
        // NamedCPlane: the construction plane, with the saved mark NamedView has.
        "namedcplane" => {
            pen.path(&[(2.0, 15.0), (8.0, 9.0), (20.0, 9.0), (14.0, 15.0)], true);
            pen.line_in(
                (11.0, 12.0),
                (17.0, 12.0),
                Stroke::new(1.5 * pen.scale(), theme::ICON_X_AXIS),
            );
            pen.line_in(
                (11.0, 12.0),
                (11.0, 3.0),
                Stroke::new(1.5 * pen.scale(), theme::ICON_Z_AXIS),
            );
            pen.dot(17.0, 4.0);
        }
        // Import, Export, ExportSelected: a folder, a Rhino file going into it or out of it.
        "import" | "export" | "exportselected" => {
            pen.path(
                &[
                    (2.0, 8.0),
                    (7.0, 8.0),
                    (9.0, 10.0),
                    (17.0, 10.0),
                    (17.0, 20.0),
                    (2.0, 20.0),
                ],
                true,
            );
            if key == "import" {
                pen.line_in((14.0, 2.0), (14.0, 13.0), pen.stroke());
                pen.arrow_head((14.0, 14.0), (14.0, 9.0), pen.stroke());
            } else {
                pen.line_in((14.0, 14.0), (14.0, 3.0), pen.stroke());
                pen.arrow_head((14.0, 2.0), (14.0, 7.0), pen.stroke());
            }
            if key == "exportselected" {
                pen.dot(6.0, 15.0);
            }
        }
        "namedview" | "undoview" | "redoview" => {
            pen.camera();
            match key {
                "undoview" => pen.arrow_head((3.0, 4.0), (8.0, 4.0), pen.stroke()),
                "redoview" => pen.arrow_head((19.0, 4.0), (14.0, 4.0), pen.stroke()),
                _ => pen.dot(9.0, 12.5),
            }
        }
        "setdisplaymode" => {
            pen.rect(3.0, 3.0, 16.0, 16.0);
            pen.filled(
                &[(3.0, 3.0), (19.0, 3.0), (3.0, 19.0)],
                pen.ink.gamma_multiply(0.6),
            );
        }
        // Two styles, one over the other, the front one half lit: the Style panel.
        "styles" => {
            pen.rect(3.0, 7.0, 12.0, 12.0);
            pen.rect(7.0, 3.0, 12.0, 12.0);
            pen.filled(
                &[(7.0, 3.0), (19.0, 3.0), (7.0, 15.0)],
                pen.ink.gamma_multiply(0.6),
            );
        }
        "plan" => {
            pen.rect(4.0, 4.0, 14.0, 14.0);
            pen.line_in((4.0, 11.0), (18.0, 11.0), thin(1.0));
            pen.line_in((11.0, 4.0), (11.0, 18.0), thin(1.0));
            pen.arrow((11.0, 1.0), (11.0, 8.0));
        }
        _ => return section_icons(pen, key),
    }
    true
}

/// The section line icons: the line, and the jogs that step it.
fn section_icons(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        // SectionAddJog: a line that steps across itself, with the step marked by an arrow.
        "sectionaddjog" => {
            pen.line((2.0, 16.0), (9.0, 16.0));
            pen.line((9.0, 16.0), (9.0, 8.0));
            pen.line((9.0, 8.0), (20.0, 8.0));
            pen.line((16.0, 5.0), (20.0, 8.0));
            pen.line((16.0, 11.0), (20.0, 8.0));
        }
        // SectionRemoveJog: the same line with its step taken out.
        "sectionremovejog" => {
            pen.line((2.0, 12.0), (20.0, 12.0));
            pen.line((5.0, 9.0), (11.0, 15.0));
            pen.line((11.0, 9.0), (5.0, 15.0));
        }
        // SectionLine: a line with its arrowhead, as the section line is drawn.
        "sectionline" => {
            pen.line((2.0, 12.0), (20.0, 12.0));
            pen.line((15.0, 8.0), (20.0, 12.0));
            pen.line((15.0, 16.0), (20.0, 12.0));
        }
        _ => return false,
    }
    true
}
