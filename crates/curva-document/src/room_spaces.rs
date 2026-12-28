//! Room spaces: a space made in a room the walls close keeps the point it was made at and the level
//! it is on, as text on its label, so that it can find its room again (spec
//! `visualarq-documentation.md` §2). The rest of the room spaces wait for their own slices.

/// The point a room space was made at, as `x y z` in the model's units.
pub const ROOM_KEY: &str = ".curva.va.space.room";

/// The level the room is on, by id; empty for walls on no level.
pub const ROOM_LEVEL_KEY: &str = ".curva.va.space.room.level";

/// The stored text of a point.
#[must_use]
pub fn point_text(p: curva_kernel::Point) -> String {
    format!("{} {} {}", p[0], p[1], p[2])
}

/// The point a stored text names, if it names one.
#[must_use]
pub fn point_of(text: &str) -> Option<curva_kernel::Point> {
    let numbers = text
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<f64>, _>>()
        .ok()?;
    match numbers.as_slice() {
        [x, y, z] => Some([*x, *y, *z]),
        _ => None,
    }
}

/// The stored text of a level: its id, or nothing for no level.
#[must_use]
pub fn level_text(level: Option<u64>) -> String {
    level.map_or_else(String::new, |id| id.to_string())
}
