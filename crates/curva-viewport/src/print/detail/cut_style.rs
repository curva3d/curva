//! The cut and above-cut look of a plan, taken from a view's style, so the screen and the paper agree.

/// The cut lines' width and colour from a view's style, for a plan on screen (live-plans spec §1), so
/// the screen and the PDF can take them from the same style. `None` keeps the paper weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutStyle {
    /// The cut lines' width, in millimetres on the page.
    pub width: f64,
    /// The cut lines' colour, as the screen draws it.
    pub colour: [f32; 3],
    /// What lies above the cut: not drawn, dashed or solid (the view's `Above` setting).
    pub above: curva_document::style::Above,
    /// The colour of what lies above the cut, as the screen draws it.
    pub above_colour: [f32; 3],
    /// Whether walls on the storey above the cut show, with the look of `above`. Walls are off by
    /// default, so a view that does not say reads as off (the built-in styles set `Hide`).
    pub walls_above: curva_document::style::Above,
}

impl CutStyle {
    /// The cut style of a view's style. The screen and every PDF of that view both take it from here,
    /// so they cannot drift apart.
    #[must_use]
    pub fn of_view(style: &curva_document::style::ViewStyle) -> Self {
        let [red, green, blue] = style.drawings.cut.colour.0;
        Self {
            width: f64::from(style.drawings.cut.width),
            colour: [f32::from(red), f32::from(green), f32::from(blue)].map(|part| part / 255.0),
            above: style.drawings.above,
            above_colour: style.drawings.above_colour.to_f32(),
            walls_above: style.drawings.walls_above,
        }
    }

    /// The plan style a sheet's detail follows until it links to a saved view: the built-in Wireframe
    /// style's plan settings (what lies above the cut is dashed).
    #[must_use]
    pub fn plan_default() -> Option<Self> {
        curva_document::style::ViewStyle::built_in("Wireframe")
            .as_ref()
            .map(Self::of_view)
    }

    /// The cut style of an optional view: `None` where there is no view, which keeps the paper weights.
    /// A sheet's detail passes its view here once details have one, so connecting it is one line.
    #[must_use]
    pub fn for_view(view: Option<&curva_document::style::ViewStyle>) -> Option<Self> {
        view.map(Self::of_view)
    }
}
