//! The reasons the kernel gives that a person can act on, in plain sentences. Every command
//! that fails on geometry goes through [`plain_reason`]; a reason not listed here stays in the
//! log, as engine talk.

/// Each kernel reason, as a fragment of its words, with the key of its plain sentence.
const REASONS: &[(&str, &str)] = &[
    ("the curve is not closed", "error.reason.not_closed"),
    ("the curve is not flat", "error.reason.not_flat"),
    ("do not meet", "error.reason.do_not_meet"),
    (
        "too far apart for that radius",
        "error.reason.radius_too_large",
    ),
    (
        "the radius must be positive",
        "error.reason.radius_not_positive",
    ),
    (
        "the radius cannot be negative",
        "error.reason.radius_not_positive",
    ),
    ("distance is too large", "error.reason.distance_too_large"),
    ("reason: smooth", "error.reason.edge_smooth"),
    ("roundtoosmall", "error.reason.radius_too_small"),
    (
        "could not offset a surface by the radius",
        "error.reason.radius_too_large",
    ),
];

/// The plain sentence for a kernel reason, when it is one a person can act on.
#[must_use]
pub(crate) fn plain_reason(words: &str) -> Option<&'static str> {
    let words = words.to_ascii_lowercase();
    REASONS
        .iter()
        .find(|(fragment, _)| words.contains(fragment))
        .map(|(_, key)| *key)
}

/// A kernel failure, `error.geometry`, shown as the running command's own sentence: its words go
/// to the log, where the details can be found. Any other message is returned as it was.
pub(crate) fn named_geometry_failure(message: crate::Message, name: &str) -> crate::Message {
    if message.key != "error.geometry" {
        return message;
    }
    let words = message.args.join(" ");
    curva_document::log_file::log_line(&format!("{name} could not make a shape: {words}"));
    match plain_reason(&words) {
        Some(key) => crate::Message::new(key),
        None => crate::Message::with("error.geometry_named", vec![name.to_owned()]),
    }
}

#[cfg(test)]
mod tests {
    use super::plain_reason;

    #[test]
    fn an_open_curve_is_named_in_plain_words() {
        assert_eq!(
            plain_reason("the curve is not closed"),
            Some("error.reason.not_closed")
        );
    }

    #[test]
    fn a_smooth_edge_and_a_tiny_radius_are_named() {
        assert_eq!(
            plain_reason("filleting failed: EdgeNotBlendable { edge: 0, reason: Smooth }"),
            Some("error.reason.edge_smooth")
        );
        assert_eq!(
            plain_reason("RoundTooSmall { radius: 0.001 }"),
            Some("error.reason.radius_too_small")
        );
    }

    #[test]
    fn engine_talk_has_no_plain_reason() {
        assert_eq!(plain_reason("a degenerate fillet"), None);
    }

    #[test]
    fn a_distance_or_radius_reason_is_found_in_either_wording() {
        assert_eq!(
            plain_reason("that distance is too large for those curves"),
            Some("error.reason.distance_too_large")
        );
        assert_eq!(
            plain_reason("the radius cannot be negative"),
            Some("error.reason.radius_not_positive")
        );
    }
}
