//! Compares a picture of the screen with a picture of the same page, pixel by pixel, allowing for
//! edge smoothing. A pixel is a difference only when neither picture has a close colour within one
//! pixel of its place in the other, so a line one pixel off, or an edge smoothed differently, is not
//! counted. The tolerance is a quarter of the colour range, as spec `live-plans.md` §6 states for
//! screen against PDF: no pixel may differ by more than that, once edges are allowed for.

/// A quarter of the colour range (0 to 255), the tolerance the spec sets.
pub(crate) const QUARTER_RANGE: u8 = 64;

/// A picture as RGB bytes, `width` by `height`, rows from the top.
#[derive(Clone, Copy)]
pub(crate) struct Picture<'a> {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) rgb: &'a [u8],
}

/// How many pixels were compared and how many differ.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Comparison {
    pub(crate) compared: usize,
    pub(crate) differing: usize,
}

impl Comparison {
    /// The share of pixels that differ, from 0 to 1.
    pub(crate) fn share(&self) -> f64 {
        if self.compared == 0 {
            0.0
        } else {
            self.differing as f64 / self.compared as f64
        }
    }
}

fn colour_at(picture: &Picture, x: usize, y: usize) -> [u8; 3] {
    let at = (y * picture.width + x) * 3;
    [picture.rgb[at], picture.rgb[at + 1], picture.rgb[at + 2]]
}

/// Whether `other` has a pixel within one pixel of (`x`, `y`) close to this picture's colour there.
fn matched(picture: &Picture, other: &Picture, x: usize, y: usize, tolerance: u8) -> bool {
    let colour = colour_at(picture, x, y);
    let (x0, x1) = (x.saturating_sub(1), (x + 1).min(other.width - 1));
    let (y0, y1) = (y.saturating_sub(1), (y + 1).min(other.height - 1));
    (y0..=y1).any(|yy| {
        (x0..=x1).any(|xx| {
            let there = colour_at(other, xx, yy);
            colour
                .iter()
                .zip(there)
                .all(|(a, b)| a.abs_diff(b) <= tolerance)
        })
    })
}

/// Compares the two pictures. A place differs when either picture's pixel there has no close match
/// in the other within one pixel.
///
/// # Errors
/// Returns why, when the pictures differ in size or their bytes do not fill their size.
pub(crate) fn compare(a: Picture, b: Picture, tolerance: u8) -> Result<Comparison, String> {
    if a.width != b.width || a.height != b.height {
        return Err(format!(
            "the pictures differ in size: {}x{} and {}x{}",
            a.width, a.height, b.width, b.height
        ));
    }
    let expected = a.width * a.height * 3;
    if a.rgb.len() != expected || b.rgb.len() != expected {
        return Err("a picture's bytes do not fill its size".to_owned());
    }
    let mut differing = 0;
    for y in 0..a.height {
        for x in 0..a.width {
            if !matched(&a, &b, x, y, tolerance) || !matched(&b, &a, x, y, tolerance) {
                differing += 1;
            }
        }
    }
    Ok(Comparison {
        compared: a.width * a.height,
        differing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white picture with black pixels at the given places.
    fn picture(width: usize, height: usize, black: &[(usize, usize)]) -> Vec<u8> {
        let mut rgb = vec![255_u8; width * height * 3];
        for &(x, y) in black {
            let at = (y * width + x) * 3;
            rgb[at..at + 3].copy_from_slice(&[0, 0, 0]);
        }
        rgb
    }

    #[test]
    fn identical_pictures_differ_nowhere() {
        let rgb = picture(8, 8, &[(2, 2), (3, 2), (4, 2)]);
        let a = Picture {
            width: 8,
            height: 8,
            rgb: &rgb,
        };
        let result = compare(a, a, QUARTER_RANGE).expect("compares");
        assert_eq!(
            result,
            Comparison {
                compared: 64,
                differing: 0
            }
        );
    }

    #[test]
    fn a_line_one_pixel_off_is_allowed_for() {
        let on_screen = picture(8, 8, &[(1, 3), (2, 3), (3, 3), (4, 3), (5, 3)]);
        let on_paper = picture(8, 8, &[(1, 4), (2, 4), (3, 4), (4, 4), (5, 4)]);
        let a = Picture {
            width: 8,
            height: 8,
            rgb: &on_screen,
        };
        let b = Picture {
            width: 8,
            height: 8,
            rgb: &on_paper,
        };
        let result = compare(a, b, QUARTER_RANGE).expect("compares");
        assert_eq!(
            result.differing, 0,
            "a line a pixel off is not a difference"
        );
    }

    #[test]
    fn a_missing_block_is_a_difference() {
        let on_screen = picture(8, 8, &[(1, 1), (2, 1), (1, 2), (2, 2)]);
        let on_paper = picture(8, 8, &[]);
        let a = Picture {
            width: 8,
            height: 8,
            rgb: &on_screen,
        };
        let b = Picture {
            width: 8,
            height: 8,
            rgb: &on_paper,
        };
        let result = compare(a, b, QUARTER_RANGE).expect("compares");
        assert!(result.differing >= 4, "{result:?}");
        assert!(result.share() > 0.0);
    }

    #[test]
    fn pictures_of_different_sizes_are_refused() {
        let rgb = picture(8, 8, &[]);
        let other = picture(4, 8, &[]);
        let a = Picture {
            width: 8,
            height: 8,
            rgb: &rgb,
        };
        let b = Picture {
            width: 4,
            height: 8,
            rgb: &other,
        };
        assert!(compare(a, b, QUARTER_RANGE).is_err());
    }
}
