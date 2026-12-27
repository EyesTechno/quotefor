//! Finds where a construction that is kept whole ends. Each function gets the text from its first character, and
//! answers how many bytes it takes, or `None` if it is not closed.

/// `'...'`
pub fn single(text: &str) -> Option<usize> {
    text[1..].find('\'').map(|end| end + 2)
}

/// `$'...'`, where `\'` does not close.
pub fn ansi_c(text: &str) -> Option<usize> {
    closed_by(text, 2, '\'')
}

/// A command between backticks.
pub fn backticks(text: &str) -> Option<usize> {
    closed_by(text, 1, '`')
}

fn closed_by(text: &str, start: usize, close: char) -> Option<usize> {
    let mut position = start;
    while let Some(character) = text[position..].chars().next() {
        if character == close {
            return Some(position + 1);
        }
        position += width_with_escape(&text[position..]);
    }
    None
}

/// `${...}`
pub fn braces(text: &str) -> Option<usize> {
    let mut position = 2;
    loop {
        let rest = &text[position..];
        position += match rest.chars().next()? {
            '}' => return Some(position + 1),
            _ => width_of_nested(rest)?,
        };
    }
}

/// `$((...))` or `((...))`. It is `None` too for `$( (a); (b) )`, which only looks like one.
pub fn arithmetic(text: &str) -> Option<usize> {
    let mut position = text.find("((")? + 2;
    let mut depth = 0;
    loop {
        let rest = &text[position..];
        match rest.chars().next()? {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ')' => return rest.starts_with("))").then_some(position + 2),
            _ => {
                position += width_of_nested(rest)?;
                continue;
            }
        }
        position += 1;
    }
}

/// `$(...)`, inside something that is kept whole.
fn command(text: &str) -> Option<usize> {
    let mut position = 2;
    let mut depth = 0;
    loop {
        let rest = &text[position..];
        position += match rest.chars().next()? {
            ')' if depth == 0 => return Some(position + 1),
            ')' => {
                depth -= 1;
                1
            }
            '(' => {
                depth += 1;
                1
            }
            '\'' => single(rest)?,
            _ => width_of_nested(rest)?,
        };
    }
}

fn double(text: &str) -> Option<usize> {
    let mut position = 1;
    loop {
        let rest = &text[position..];
        position += match rest.chars().next()? {
            '"' => return Some(position + 1),
            _ => width_of_nested(rest)?,
        };
    }
}

fn width_of_nested(text: &str) -> Option<usize> {
    match text.chars().next()? {
        '"' => double(text),
        '`' => backticks(text),
        '$' if text.starts_with("${") => braces(text),
        '$' if text.starts_with("$(") => command(text),
        _ => Some(width_with_escape(text)),
    }
}

/// The width of the first character, or of the first two if the first is a backslash.
fn width_with_escape(text: &str) -> usize {
    let mut characters = text.chars();
    let first = characters.next().map_or(0, char::len_utf8);
    match text.starts_with('\\') {
        true => first + characters.next().map_or(0, char::len_utf8),
        false => first,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn braces_can_have_quotes_and_other_braces_inside() {
        assert_eq!(braces("${a:-${b}} c"), Some(10));
        assert_eq!(braces("${a:-\"}\"} c"), Some(9));
        assert_eq!(braces("${a"), None);
    }

    #[test]
    fn two_groups_in_a_command_are_not_arithmetic() {
        assert_eq!(arithmetic("$((1 + (2)))"), Some(12));
        assert_eq!(arithmetic("$((a); (b))"), None);
    }

    #[test]
    fn an_escaped_quote_does_not_close() {
        assert_eq!(ansi_c(r"$'a\'b' c"), Some(7));
    }
}
