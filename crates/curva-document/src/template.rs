//! Text templates: `%<name>%` in a text is replaced by the words of that field. A name nothing
//! knows prints as it stands, so a template can name a field that is not there yet.

/// The text with each `%<name>%` replaced by `lookup(name)`, or left as it stands when `lookup`
/// knows no such name. A `%<` with no `>%` after it is left as it is too.
#[must_use]
pub fn fill(template: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("%<") {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 2..];
        let Some(end) = tail.find(">%") else {
            rest = &rest[start..];
            break;
        };
        let name = &tail[..end];
        match lookup(name) {
            Some(words) => out.push_str(&words),
            None => out.push_str(&rest[start..start + 2 + end + 2]),
        }
        rest = &tail[end + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::fill;

    fn known(name: &str) -> Option<String> {
        match name {
            "name" => Some("Kitchen".to_owned()),
            "area" => Some("12.00 m2".to_owned()),
            _ => None,
        }
    }

    #[test]
    fn known_names_are_replaced_and_the_rest_of_the_text_kept() {
        assert_eq!(
            fill("%<name>%\n%<area>% and more", known),
            "Kitchen\n12.00 m2 and more"
        );
    }

    #[test]
    fn an_unknown_name_prints_as_it_stands() {
        assert_eq!(fill("a %<number>% b", known), "a %<number>% b");
    }

    #[test]
    fn an_open_token_and_plain_text_are_kept() {
        assert_eq!(fill("no tokens", known), "no tokens");
        assert_eq!(fill("%<name> open", known), "%<name> open");
        assert_eq!(fill("x %<name>% y %<area>%", known), "x Kitchen y 12.00 m2");
    }
}
