//! Objects' own dash patterns as the graphics card draws them (#170): each pattern numbered once,
//! and the table of their lengths the line shader reads.

/// Rows of the objects' own dash pattern table the line shader reads ([`pattern_rows`]): two for
/// each of sixteen numbers, the first unused (a solid line).
pub(crate) const PATTERN_ROWS: usize = 32;

/// The most lengths a pattern the graphics card dashes can have; longer ones are dashed in model
/// lengths, as before (#170).
const MOST_LENGTHS: usize = 7;

/// The patterns the graphics card knows, in the order they were first asked for: number `n` is
/// entry `n - 1`.
static NUMBERED: std::sync::Mutex<Vec<Vec<u64>>> = std::sync::Mutex::new(Vec::new());

/// The number the graphics card knows `pattern` by, 1 to 15, given the first time it is asked for,
/// so its dashes are drawn in millimetres on paper and screen whatever the zoom, as Rhino draws
/// linetypes (#170). A pattern of an odd count runs twice before it repeats, as dash and gap swap.
/// `None` for a solid line, a pattern too long for the table, or past fifteen patterns: those are
/// dashed in model lengths ([`dashed`]).
pub(crate) fn pattern_number(pattern: &[f64]) -> Option<u8> {
    let doubled: Vec<f64>;
    let pattern = if pattern.len() % 2 == 1 {
        doubled = pattern.iter().chain(pattern).copied().collect();
        &doubled
    } else {
        pattern
    };
    if pattern.is_empty() || pattern.len() > MOST_LENGTHS {
        return None;
    }
    let bits: Vec<u64> = pattern.iter().map(|d| d.to_bits()).collect();
    let mut numbered = NUMBERED.lock().ok()?;
    let at = match numbered.iter().position(|held| *held == bits) {
        Some(at) => at,
        None if numbered.len() < 15 => {
            numbered.push(bits);
            numbered.len() - 1
        }
        None => return None,
    };
    u8::try_from(at + 1).ok()
}

/// The objects' own dash pattern table ([`pattern_number`]): for each number, its lengths in
/// millimetres, then how many there are.
pub(crate) fn pattern_rows() -> [[f32; 4]; PATTERN_ROWS] {
    let mut rows = [[0.0; 4]; PATTERN_ROWS];
    let Ok(numbered) = NUMBERED.lock() else {
        return rows;
    };
    for (at, bits) in numbered.iter().enumerate() {
        let mut lengths = [0.0_f32; 8];
        for (k, length) in bits.iter().take(MOST_LENGTHS).enumerate() {
            lengths[k] = f64::from_bits(*length) as f32;
        }
        lengths[7] = bits.len() as f32;
        rows[(at + 1) * 2] = [lengths[0], lengths[1], lengths[2], lengths[3]];
        rows[(at + 1) * 2 + 1] = [lengths[4], lengths[5], lengths[6], lengths[7]];
    }
    rows
}

/// `pattern` held for as long as Curva runs, one copy for each distinct pattern, so every line
/// drawn with it can share it (#170: a document's own linetypes, brought from `.3dm`, DXF and
/// DWG files, besides the standard ones). A document has a handful of linetypes, so what is held
/// stays small.
pub(crate) fn kept_pattern(pattern: &[f64]) -> &'static [f64] {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static KEPT: Mutex<Option<HashMap<Vec<u64>, &'static [f64]>>> = Mutex::new(None);
    if pattern.is_empty() {
        return &[];
    }
    let Ok(mut kept) = KEPT.lock() else {
        return &[];
    };
    let bits = pattern.iter().map(|d| d.to_bits()).collect();
    kept.get_or_insert_with(HashMap::new)
        .entry(bits)
        .or_insert_with(|| Box::leak(pattern.to_vec().into_boxed_slice()))
}
