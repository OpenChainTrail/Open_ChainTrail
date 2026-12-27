//! Text that can read as something it is not (ADR-0090): characters that change the order text
//! is shown in, and characters that show nothing. One check for every place text comes in: typed
//! in the app, read from a label pack, or imported with a case file.
//!
//! "Coin" + RIGHT-TO-LEFT OVERRIDE + "esab" + POP DIRECTIONAL FORMATTING is shown as "Coinbase";
//! "Bin" + ZERO WIDTH SPACE + "ance" looks like "Binance" and is not the same name.

/// A character that changes the order in which the text around it is shown: the embedding,
/// override and isolate controls (U+202A to U+202E, U+2066 to U+2069).
pub fn reorders(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// A character that shows nothing, or only a mark of direction: the zero-width space, non-joiner
/// and joiner, the left-to-right and right-to-left marks, the word joiner and invisible operators,
/// the byte-order mark, the soft hyphen, the Arabic letter mark and the Mongolian vowel separator.
pub fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{2060}'..='\u{2064}'
            | '\u{FEFF}'
            | '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
    )
}

/// The first character in `s` that reorders text or shows nothing: what a name (a label, an
/// entity) must never hold.
pub fn hidden_char(s: &str) -> Option<char> {
    s.chars().find(|&c| reorders(c) || invisible(c))
}

/// The first character in `s` that reorders text: what no text may hold, a person's own words
/// included (they may need the invisible joiners and marks of their script).
pub fn reordering_char(s: &str) -> Option<char> {
    s.chars().find(|&c| reorders(c))
}

/// What the character is, in words, with its code: "a text-direction character (a right-to-left
/// override, U+202E)".
pub fn describe(c: char) -> String {
    let name = match c {
        '\u{202A}' => "a left-to-right embedding",
        '\u{202B}' => "a right-to-left embedding",
        '\u{202C}' => "a pop directional formatting",
        '\u{202D}' => "a left-to-right override",
        '\u{202E}' => "a right-to-left override",
        '\u{2066}' => "a left-to-right isolate",
        '\u{2067}' => "a right-to-left isolate",
        '\u{2068}' => "a first strong isolate",
        '\u{2069}' => "a pop directional isolate",
        '\u{200B}' => "a zero-width space",
        '\u{200C}' => "a zero-width non-joiner",
        '\u{200D}' => "a zero-width joiner",
        '\u{200E}' => "a left-to-right mark",
        '\u{200F}' => "a right-to-left mark",
        '\u{2060}' => "a word joiner",
        '\u{FEFF}' => "a zero-width no-break space",
        '\u{00AD}' => "a soft hyphen",
        '\u{061C}' => "an Arabic letter mark",
        '\u{180E}' => "a Mongolian vowel separator",
        _ => "an invisible character",
    };
    let kind = if reorders(c) {
        "a text-direction character"
    } else {
        "an invisible character"
    };
    format!("{kind} ({name}, U+{:04X})", c as u32)
}

/// Why such text is refused, after what holds it: "The entity name holds a text-direction
/// character (…). Such a character can make text read as something it is not, …".
pub fn refusal(what: &str, c: char) -> String {
    format!(
        "{what} holds {}. Such a character can make text read as something it is not (another name, or letters in another order), so OpenChainTrail does not take it.",
        describe(c)
    )
}

/// `s` with each such character written as its code (`<U+202E>`), so a message that quotes the
/// text shows what it holds instead of being reordered by it.
pub fn visible(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if reorders(c) || invisible(c) || c.is_control() {
            out.push_str(&format!("<U+{:04X}>", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// The most characters kept of a name a contract gives itself.
pub const GIVEN_NAME_MAX: usize = 64;

/// A name somebody wrote into a contract (a token's symbol, a contract's name) as the program keeps
/// it: hidden characters written out by [`visible`], and cut with "…" where it is longer than any
/// real one. Cleaned where it is read, so every screen, file and saved case holds the same text.
pub fn given_name(s: &str) -> String {
    let shown = visible(s.trim());
    if shown.chars().count() <= GIVEN_NAME_MAX {
        return shown;
    }
    let mut cut: String = shown.chars().take(GIVEN_NAME_MAX).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_reorders_and_what_shows_nothing() {
        assert_eq!(hidden_char("Coin\u{202E}esab\u{202C}"), Some('\u{202E}'));
        assert_eq!(hidden_char("Bin\u{200B}ance"), Some('\u{200B}'));
        assert_eq!(hidden_char("Binance"), None);
        // Letters of other scripts are not hidden characters.
        assert_eq!(hidden_char("Нобитекс نوبیتکس 币安"), None);
        assert_eq!(reordering_char("می\u{200C}خواهم"), None);
        assert_eq!(hidden_char("می\u{200C}خواهم"), Some('\u{200C}'));
        assert_eq!(reordering_char("a\u{2067}b"), Some('\u{2067}'));
        for c in [
            '\u{FEFF}', '\u{00AD}', '\u{061C}', '\u{180E}', '\u{2064}', '\u{200F}',
        ] {
            assert!(invisible(c) && !reorders(c), "{c:?}");
        }
        for c in '\u{202A}'..='\u{202E}' {
            assert!(reorders(c), "{c:?}");
        }
    }

    #[test]
    fn says_which_character_in_words() {
        assert_eq!(
            describe('\u{202E}'),
            "a text-direction character (a right-to-left override, U+202E)"
        );
        assert_eq!(
            describe('\u{200B}'),
            "an invisible character (a zero-width space, U+200B)"
        );
        let r = refusal("The entity name", '\u{202E}');
        assert!(
            r.starts_with("The entity name holds a text-direction character"),
            "{r}"
        );
        assert_eq!(
            visible("Coin\u{202E}esab\u{202C}"),
            "Coin<U+202E>esab<U+202C>"
        );
        assert_eq!(visible("plain"), "plain");
    }
}
