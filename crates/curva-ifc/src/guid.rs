//! IFC GlobalIds: the 22-character form of a 128-bit identifier, as ISO 16739 writes them. The
//! first character holds the top two bits (0 to 3); each of the other 21 holds six bits. The
//! alphabet is the one IFC uses: digits, upper- and lower-case letters, `_` and `$`.

/// The 64 characters, in value order (0 is `0`, 63 is `$`).
const ALPHABET: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// The 22-character GlobalId of a 128-bit value.
#[must_use]
pub fn encode(value: u128) -> String {
    let mut out = String::with_capacity(22);
    // The first digit holds bits 126 and 127, so it is 0 to 3.
    out.push(char::from(
        ALPHABET[usize::try_from(value >> 126).unwrap_or(0)],
    ));
    for i in 0..21 {
        let shift = 120 - 6 * i;
        out.push(char::from(
            ALPHABET[usize::try_from((value >> shift) & 63).unwrap_or(0)],
        ));
    }
    out
}

#[cfg(test)]
/// The value of a 22-character GlobalId, or `None` when the text is not one: wrong length, a
/// character outside the alphabet, or a first character above `3`.
#[cfg(test)]
#[must_use]
pub fn decode(text: &str) -> Option<u128> {
    let bytes = text.as_bytes();
    if bytes.len() != 22 {
        return None;
    }
    let mut value: u128 = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let digit = u128::try_from(ALPHABET.iter().position(|&a| a == b)?).ok()?;
        if i == 0 && digit > 3 {
            return None;
        }
        value = (value << 6) | digit;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_of_the_range_encode_as_the_format_says() {
        assert_eq!(encode(0), "0".repeat(22));
        assert_eq!(encode(u128::MAX), format!("3{}", "$".repeat(21)));
        assert_eq!(encode(1), format!("{}1", "0".repeat(21)));
    }

    #[test]
    fn a_value_round_trips_through_its_text() {
        for value in [
            0_u128,
            1,
            63,
            64,
            0x1234_5678_9abc_def0_1122_3344_5566_7788,
            u128::MAX,
        ] {
            let text = encode(value);
            assert_eq!(text.len(), 22);
            assert_eq!(decode(&text), Some(value), "{text}");
        }
    }

    #[test]
    fn text_that_is_not_a_globalid_is_refused() {
        assert_eq!(decode("short"), None);
        assert_eq!(decode(&"0".repeat(23)), None, "too long");
        assert_eq!(
            decode(&format!("4{}", "0".repeat(21))),
            None,
            "first digit above 3"
        );
        assert_eq!(decode(&format!("0{} 0", "0".repeat(19))), None, "a space");
        assert_eq!(
            decode(&format!("{}!", "0".repeat(21))),
            None,
            "outside the alphabet"
        );
    }

    #[test]
    fn the_samples_guids_decode_and_encode_back_unchanged() {
        // Taken from the buildingSMART samples in tests/data (the project and its first elements).
        for text in [
            "2Ndyd$OSX7s9A04nc4lyye",
            "23sFQGRy90RxVbRHD9iSE2",
            "2$yEgyDDH3LB8g17BWZVKC",
            "1Pbuu0tu59NfhrTsztVBK1",
            "1PA$vT09L2I8d1ZzjDaGOa",
        ] {
            let value = decode(text).expect("a GlobalId");
            assert_eq!(encode(value), text);
        }
    }
}
