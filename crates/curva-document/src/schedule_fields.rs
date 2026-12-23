//! The columns a schedule can show, for each kind of table: their keys, headings and alignment, the
//! default columns of each, and how a table keeps its kind and columns.

use crate::annotation::TextAlign;

/// The user text key a schedule keeps its name under: `doors`, `windows` or `spaces`. A table
/// without it is a summary.
pub const SCHEDULE_KEY: &str = ".curva.va.table.schedule";
/// The user text key a schedule keeps its chosen columns under, in order, `,` apart.
pub const FIELDS_KEY: &str = ".curva.va.table.fields";

/// A column a schedule can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// The key the column is kept under.
    pub key: &'static str,
    /// The column's heading, with its unit in brackets when it has one.
    pub title: &'static str,
    /// How its cells line up: words left, numbers right.
    pub align: TextAlign,
}

/// The columns a door or window schedule can show, in their usual order.
pub const OPENING_FIELDS: [Field; 7] = [
    Field {
        key: "tag",
        title: "Tag",
        align: TextAlign::Left,
    },
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "width",
        title: "Width (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "height",
        title: "Height (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "sill",
        title: "Sill (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "level",
        title: "Level",
        align: TextAlign::Left,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a space schedule can show, in their usual order. The number is the space's, unique
/// on its level.
pub const SPACE_FIELDS: [Field; 6] = [
    Field {
        key: "number",
        title: "Number",
        align: TextAlign::Left,
    },
    Field {
        key: "name",
        title: "Name",
        align: TextAlign::Left,
    },
    Field {
        key: "level",
        title: "Level",
        align: TextAlign::Left,
    },
    Field {
        key: "area",
        title: "Area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "height",
        title: "Height (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new door or window schedule shows, until the user changes them.
pub const OPENING_DEFAULT: &str = "tag,width,height,count";
/// The columns a new space schedule shows, until the user changes them.
pub const SPACE_DEFAULT: &str = "name,level,area,count";

/// The columns a wall schedule can show, in their usual order. Lengths are in metres, sizes in
/// millimetres, areas in square metres and volumes in cubic metres; the units are in the headings.
pub const WALL_FIELDS: [Field; 8] = [
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "length",
        title: "Length (m)",
        align: TextAlign::Right,
    },
    Field {
        key: "height",
        title: "Height (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "thickness",
        title: "Thickness (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "gross",
        title: "Gross area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "net",
        title: "Net area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m3, uncut)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new wall schedule shows, until the user changes them.
pub const WALL_DEFAULT: &str = "style,length,height,gross,net,count";

/// The columns a column or beam schedule can show, in their usual order. Sizes are the section's
/// width and depth in millimetres, lengths are in metres.
pub const MEMBER_FIELDS: [Field; 6] = [
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "size",
        title: "Size (mm)",
        align: TextAlign::Left,
    },
    Field {
        key: "length",
        title: "Length (m)",
        align: TextAlign::Right,
    },
    Field {
        key: "level",
        title: "Level",
        align: TextAlign::Left,
    },
    Field {
        key: "volume",
        title: "Volume (m3, uncut)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new column or beam schedule shows, until the user changes them.
pub const MEMBER_DEFAULT: &str = "style,size,length,count";

/// The columns a slab or roof schedule can show, in their usual order. Thickness is in millimetres,
/// areas in square metres and volumes in cubic metres. A roof's area is its plan footprint.
pub const SLAB_FIELDS: [Field; 5] = [
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "thickness",
        title: "Thickness (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "area",
        title: "Area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m3, uncut)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a roof schedule can show, in their usual order. The roof area is the sloped surface;
/// the plan area is the footprint it stands on.
pub const ROOF_FIELDS: [Field; 6] = [
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "thickness",
        title: "Thickness (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "roof_area",
        title: "Roof area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "plan_area",
        title: "Plan area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m3, uncut)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new roof schedule shows, until the user changes them.
pub const ROOF_DEFAULT: &str = "style,thickness,roof_area,volume,count";

/// The columns a new slab or roof schedule shows, until the user changes them.
pub const SLAB_DEFAULT: &str = "style,thickness,area,count";

/// The columns a schedule of this name can show; none for a name that is not a schedule.
#[must_use]
pub fn fields_of(schedule: &str) -> &'static [Field] {
    match schedule {
        "doors" | "windows" => &OPENING_FIELDS,
        "spaces" => &SPACE_FIELDS,
        "walls" => &WALL_FIELDS,
        "columns" | "beams" => &MEMBER_FIELDS,
        "slabs" => &SLAB_FIELDS,
        "roofs" => &ROOF_FIELDS,
        _ => &[],
    }
}

/// The columns a schedule of this name shows when it is made.
#[must_use]
pub fn default_fields(schedule: &str) -> &'static str {
    match schedule {
        "spaces" => SPACE_DEFAULT,
        "walls" => WALL_DEFAULT,
        "columns" | "beams" => MEMBER_DEFAULT,
        "slabs" => SLAB_DEFAULT,
        "roofs" => ROOF_DEFAULT,
        _ => OPENING_DEFAULT,
    }
}

/// The columns of a schedule that its list `key,key` chooses, in the list's order. A key the
/// schedule does not offer is left out.
#[must_use]
pub fn chosen(schedule: &str, list: &str) -> Vec<&'static Field> {
    let all = fields_of(schedule);
    list.split(',')
        .filter_map(|key| all.iter().find(|field| field.key == key))
        .collect()
}

/// The object types a schedule's kinds name: `Doors=door-single-swing` gives `door-single-swing`.
#[must_use]
pub fn types_of(kinds: &str) -> Vec<String> {
    kinds
        .split(';')
        .filter_map(|pair| pair.split_once('='))
        .map(|(_, kind)| kind.to_owned())
        .collect()
}
