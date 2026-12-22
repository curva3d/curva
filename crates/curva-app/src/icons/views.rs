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

/// The construction plane's icon: a plane with the saved mark NamedView has.
fn cplane_icon(pen: &Pen<'_>) {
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

/// The import and export icons: a folder, with a Rhino file going into it or out of it.
fn transfer_icon(pen: &Pen<'_>, key: &str) {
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

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn views_2(pen: &Pen<'_>, key: &str) -> bool {
    let thin = |w: f32| pen.width(w);
    match key {
        // NamedCPlane: the construction plane, with the saved mark NamedView has.
        "namedcplane" => cplane_icon(pen),
        // Import, Export, ExportSelected: a folder, a Rhino file going into it or out of it.
        "import" | "export" | "exportselected" => transfer_icon(pen, key),
        // Three saved views stacked, the one on top filled: the Views command.
        "views" => {
            pen.rect(3.0, 3.0, 16.0, 4.5);
            pen.rect(3.0, 9.5, 16.0, 4.5);
            pen.rect(3.0, 16.0, 16.0, 4.5);
            pen.filled(
                &[(3.0, 3.0), (19.0, 3.0), (19.0, 7.5), (3.0, 7.5)],
                pen.stroke().color.gamma_multiply(0.6),
            );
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
        "plan" => {
            pen.rect(4.0, 4.0, 14.0, 14.0);
            pen.line_in((4.0, 11.0), (18.0, 11.0), thin(1.0));
            pen.line_in((11.0, 4.0), (11.0, 18.0), thin(1.0));
            pen.arrow((11.0, 1.0), (11.0, 8.0));
        }
        _ => return false,
    }
    true
}

/// The icons of the panels a command opens: Views and Styles.
pub(super) fn views_3(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        // Three views in a list, one of them picked: the Views panel.
        "views" => {
            pen.filled(&[(3.0, 3.0), (8.0, 3.0), (8.0, 8.0), (3.0, 8.0)], pen.ink);
            pen.rect(3.0, 11.0, 5.0, 5.0);
            for y in [5.5, 13.5] {
                pen.line((11.0, y), (19.0, y));
            }
            pen.line((3.0, 19.5), (19.0, 19.5));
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
        _ => return false,
    }
    true
}
