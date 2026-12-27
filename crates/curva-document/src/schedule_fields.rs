//! The columns a schedule can show, for each kind of table: their keys, headings and alignment, the
//! default columns of each, and how a table keeps its kind and columns. Doors, windows, walls and
//! slabs, roofs, rooms, materials, columns and beams.

use crate::annotation::TextAlign;

/// The user text key a schedule keeps its name under: `doors`, `windows`, `walls` or `slabs`. A
/// table without it is a plain table.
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
pub const OPENING_FIELDS: [Field; 16] = [
    Field {
        key: "name",
        title: "Name",
        align: TextAlign::Left,
    },
    Field {
        key: "number",
        title: "Number",
        align: TextAlign::Left,
    },
    Field {
        key: "level",
        title: "Level",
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
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
    Field {
        key: "area",
        title: "Area (m²)",
        align: TextAlign::Right,
    },
    Field {
        key: "hinge",
        title: "Hinge",
        align: TextAlign::Left,
    },
    Field {
        key: "swing",
        title: "Opens to (wall path side)",
        align: TextAlign::Left,
    },
    Field {
        key: "wall",
        title: "Wall",
        align: TextAlign::Left,
    },
    Field {
        key: "wall_thickness",
        title: "Wall thickness (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "room_left",
        title: "Room on the path's left",
        align: TextAlign::Left,
    },
    Field {
        key: "room_right",
        title: "Room on the path's right",
        align: TextAlign::Left,
    },
    Field {
        key: "type",
        title: "Type",
        align: TextAlign::Left,
    },
    Field {
        key: "glazing",
        title: "Glazing area (m²)",
        align: TextAlign::Right,
    },
];

/// The columns a wall schedule can show, in their usual order. Lengths are in metres, sizes in
/// millimetres and areas in square metres; the units are in the headings.
pub const MATERIAL_FIELDS: [Field; 3] = [
    Field {
        key: "material",
        title: "Material",
        align: TextAlign::Left,
    },
    Field {
        key: "area",
        title: "Area (m²)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m³)",
        align: TextAlign::Right,
    },
];

/// The columns a wall schedule can show, in the order they are offered.
pub const WALL_FIELDS: [Field; 10] = [
    Field {
        key: "name",
        title: "Name",
        align: TextAlign::Left,
    },
    Field {
        key: "number",
        title: "Number",
        align: TextAlign::Left,
    },
    Field {
        key: "level",
        title: "Level",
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
        title: "Gross (m²)",
        align: TextAlign::Right,
    },
    Field {
        key: "net",
        title: "Net (m²)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m³)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a slab schedule can show, in their usual order. Thickness is in millimetres, areas
/// in square metres and volumes in cubic metres.
pub const SLAB_FIELDS: [Field; 7] = [
    Field {
        key: "name",
        title: "Name",
        align: TextAlign::Left,
    },
    Field {
        key: "number",
        title: "Number",
        align: TextAlign::Left,
    },
    Field {
        key: "level",
        title: "Level",
        align: TextAlign::Left,
    },
    Field {
        key: "thickness",
        title: "Thickness (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "area",
        title: "Area (m²)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m³)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new door or window schedule shows, until the user changes them.
pub const OPENING_DEFAULT: &str = "name,number,width,height,count";
/// The columns a new wall schedule shows, until the user changes them.
pub const WALL_DEFAULT: &str = "name,number,length,height,gross,net,count";

/// The columns a new material schedule shows, until the user changes them.
pub const MATERIAL_DEFAULT: &str = "material,area,volume";
/// The columns a new slab schedule shows, until the user changes them.
pub const SLAB_DEFAULT: &str = "name,number,thickness,area,count";

/// The columns a room schedule can show: its number and name, its level, its area in square metres
/// and its height in metres.
pub const ROOM_FIELDS: [Field; 5] = [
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
        title: "Area [m²]",
        align: TextAlign::Right,
    },
    Field {
        key: "height",
        title: "Height [m]",
        align: TextAlign::Right,
    },
];

/// The columns a new room schedule shows, until the user changes them.
pub const ROOM_DEFAULT: &str = "number,name,level,area,height";

/// The columns a roof schedule can show: its number, name and level, its type, its slope in
/// degrees, its plan area and its sloped area in square metres. A roof has no thickness yet, so it
/// has no volume column.
pub const ROOF_FIELDS: [Field; 7] = [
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
        key: "form",
        title: "Type",
        align: TextAlign::Left,
    },
    Field {
        key: "slope",
        title: "Slope [°]",
        align: TextAlign::Right,
    },
    Field {
        key: "plan_area",
        title: "Plan area [m²]",
        align: TextAlign::Right,
    },
    Field {
        key: "sloped_area",
        title: "Sloped area [m²]",
        align: TextAlign::Right,
    },
];

/// The columns a new roof schedule shows, until the user changes them.
pub const ROOF_DEFAULT: &str = "number,name,level,form,slope,plan_area,sloped_area";

/// The columns a column or beam schedule can show, in their usual order. Length and volume come
/// from the member's path and its section; a volume is blank where the section gives none.
pub const MEMBER_FIELDS: [Field; 7] = [
    Field {
        key: "number",
        title: "Number",
        align: TextAlign::Left,
    },
    Field {
        key: "level",
        title: "Level",
        align: TextAlign::Left,
    },
    Field {
        key: "profile",
        title: "Profile (mm)",
        align: TextAlign::Left,
    },
    Field {
        key: "material",
        title: "Material",
        align: TextAlign::Left,
    },
    Field {
        key: "length",
        title: "Length [m]",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume [m³]",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new member schedule shows, until the user changes them.
pub const MEMBER_DEFAULT: &str = "number,level,profile,material,length,volume,count";

/// Whether a name is one of the schedules. A name that is not gives no columns and no sums; the
/// table command refuses it before any row is made.
#[must_use]
pub fn is_known(schedule: &str) -> bool {
    matches!(
        schedule,
        "doors"
            | "windows"
            | "walls"
            | "materials"
            | "slabs"
            | "rooms"
            | "roofs"
            | "columns"
            | "beams"
    )
}

/// The columns a schedule of this name can show; none for a name that is not a schedule.
#[must_use]
pub fn fields_of(schedule: &str) -> &'static [Field] {
    match schedule {
        "doors" | "windows" => &OPENING_FIELDS,
        "walls" => &WALL_FIELDS,
        "materials" => &MATERIAL_FIELDS,
        "slabs" => &SLAB_FIELDS,
        "rooms" => &ROOM_FIELDS,
        "roofs" => &ROOF_FIELDS,
        "columns" | "beams" => &MEMBER_FIELDS,
        _ => &[],
    }
}

/// The columns a schedule of this name shows when it is made.
#[must_use]
pub fn default_fields(schedule: &str) -> &'static str {
    match schedule {
        "walls" => WALL_DEFAULT,
        "materials" => MATERIAL_DEFAULT,
        "slabs" => SLAB_DEFAULT,
        "rooms" => ROOM_DEFAULT,
        "roofs" => ROOF_DEFAULT,
        "columns" | "beams" => MEMBER_DEFAULT,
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
