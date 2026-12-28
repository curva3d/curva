//! The DWG version each file is written as, and how it maps to the DXF one.

use super::*;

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
