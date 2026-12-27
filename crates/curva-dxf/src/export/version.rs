//! The DWG versions Curva writes, and when a DWG approximates the colours of its drawing.

use super::*;

/// The version a `.dwg` is written as, the versions Rhino 8 writes (AutoCAD's names in brackets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DwgVersion {
    /// AutoCAD 2000 (AC1015). Curva's default.
    #[default]
    Acad2000,
    /// AutoCAD 2004 (AC1018).
    Acad2004,
    /// AutoCAD 2007 (AC1021).
    Acad2007,
    /// AutoCAD 2010 (AC1024).
    Acad2010,
    /// AutoCAD 2013 (AC1027).
    Acad2013,
    /// AutoCAD 2018 (AC1032).
    Acad2018,
}

impl DwgVersion {
    /// Every version, oldest first, in the order a dialog lists them.
    pub const ALL: [Self; 6] = [
        Self::Acad2000,
        Self::Acad2004,
        Self::Acad2007,
        Self::Acad2010,
        Self::Acad2013,
        Self::Acad2018,
    ];

    /// The year a version is named by in a dialog, such as `2000`.
    #[must_use]
    pub fn year(self) -> &'static str {
        match self {
            Self::Acad2000 => "2000",
            Self::Acad2004 => "2004",
            Self::Acad2007 => "2007",
            Self::Acad2010 => "2010",
            Self::Acad2013 => "2013",
            Self::Acad2018 => "2018",
        }
    }

    /// The version a year names, as [`Self::year`] gives it.
    #[must_use]
    pub fn from_year(year: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.year() == year)
    }

    /// The version at a position in [`Self::ALL`], as a remembered number keeps it.
    #[must_use]
    pub fn from_index(index: f64) -> Option<Self> {
        let index = index as usize;
        Self::ALL.get(index).copied()
    }

    /// The version's position in [`Self::ALL`], as the remembered number keeps it.
    #[must_use]
    pub fn index(self) -> f64 {
        Self::ALL.iter().position(|v| *v == self).unwrap_or(0) as f64
    }

    pub(crate) fn drawing_version(self) -> DxfVersion {
        match self {
            Self::Acad2000 => DxfVersion::AC1015,
            Self::Acad2004 => DxfVersion::AC1018,
            Self::Acad2007 => DxfVersion::AC1021,
            Self::Acad2010 => DxfVersion::AC1024,
            Self::Acad2013 => DxfVersion::AC1027,
            Self::Acad2018 => DxfVersion::AC1032,
        }
    }
}

/// Whether a DWG before AutoCAD 2004 writes colours as the nearest index: it has no true colour,
/// and a layer or entity colour is true colour in the drawing.
pub(super) fn approximates_colours(cad: &CadDocument, format: Format, drawing: DxfVersion) -> bool {
    format == Format::Dwg
        && drawing == DxfVersion::AC1015
        && (cad
            .layers
            .iter()
            .any(|l| matches!(l.color, Color::Rgb { .. }))
            || cad
                .entities()
                .any(|e| matches!(e.common().color, Color::Rgb { .. })))
}
