//! The Shadows layer's strength and colour (#226, spec `views-and-styles.md` §2.1).

use super::{one_at_a_time, pilot, slab_and_box, whole_picture};
use crate::{Lighting, Look, ShadowTone};

/// A box on a slab in the Sunlit look, its Shadows layer on with `tone`.
fn shadowed(tone: ShadowTone) -> crate::Drawing {
    let mut view = slab_and_box(1.0);
    view.style.shadows = true;
    view.style.shadow_tone = tone;
    view
}

/// The pixels of `picture` whose brightness (red, green and blue added) is below `lit`'s by more
/// than 30: those in shadow.
fn in_shadow(picture: &[u8], lit: &[u8]) -> Vec<usize> {
    let sum = |p: &[u8]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    picture
        .chunks(4)
        .zip(lit.chunks(4))
        .enumerate()
        .filter(|(_, (p, l))| sum(p) + 30 < sum(l))
        .map(|(i, _)| i)
        .collect()
}

/// A shadow's strength sets how dark it is, and its colour what it darkens towards: at strength
/// 0 there is none, the picture as with the layer off; at half strength the shadow lies between
/// none and full; a blue shadow keeps more blue than red, where a black one keeps neither. Lit
/// faces stay as bright whatever the shadow.
#[test]
fn a_shadow_is_as_dark_and_coloured_as_its_style_says() {
    let _turn = one_at_a_time();
    let Some((mut pilot, device, queue)) = pilot() else {
        return;
    };
    pilot.look = Look {
        lighting: Lighting::Sunlit,
        ..Look::default()
    };
    let black = [0.0; 3];
    let tone = |strength: f32, colour: [f32; 3]| ShadowTone { strength, colour };
    let off = whole_picture(&mut pilot, &device, &queue, &slab_and_box(1.0));
    let mut picture =
        |tone: ShadowTone| whole_picture(&mut pilot, &device, &queue, &shadowed(tone));
    let none = picture(tone(0.0, black));
    let half = picture(tone(0.5, black));
    let full = picture(tone(1.0, black));
    let blue = picture(tone(1.0, [0.0, 0.0, 1.0]));

    let close = |a: &[u8], b: &[u8]| a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 2);
    assert!(close(&none, &off), "strength 0 casts no shadow");

    let shade = in_shadow(&full, &off);
    assert!(
        shade.len() > 15,
        "a full shadow shows: {} pixels",
        shade.len()
    );
    let channel = |picture: &[u8], c: usize| -> u32 {
        shade.iter().map(|&i| u32::from(picture[i * 4 + c])).sum()
    };
    for c in 0..3 {
        assert!(
            channel(&full, c) < channel(&half, c) && channel(&half, c) < channel(&off, c),
            "channel {c}: half strength lies between full and none"
        );
    }
    assert!(
        channel(&blue, 2) > channel(&full, 2) + 10 * shade.len() as u32,
        "a blue shadow keeps blue"
    );
    assert!(
        channel(&blue, 0).abs_diff(channel(&full, 0)) <= 3 * shade.len() as u32,
        "a blue shadow keeps no more red than a black one"
    );

    // Outside the shadow, faces are as bright as with no shadow at all.
    let lit_alike = off
        .chunks(4)
        .zip(half.chunks(4))
        .enumerate()
        .filter(|(i, _)| !shade.contains(i))
        .filter(|(_, (o, h))| o.iter().zip(h.iter()).any(|(x, y)| x.abs_diff(*y) > 6))
        .count();
    assert!(lit_alike <= 8, "{lit_alike} lit pixels changed");
}
