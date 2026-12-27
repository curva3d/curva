//! The size, frame, tile and file-name arithmetic for a picture of a view (a capture to file or to
//! the clipboard). Plain functions, so they are tested without a graphics card.

/// The most pixels along a side one draw may make; a larger picture is drawn in tiles.
pub const MAX_SIDE: u32 = 8192;

/// The size in pixels of a capture of a view that is `view` pixels, at `multiple` times that
/// (1, 2 or 4). Zero is treated as one.
#[must_use]
pub fn capture_size(view: [u32; 2], multiple: u32) -> [u32; 2] {
    let multiple = multiple.max(1);
    [view[0] * multiple, view[1] * multiple]
}

/// The part of the model a capture of `target` pixels shows, when the view shows `view_extent`
/// (its width and height in model units). The shorter side of the view is kept, and a wider or
/// taller target extends the picture rather than stretching the view. Returns the extent in model
/// units, width then height.
#[must_use]
pub fn frame_extent(view_extent: [f64; 2], view: [u32; 2], target: [u32; 2]) -> [f64; 2] {
    if view[0] == 0 || view[1] == 0 || target[0] == 0 || target[1] == 0 {
        return view_extent;
    }
    let per_pixel = (view_extent[0] / f64::from(view[0])).min(view_extent[1] / f64::from(view[1]));
    [
        per_pixel * f64::from(target[0]),
        per_pixel * f64::from(target[1]),
    ]
}

/// One tile of a capture drawn in pieces: where it starts in the whole picture, and how big it is,
/// both in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub origin: [u32; 2],
    pub size: [u32; 2],
}

/// The tiles that cover a picture of `size` pixels with no overlap and no gap, each at most
/// `max_side` along a side. A picture no bigger than that is one tile.
#[must_use]
pub fn tiles(size: [u32; 2], max_side: u32) -> Vec<Tile> {
    let max_side = max_side.max(1);
    let mut out = Vec::new();
    let mut y = 0;
    while y < size[1] {
        let h = (size[1] - y).min(max_side);
        let mut x = 0;
        while x < size[0] {
            let w = (size[0] - x).min(max_side);
            out.push(Tile {
                origin: [x, y],
                size: [w, h],
            });
            x += w;
        }
        y += h;
    }
    out
}

/// A file name for a saved view: its name with characters Windows does not allow replaced by `_`,
/// and the extension added. An empty name gives "View".
#[must_use]
pub fn view_file_name(name: &str, extension: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let base = cleaned.trim();
    let base = if base.is_empty() { "View" } else { base };
    format!("{base}.{extension}")
}

/// Whether a capture of `size` pixels is too large to draw in one go, so it needs tiles.
#[must_use]
pub fn needs_tiles(size: [u32; 2]) -> bool {
    size[0] > MAX_SIDE || size[1] > MAX_SIDE
}

#[cfg(test)]
mod tests {
    use super::{MAX_SIDE, capture_size, frame_extent, needs_tiles, tiles, view_file_name};

    #[test]
    fn a_capture_is_the_view_times_its_multiple() {
        assert_eq!(capture_size([800, 600], 1), [800, 600]);
        assert_eq!(capture_size([800, 600], 4), [3200, 2400]);
        assert_eq!(capture_size([800, 600], 0), [800, 600]);
    }

    #[test]
    fn a_wider_target_extends_the_frame_and_keeps_the_scale() {
        let extent = frame_extent([100.0, 50.0], [200, 100], [400, 100]);
        assert_eq!(extent, [200.0, 50.0]);
    }

    #[test]
    fn a_same_ratio_target_shows_the_view_exactly() {
        assert_eq!(
            frame_extent([100.0, 50.0], [200, 100], [400, 200]),
            [200.0, 100.0]
        );
    }

    #[test]
    fn a_small_picture_is_one_tile_and_a_large_one_covers_without_gap_or_overlap() {
        assert_eq!(tiles([100, 80], MAX_SIDE).len(), 1);
        let size = [10_000, 9_000];
        let pieces = tiles(size, MAX_SIDE);
        let covered: u64 = pieces
            .iter()
            .map(|t| u64::from(t.size[0]) * u64::from(t.size[1]))
            .sum();
        assert_eq!(covered, u64::from(size[0]) * u64::from(size[1]));
        assert!(
            pieces
                .iter()
                .all(|t| t.size[0] <= MAX_SIDE && t.size[1] <= MAX_SIDE)
        );
        assert!(needs_tiles(size));
        assert!(!needs_tiles([MAX_SIDE, MAX_SIDE]));
    }

    #[test]
    fn a_view_name_becomes_a_file_name_that_windows_allows() {
        assert_eq!(
            view_file_name("Plan: level 1?", "png"),
            "Plan_ level 1_.png"
        );
        assert_eq!(view_file_name("   ", "jpg"), "View.jpg");
    }
}
