//! Find and replace in typed texts: which occurrences match, and the new text. A field such as
//! `%<name>%` is never changed, as its value comes from the model.

/// How a find matches: its letter case, and whether it must be a whole word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindOptions {
    /// Whether `A` and `a` differ.
    pub match_case: bool,
    /// Whether the match must not touch another letter or digit.
    pub whole_words: bool,
}

/// The text with every match of `find` replaced by `with`, or `None` when nothing matched. An
/// empty `find` matches nothing.
#[must_use]
pub fn replace_in(text: &str, find: &str, with: &str, options: FindOptions) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let needle: Vec<char> = find.chars().collect();
    if needle.is_empty() {
        return None;
    }
    let fields = field_marks(&chars);
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut at = 0;
    while at < chars.len() {
        if matches_here(&chars, &needle, at, &fields, options) {
            out.push_str(with);
            at += needle.len();
            changed = true;
        } else {
            out.push(chars[at]);
            at += 1;
        }
    }
    (changed && out.as_str() != text).then_some(out)
}

/// Whether `find` matches at `at`: outside any field, letter by letter, and as a whole word when
/// asked.
fn matches_here(
    chars: &[char],
    needle: &[char],
    at: usize,
    fields: &[bool],
    options: FindOptions,
) -> bool {
    let end = at + needle.len();
    if end > chars.len() || fields[at..end].contains(&true) {
        return false;
    }
    let same = |a: char, b: char| {
        if options.match_case {
            a == b
        } else {
            a.to_lowercase().eq(b.to_lowercase())
        }
    };
    if !chars[at..end].iter().zip(needle).all(|(a, b)| same(*a, *b)) {
        return false;
    }
    if !options.whole_words {
        return true;
    }
    let letter = |c: char| c.is_alphanumeric();
    let before_ok = at == 0 || !letter(chars[at - 1]);
    let after_ok = end == chars.len() || !letter(chars[end]);
    before_ok && after_ok
}

/// For each character, whether it is part of a field `%<...>%`.
fn field_marks(chars: &[char]) -> Vec<bool> {
    let mut marks = vec![false; chars.len()];
    let mut at = 0;
    while at + 1 < chars.len() {
        if chars[at] == '%' && chars[at + 1] == '<' {
            let close = (at + 2..chars.len().saturating_sub(1))
                .find(|&i| chars[i] == '>' && chars[i + 1] == '%');
            if let Some(close) = close {
                marks[at..close + 2].fill(true);
                at = close + 2;
                continue;
            }
        }
        at += 1;
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOSE: FindOptions = FindOptions {
        match_case: false,
        whole_words: false,
    };

    #[test]
    fn every_match_is_replaced() {
        assert_eq!(
            replace_in("Kitchen 1, Kitchen 2", "Kitchen", "Living", LOOSE).as_deref(),
            Some("Living 1, Living 2")
        );
    }

    #[test]
    fn case_matters_only_when_asked() {
        let exact = FindOptions {
            match_case: true,
            ..LOOSE
        };
        assert_eq!(replace_in("kitchen", "Kitchen", "x", exact), None);
        assert_eq!(
            replace_in("kitchen", "Kitchen", "x", LOOSE).as_deref(),
            Some("x")
        );
    }

    #[test]
    fn whole_words_skip_longer_words() {
        let whole = FindOptions {
            whole_words: true,
            ..LOOSE
        };
        assert_eq!(
            replace_in("Kitchens and Kitchen", "Kitchen", "x", whole).as_deref(),
            Some("Kitchens and x")
        );
    }

    #[test]
    fn fields_are_left_alone() {
        assert_eq!(
            replace_in("%<Kitchen>% Kitchen", "Kitchen", "Living", LOOSE).as_deref(),
            Some("%<Kitchen>% Living")
        );
    }

    #[test]
    fn a_replacement_equal_to_the_find_changes_nothing() {
        assert_eq!(replace_in("Kitchen", "Kitchen", "Kitchen", LOOSE), None);
        assert_eq!(
            replace_in("kitchen", "Kitchen", "Kitchen", LOOSE).as_deref(),
            Some("Kitchen")
        );
    }

    #[test]
    fn an_empty_find_matches_nothing() {
        assert_eq!(replace_in("abc", "", "x", LOOSE), None);
    }
}
