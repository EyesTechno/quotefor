//! Quotes a text so that a shell reads it as one word.

const SPECIAL_IN_DOUBLE_QUOTES: [char; 4] = ['\\', '"', '$', '`'];

/// Single quotes unless double ones are shorter, because with several levels the single ones grow quickly.
pub fn quoted(text: &str) -> String {
    let single = format!("'{}'", text.replace('\'', r"'\''"));
    // Interactive shells replace `!` inside double quotes.
    if !text.contains('\'') || text.contains('!') {
        return single;
    }
    let double = in_double_quotes(text);
    if double.len() < single.len() {
        double
    } else {
        single
    }
}

/// The text as one word, without quotes when it does not need them.
pub fn word(text: &str) -> String {
    let is_simple = |character: char| character.is_ascii_alphanumeric() || "@%_+:,=./-".contains(character);
    if !text.is_empty() && text.chars().all(is_simple) {
        text.to_string()
    } else {
        quoted(text)
    }
}

fn in_double_quotes(text: &str) -> String {
    let mut quoted = String::from("\"");
    for character in text.chars() {
        if SPECIAL_IN_DOUBLE_QUOTES.contains(&character) {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_quotes_are_the_first_choice() {
        assert_eq!(quoted("echo \"$HOME\""), r#"'echo "$HOME"'"#);
    }

    #[test]
    fn double_quotes_are_used_when_they_are_shorter() {
        assert_eq!(quoted("awk '{print}'"), r#""awk '{print}'""#);
        assert_eq!(quoted("awk '{print $1 $2 $3 $4 $5 $6 $7 $8}'"), r"'awk '\''{print $1 $2 $3 $4 $5 $6 $7 $8}'\'''");
    }

    #[test]
    fn a_word_gets_quotes_only_if_it_needs_them() {
        assert_eq!(word("--home=/srv/a"), "--home=/srv/a");
        assert_eq!(word("a b"), "'a b'");
        assert_eq!(word(""), "''");
    }

    #[test]
    fn an_exclamation_mark_never_goes_in_double_quotes() {
        assert_eq!(quoted("echo 'hi!'"), r"'echo '\''hi!'\'''");
    }
}
