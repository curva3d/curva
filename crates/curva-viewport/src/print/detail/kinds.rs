//! The looks of the plan's lines by kind: below the cut thinner, above it dashed (`LineKind`).

use super::{CutStyle, Style, plan::AboveChoice};

/// The looks of a plan's lines below the cut (half a cut's width) and above it (dashed).
pub(super) fn kind_looks(style: &Style, cut_width: f64, layer_width: f64) -> (Style, Style) {
    let below = Style {
        colour: style.colour,
        width: cut_width * BELOW_WIDTH,
        dashes: style.dashes.clone(),
    };
    let above = Style {
        colour: style.colour,
        width: layer_width,
        dashes: ABOVE_DASHES.to_vec(),
    };
    (below, above)
}

/// The share of a cut's width a line seen below the cut prints at.
pub(super) const BELOW_WIDTH: f64 = 0.5;

/// The dashes of a line above the cut, in millimetres on the page: a dash, then a gap.
pub(super) const ABOVE_DASHES: [f64; 2] = [2.0, 1.0];

/// How the lines above the cut draw: the object's own choice (overhead, always dashed) or the view
/// style's (hidden, dashed or solid). `None` when they are not drawn.
pub(super) fn above_group(
    choice: AboveChoice,
    cut: Option<CutStyle>,
    style: &Style,
    layer_look: &Style,
) -> Option<Style> {
    use curva_document::style::Above;
    let above_style = cut.map_or(Above::Dashed, |cut| cut.above);
    match (choice, above_style) {
        (AboveChoice::Overhead, _) | (AboveChoice::ByStyle, Above::Dashed) => {
            Some(kind_looks(style, 0.0, layer_look.width).1)
        }
        (AboveChoice::ByStyle, Above::Solid) => Some(Style {
            colour: style.colour,
            width: layer_look.width,
            dashes: Vec::new(),
        }),
        (AboveChoice::ByStyle, Above::Hide) => None,
    }
}

#[cfg(test)]
mod above_tests {
    use super::*;
    use curva_document::style::Above;

    fn looks() -> (Style, Style) {
        let style = Style {
            colour: [0.0; 3],
            width: 0.25,
            dashes: Vec::new(),
        };
        let layer = Style {
            colour: [0.0; 3],
            width: 0.18,
            dashes: Vec::new(),
        };
        (style, layer)
    }

    #[test]
    fn the_style_decides_above_the_cut_unless_the_object_says_overhead() {
        let (style, layer) = looks();
        let cut = |above| {
            Some(CutStyle {
                above,
                width: 0.35,
                colour: [0.0; 3],
                above_colour: [0.0; 3],
                walls_above: curva_document::style::Above::Hide,
            })
        };
        let by = AboveChoice::ByStyle;
        assert!(above_group(by, cut(Above::Hide), &style, &layer).is_none());
        assert_eq!(
            above_group(by, cut(Above::Solid), &style, &layer)
                .unwrap()
                .dashes,
            Vec::<f64>::new()
        );
        assert_eq!(
            above_group(by, cut(Above::Dashed), &style, &layer)
                .unwrap()
                .dashes,
            ABOVE_DASHES.to_vec()
        );
        // Overhead is dashed even when the style hides or solids.
        let over = AboveChoice::Overhead;
        assert_eq!(
            above_group(over, cut(Above::Hide), &style, &layer)
                .unwrap()
                .dashes,
            ABOVE_DASHES.to_vec()
        );
        assert_eq!(
            above_group(over, cut(Above::Solid), &style, &layer)
                .unwrap()
                .dashes,
            ABOVE_DASHES.to_vec()
        );
        // No view: dashed, as the default style.
        assert_eq!(
            above_group(by, None, &style, &layer).unwrap().dashes,
            ABOVE_DASHES.to_vec()
        );
    }
}
