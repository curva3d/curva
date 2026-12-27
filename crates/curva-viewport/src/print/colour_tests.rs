//! How colours print: only near-white turns black on paper; pale colours keep their colour, and
//! greyscale prints every colour as a grey of the same lightness.

use super::*;

#[test]
fn pure_white_and_a_very_pale_grey_print_black() {
    // Value 1.0 and saturation 0: pure white.
    assert_eq!(PrintColour::Display.ink([1.0, 1.0, 1.0]), [0.0; 3]);
    // Value 0.92 and saturation 0: a very pale grey, above the 0.9 value limit.
    let pale_grey = [0.92, 0.92, 0.92];
    assert_eq!(PrintColour::Display.ink(pale_grey), [0.0; 3]);
    // A white with a faint tint (saturation 0.02) is still near-white.
    assert_eq!(PrintColour::Display.ink([0.98, 0.98, 1.0]), [0.0; 3]);
}

#[test]
fn light_yellow_and_pale_blue_print_as_they_are() {
    // RGB 255, 250, 200: saturation 0.22, above the 0.1 limit.
    let light_yellow = [1.0, 250.0 / 255.0, 200.0 / 255.0];
    assert_eq!(PrintColour::Display.ink(light_yellow), light_yellow);
    // RGB 200, 220, 255: saturation 0.22.
    let pale_blue = [200.0 / 255.0, 220.0 / 255.0, 1.0];
    assert_eq!(PrintColour::Display.ink(pale_blue), pale_blue);
}

#[test]
fn a_dark_colour_prints_as_it_is_and_black_prints_everything_black() {
    assert_eq!(PrintColour::Display.ink([1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]);
    assert_eq!(PrintColour::Black.ink([1.0, 0.0, 0.0]), [0.0; 3]);
}

#[test]
fn greyscale_turns_a_red_line_into_a_grey_of_the_same_lightness() {
    // Lightness here is the luma of the colour: 0.299 for pure red.
    let grey = PrintColour::Grey.ink([1.0, 0.0, 0.0]);
    assert_eq!(grey, [0.299; 3]);
    // White and near-white still print black in greyscale.
    assert_eq!(PrintColour::Grey.ink([1.0, 1.0, 1.0]), [0.0; 3]);
    // Light yellow keeps its own lightness as a grey rather than vanishing.
    let yellow = PrintColour::Grey.ink([1.0, 250.0 / 255.0, 200.0 / 255.0]);
    let light = 0.299 + 0.587 * 250.0 / 255.0 + 0.114 * 200.0 / 255.0;
    assert!((yellow[0] - light).abs() < 1e-6);
}

#[test]
fn grey_keeps_each_colour_at_its_brightness_and_white_prints_black() {
    let red = PrintColour::Grey.ink([1.0, 0.0, 0.0]);
    assert!((red[0] - 0.299).abs() < 1e-9);
    assert_eq!(red[0], red[1]);
    assert_eq!(red[1], red[2]);
    assert_eq!(PrintColour::Grey.ink([1.0, 1.0, 1.0]), [0.0; 3]);
}
