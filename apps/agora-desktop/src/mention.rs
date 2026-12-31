// SPDX-License-Identifier: MIT OR Apache-2.0
//! `@` completion in the composer: which name is being typed, who matches it, and the text that
//! replaces it. Pure functions on characters, so the cursor never lands inside a character.

/// Most people offered at once.
pub const MAX_SUGGESTIONS: usize = 6;

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '_' | '-')
}

/// The `@name` being typed just before `cursor` (a character index): where its `@` is, and the
/// letters after it. `None` when the cursor is not at the end of a mention, or when the `@` is part
/// of a word such as an email address.
pub fn fragment(text: &str, cursor: usize) -> Option<(usize, String)> {
    let before: Vec<char> = text.chars().take(cursor).collect();
    let mut i = before.len();
    while i > 0 && is_name_char(*before.get(i - 1)?) {
        i -= 1;
    }
    if i == 0 || *before.get(i - 1)? != '@' {
        return None;
    }
    let at = i - 1;
    if at > 0 && !before.get(at - 1)?.is_whitespace() {
        return None;
    }
    let typed: String = before.get(i..)?.iter().collect();
    Some((at, typed))
}

/// Whether `username` or `display_name` starts a word with `typed` (case-insensitive).
pub fn matches(typed: &str, username: &str, display_name: &str) -> bool {
    let typed = typed.to_lowercase();
    if typed.is_empty() {
        return true;
    }
    username.to_lowercase().starts_with(&typed)
        || display_name
            .to_lowercase()
            .split_whitespace()
            .any(|w| w.starts_with(&typed))
}

/// Whether `text` names `username` with an `@`, as a whole word: `@ana.` names Ana and
/// `@anabel` or `@ana.garcia` do not.
pub fn names(text: &str, username: &str) -> bool {
    if username.is_empty() {
        return false;
    }
    let text = text.to_lowercase();
    let needle = format!("@{}", username.to_lowercase());
    text.match_indices(&needle).any(|(at, found)| {
        let before = text.get(..at).and_then(|s| s.chars().next_back());
        let mut after = text.get(at + found.len()..).unwrap_or_default().chars();
        let ends = match after.next() {
            None => true,
            // A full stop ends the sentence unless the name goes on after it.
            Some('.') => !after.next().is_some_and(char::is_alphanumeric),
            Some(c) => !is_name_char(c),
        };
        ends && !before.is_some_and(is_name_char)
    })
}

/// Replace the `@typed` that starts at character `at` and ends at `cursor` with `@username `.
/// Returns the new cursor, after the name and its space.
pub fn complete(text: &mut String, at: usize, cursor: usize, username: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let end = cursor.min(chars.len());
    let start = at.min(end);
    let head: String = chars.get(..start).unwrap_or_default().iter().collect();
    let tail: String = chars.get(end..).unwrap_or_default().iter().collect();
    // A space after the name, unless the text goes on with a space or punctuation already.
    let space = tail.chars().next().is_none_or(|c| c.is_alphanumeric());
    let insert = if space {
        format!("@{username} ")
    } else {
        format!("@{username}")
    };
    let new_cursor = head.chars().count() + insert.chars().count();
    *text = format!("{head}{insert}{tail}");
    new_cursor
}

/// Put `piece` at character `cursor` (or at the end when the cursor is unknown). Returns the
/// cursor after it.
pub fn insert(text: &mut String, cursor: Option<usize>, piece: &str) -> usize {
    let total = text.chars().count();
    let at = cursor.unwrap_or(total).min(total);
    let byte = text
        .char_indices()
        .nth(at)
        .map(|(b, _)| b)
        .unwrap_or(text.len());
    text.insert_str(byte, piece);
    at + piece.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_person_only_as_a_whole_word() {
        for text in ["@ana", "hola @Ana, ¿vienes?", "gracias @ana.", "(@ana)"] {
            assert!(names(text, "ana"), "{text}");
        }
        for text in ["@anabel", "@ana.garcia", "correo@ana.es", "ana", "@an"] {
            assert!(!names(text, "ana"), "{text}");
        }
        assert!(!names("@ana", ""));
    }

    #[test]
    fn finds_the_mention_being_typed() {
        assert_eq!(fragment("hola @ma", 8), Some((5, "ma".to_string())));
        assert_eq!(fragment("@", 1), Some((0, String::new())));
        assert_eq!(fragment("hola @ma y", 10), None);
        assert_eq!(fragment("hola @ma y", 8), Some((5, "ma".to_string())));
    }

    #[test]
    fn an_email_address_is_not_a_mention() {
        assert_eq!(fragment("ana@exam", 8), None);
        assert_eq!(fragment("(@ana", 5), None);
    }

    #[test]
    fn works_with_accents_and_a_cursor_past_the_end() {
        assert_eq!(fragment("¡hola @ñu", 9), Some((6, "ñu".to_string())));
        assert_eq!(fragment("@ana", 99), Some((0, "ana".to_string())));
        assert_eq!(fragment("", 0), None);
    }

    #[test]
    fn matches_a_username_or_any_word_of_the_name() {
        assert!(matches("ma", "marta", "Marta Iglesias"));
        assert!(matches("igl", "marta", "Marta Iglesias"));
        assert!(!matches("arta", "marta", "Marta Iglesias"));
        assert!(matches("", "marta", "Marta Iglesias"));
    }

    #[test]
    fn completing_replaces_the_fragment_and_keeps_the_rest() {
        let mut text = "hola @ma, qué tal".to_string();
        let cursor = complete(&mut text, 5, 8, "marta");
        assert_eq!(text, "hola @marta, qué tal");
        assert_eq!(cursor, 11);
        let mut text = "hola @ma qué".to_string();
        assert_eq!(complete(&mut text, 5, 8, "marta"), 11);
        assert_eq!(text, "hola @marta qué");
        let mut text = "@".to_string();
        assert_eq!(complete(&mut text, 0, 1, "luis"), 6);
        assert_eq!(text, "@luis ");
    }

    #[test]
    fn inserting_respects_character_boundaries() {
        let mut text = "añb".to_string();
        assert_eq!(insert(&mut text, Some(2), "🎉"), 3);
        assert_eq!(text, "añ🎉b");
        assert_eq!(insert(&mut text, None, "!"), 5);
        assert_eq!(text, "añ🎉b!");
        assert_eq!(insert(&mut text, Some(99), "?"), 6);
    }
}
