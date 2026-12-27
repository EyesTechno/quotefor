//! In a crontab, the first `%` without a backslash ends the command, and what comes after it is the input.

use super::Found;
use crate::shell::{tokens, words_without_shell};

const FIELDS: usize = 5;
/// The minute and the hour have only these characters. The other fields can have names too, such as `MON`.
const FIELD_CHARACTERS: &str = "0123456789*/,-~";
const CUT_NOTE: &str = "cron ends the command at a % without a backslash, and gives it the rest as its input";
const BACKSLASH_NOTE: &str = r"the cron of Debian and Ubuntu reads \\ as one backslash, as here; others leave two";

pub fn read(line: &str) -> Result<Found, String> {
    let line = line.trim();
    if line.contains('\n') {
        return Err("give only one line of the crontab".to_string());
    }
    let (command, input) = split_input(without_schedule(line));
    let command = command.trim_end().to_string();
    let Some(input) = input else {
        let note = line.contains(r"\\").then_some(BACKSLASH_NOTE);
        return Ok(Found { command, note });
    };
    if tokens(&command).is_err() {
        return Err(format!("{CUT_NOTE}: write \\% if it is part of the command"));
    }
    Ok(Found { command: with_input(&command, &input), note: Some(CUT_NOTE) })
}

/// `0 3 * * *`, `@daily` or nothing goes before the command.
fn without_schedule(line: &str) -> &str {
    if line.starts_with('@') {
        return line.split_once([' ', '\t']).map_or("", |(_, command)| command.trim_start());
    }
    let mut rest = line;
    for index in 0..FIELDS {
        let Some((field, after)) = rest.split_once([' ', '\t']) else { return line };
        let can_have_names = index >= 2;
        let is_field = |character: char| {
            FIELD_CHARACTERS.contains(character) || can_have_names && character.is_ascii_alphanumeric()
        };
        if !field.chars().all(is_field) {
            return line;
        }
        rest = after.trim_start();
    }
    rest
}

fn split_input(text: &str) -> (String, Option<String>) {
    let mut command = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '%' => return (command, Some(input(characters.as_str()))),
            '\\' => match characters.next() {
                Some(escaped @ ('%' | '\\')) => command.push(escaped),
                other => {
                    command.push('\\');
                    command.extend(other);
                }
            },
            _ => command.push(character),
        }
    }
    (command, None)
}

/// There, each `%` is the end of a line.
fn input(text: &str) -> String {
    const PERCENT: &str = "\0";
    text.replace(r"\%", PERCENT).replace('%', "\n").replace(PERCENT, "%")
}

fn with_input(command: &str, input: &str) -> String {
    let mut delimiter = "EOF".to_string();
    while input.lines().any(|line| line == delimiter) {
        delimiter.push('_');
    }
    let document = format!("<<'{delimiter}'\n{input}\n{delimiter}");
    if words_without_shell(command).is_some() {
        format!("{command} {document}")
    } else {
        format!("{{ {command}\n}} {document}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(line: &str, expected: &str) {
        assert_eq!(read(line).unwrap().command, expected);
    }

    #[test]
    fn the_schedule_goes_away() {
        check("0 3 * * * ls", "ls");
        check("*/5\t0-6,22 1 JAN MON-FRI  ls -l", "ls -l");
        check("@daily ls", "ls");
        check("ls 1 2 3 4 5 6", "ls 1 2 3 4 5 6");
        check("7z x a b c d", "7z x a b c d");
    }

    #[test]
    fn a_percent_loses_its_backslash() {
        check(r"0 3 * * * date '+\%F \%T'", "date '+%F %T'");
        check(r"@daily sed 's/\./-/' a", r"sed 's/\./-/' a");
    }

    #[test]
    fn what_comes_after_a_percent_is_the_input() {
        check("0 3 * * * mail me%Hello%100\\% done", "mail me <<'EOF'\nHello\n100% done\nEOF");
        check("0 3 * * * cat | wc%a", "{ cat | wc\n} <<'EOF'\na\nEOF");
        assert_eq!(read("0 3 * * * date +%F").unwrap().note, Some(CUT_NOTE));
    }

    #[test]
    fn a_command_that_cron_cuts_is_an_error() {
        assert!(read("0 3 * * * touch \"$(date +%F)\"").unwrap_err().contains(r"write \%"));
    }
}
