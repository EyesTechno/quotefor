//! In a crontab, `%` ends the command and `\%` is a normal one, also inside quotes. The cron of Debian reads `\\` as
//! one backslash, and others leave the two. So the line never has two backslashes together, nor one before a `%` that
//! the command needs: it says the same with other quotes.

use crate::shell::{for_command, through_printf, tokens, Kind, Token};

/// With a longer one, the cron of Debian does not accept the crontab.
const LONGEST_COMMAND: usize = 998;
/// Closes the double quotes, writes a backslash inside single ones, and opens the double ones again.
const BACKSLASH_BETWEEN_QUOTES: &str = r#""'\'""#;
/// Before these, a backslash inside double quotes does not mean itself, or cron would change it.
const CHANGES_AFTER_BACKSLASH: [char; 6] = ['$', '"', '`', '\\', '%', '\n'];

pub fn line(schedule: Option<&str>, command: &str) -> Result<String, String> {
    let command = escaped(command)?;
    if command.len() > LONGEST_COMMAND {
        let length = command.len();
        return Err(format!("cron accepts {LONGEST_COMMAND} bytes and this has {length}: put it in a script"));
    }
    Ok(match schedule {
        Some(schedule) => format!("{schedule} {command}"),
        None => command,
    })
}

fn escaped(command: &str) -> Result<String, String> {
    let pieces = tokens(command)?;
    if let Some(line) = with_other_quotes(&pieces) {
        return Ok(line);
    }
    let through_printf = through_printf(command, for_command(&pieces));
    with_other_quotes(&tokens(&through_printf)?).ok_or_else(|| "cron would change this command".to_string())
}

/// `None` if there is a backslash that cron would change in a place where the quotes cannot change.
fn with_other_quotes(pieces: &[Token]) -> Option<String> {
    let mut line = String::new();
    for (index, piece) in pieces.iter().enumerate() {
        let next = pieces.get(index + 1).and_then(|next| next.text.chars().next());
        match piece.kind {
            Kind::Escape if piece.text == r"\\" => line.push_str(r"'\'"),
            // Without quotes, `\%` and `%` are the same for the shell.
            Kind::Escape => line.push_str(piece.text),
            Kind::Single => line.push_str(&in_single_quotes(piece.text)),
            Kind::AnsiC => line.push_str(&in_ansi_c_quotes(piece.text)),
            Kind::DoubleEscape | Kind::DoubleText if matches!(piece.text, r"\\" | r"\") => {
                let changes = next.is_some_and(|character| CHANGES_AFTER_BACKSLASH.contains(&character));
                line.push_str(if changes { BACKSLASH_BETWEEN_QUOTES } else { r"\" });
            }
            _ if piece.text.contains(r"\\") || piece.text.contains(r"\%") => return None,
            _ => line.push_str(&piece.text.replace('%', r"\%")),
        }
    }
    Some(line)
}

/// Closes and opens the quotes after a backslash, so that cron does not see it with the next character.
fn in_single_quotes(text: &str) -> String {
    let mut written = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '%' => written.push_str(r"\%"),
            '\\' if matches!(characters.peek(), Some('\\' | '%')) => written.push_str(r"\''"),
            _ => written.push(character),
        }
    }
    written
}

/// Inside `$'...'`, `\134` is a backslash.
fn in_ansi_c_quotes(text: &str) -> String {
    let mut written = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '%' => written.push_str(r"\%"),
            '\\' => match characters.next() {
                Some('\\') => written.push_str(r"\134"),
                Some('%') => written.push_str(r"\134\%"),
                escaped => {
                    written.push('\\');
                    written.extend(escaped);
                }
            },
            _ => written.push(character),
        }
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(command: &str, expected: &str) {
        assert_eq!(line(None, command).unwrap(), expected);
    }

    #[test]
    fn a_percent_gets_a_backslash() {
        check("date +%F", r"date +\%F");
        check("date '+%F %T'", r"date '+\%F \%T'");
    }

    #[test]
    fn a_backslash_before_a_percent_keeps_its_meaning() {
        check(r"date +\%F", r"date +\%F");
        check(r"echo '\%'", r"echo '\''\%'");
        check(r#"echo "\%""#, r#"echo ""'\'"\%""#);
        check(r"echo $'\%'", r"echo $'\134\%'");
    }

    #[test]
    fn two_backslashes_never_go_together() {
        check(r"tr a \\n", r"tr a '\'n");
        check(r"echo 'a\\b'", r"echo 'a\''\b'");
        check(r#"echo "a\\b""#, r#"echo "a\b""#);
        check(r#"echo "a\\$b""#, r#"echo "a"'\'"$b""#);
        check(r"echo $'a\\b'", r"echo $'a\134b'");
    }

    #[test]
    fn what_cannot_change_its_quotes_goes_through_printf() {
        check(r"echo ${a%\%}", r#"sh -c "$(printf 'echo ${a\%\%\134\%\%}')""#);
    }

    #[test]
    fn a_command_that_cron_would_refuse_is_an_error() {
        assert!(line(None, &"a".repeat(998)).is_ok());
        assert!(line(None, &"a".repeat(999)).unwrap_err().contains("999"));
    }

    #[test]
    fn the_schedule_goes_first() {
        assert_eq!(line(Some("0 3 * * *"), "ls").unwrap(), "0 3 * * * ls");
    }
}
