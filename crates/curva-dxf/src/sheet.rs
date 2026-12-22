//! A sheet as plain data, for the DXF and DWG writers to draw on paper: a layout's name and paper
//! size, and its marks. Nothing here knows of pages, documents or the viewport; whatever makes a
//! sheet fills these in. Every length is in millimetres on the paper, and every point is on the
//! paper's plane, with the origin at its lower left corner.

/// A sheet: a DXF layout of `width_mm` by `height_mm`, drawn with `marks` in the order given.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    /// The layout's name, as the drawing's layout tab shows it.
    pub name: String,
    /// The paper's width and height, in millimetres.
    pub width_mm: f64,
    pub height_mm: f64,
    /// What is drawn, in order.
    pub marks: Vec<SheetMark>,
}

/// One thing drawn on a sheet.
#[derive(Clone, Debug, PartialEq)]
pub enum SheetMark {
    /// A line through `points`, closed back to its first point when `closed`.
    Line(SheetLine),
    /// A filled area: its loops, with holes inside the outer loop.
    Fill(SheetFill),
    /// A line of text.
    Text(SheetText),
}

/// A line: its points in millimetres, its width and dash pattern in millimetres, its colour, and
/// the layer it is drawn on.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetLine {
    pub points: Vec<[f64; 2]>,
    pub closed: bool,
    /// The line's width in millimetres; `0.0` is a hairline, the thinnest the device can draw.
    pub width_mm: f64,
    /// The dash pattern in millimetres, dashes positive and gaps negative; empty is solid.
    pub dashes_mm: Vec<f64>,
    pub colour: [u8; 3],
    pub layer: String,
}

/// A filled area: the loops of its outline, the first the outer edge and the rest holes, its
/// colour, how it is filled, and the layer it is drawn on.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetFill {
    pub loops: Vec<Vec<[f64; 2]>>,
    pub colour: [u8; 3],
    pub pattern: FillPattern,
    pub layer: String,
}

/// How a fill is filled.
#[derive(Clone, Debug, PartialEq)]
pub enum FillPattern {
    /// Solid, in the fill's colour.
    Solid,
    /// A named line pattern, such as a hatch from a style, at `scale` times its own size and turned
    /// `angle_deg` degrees counter-clockwise.
    Hatch {
        name: String,
        scale: f64,
        angle_deg: f64,
    },
}

/// A line of text: its position on the paper, its height, its rotation, where it hangs from, its
/// font, the words, and the layer it is drawn on.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetText {
    /// The anchor on the paper, in millimetres.
    pub at: [f64; 2],
    /// The height of its capitals, in millimetres.
    pub height_mm: f64,
    /// The rotation in degrees counter-clockwise from the paper's horizontal.
    pub rotation_deg: f64,
    pub alignment: TextAlign,
    /// The font's name, or `None` for the drawing's default.
    pub font: Option<String>,
    pub text: String,
    pub layer: String,
}

/// Where a text's anchor sits along the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// The anchor is at the text's start.
    #[default]
    Left,
    /// The anchor is at the text's middle.
    Centre,
    /// The anchor is at the text's end.
    Right,
}
