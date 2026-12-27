//! systemd splits the line in words, without its quotes, and then replaces the `%` and the `$` of each one.

use super::systemd_words::split;
use crate::shell::{quoted, tokens, word, Kind};

/// Before the program, they change how systemd starts it.
const PREFIXES: [char; 6] = ['-', '@', ':', '+', '!', '|'];
const SHELLS: [&str; 6] = ["sh", "bash", "/bin/sh", "/bin/bash", "/usr/bin/sh", "/usr/bin/bash"];

pub fn read(line: &str) -> Result<String, String> {
    let line = line.trim().replace("\\\n", " ");
    if line.contains('\n') {
        return Err("give only one line of the unit".to_string());
    }
    let words = split(without_key(&line).trim_start_matches(PREFIXES))?;
    let words = words.iter().map(|text| without_specifiers(text)).collect::<Result<Vec<_>, _>>()?;
    if let Some(name) = words.iter().find_map(|text| wrong_variable(text)) {
        return Err(format!("systemd takes all of {name} for the name of a variable: write $$ for a normal dollar"));
    }
    match words.as_slice() {
        // The shell of the terminal can run the script itself.
        [shell, option, script] if SHELLS.contains(&shell.as_str()) && option == "-c" => Ok(script.replace("$$", "$")),
        [program, arguments @ ..] => {
            let arguments = arguments.iter().map(|text| argument(text));
            Ok(std::iter::once(program_word(program)).chain(arguments).collect::<Vec<_>>().join(" "))
        }
        [] => Ok(String::new()),
    }
}

/// The line can be only the command, or start with `ExecStart=` or another key.
fn without_key(line: &str) -> &str {
    match line.split_once('=') {
        Some((key, command)) if key.trim_end().starts_with("Exec") && !key.trim_end().contains(' ') => {
            command.trim_start()
        }
        _ => line,
    }
}

/// `%%` is a normal one, and `%h` has a value that only systemd knows.
fn without_specifiers(text: &str) -> Result<String, String> {
    let mut written = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        written.push(character);
        if character != '%' || characters.next_if_eq(&'%').is_some() {
            continue;
        }
        if let Some(specifier) = characters.peek().filter(|next| next.is_ascii_alphanumeric()) {
            let advice = "write %% for a normal one, or the value in its place, and try again";
            return Err(format!("systemd looks for its own value of %{specifier}: {advice}"));
        }
    }
    Ok(written)
}

/// `$NAME` can only be a whole word: in `$HOME/bin`, systemd looks for a variable called `HOME/bin`. In the same way,
/// `${name%.txt}` is a variable with that name.
fn wrong_variable(text: &str) -> Option<&str> {
    if let Some(name) = text.strip_prefix('$').filter(|name| !name.starts_with(['$', '{'])) {
        return (!is_variable_name(name)).then_some(text);
    }
    let mut rest = text;
    while let Some(position) = rest.find('$') {
        let from_dollar = &rest[position..];
        rest = match from_dollar.strip_prefix("${").and_then(|inside| inside.split_once('}')) {
            Some((name, _)) if !is_variable_name(name) => return Some(&from_dollar[..name.len() + "${}".len()]),
            Some((_, after)) => after,
            None => from_dollar.strip_prefix("$$").unwrap_or(&from_dollar[1..]),
        };
    }
    None
}

fn is_variable_name(name: &str) -> bool {
    name.starts_with(|character: char| character == '_' || character.is_ascii_alphabetic())
        && name.chars().all(|character| character == '_' || character.is_ascii_alphanumeric())
}

/// A program with the name of a word of the shell, such as `time`, needs quotes in a terminal.
fn program_word(program: &str) -> String {
    let is_keyword = tokens(program).is_ok_and(|pieces| pieces.iter().any(|piece| piece.kind == Kind::Keyword));
    if is_keyword {
        quoted(program)
    } else {
        argument(program)
    }
}

/// systemd replaces `${NAME}` in any part of a word, and `$NAME` only if it is the whole word.
fn argument(text: &str) -> String {
    if text.strip_prefix('$').is_some_and(is_variable_name) {
        return text.to_string();
    }
    let pieces: Vec<&str> = text.split("$$").collect();
    if !pieces.iter().any(|piece| piece.contains("${")) {
        return word(&text.replace("$$", "$"));
    }
    let written: Vec<String> = pieces.iter().map(|piece| with_variables(piece)).collect();
    format!("\"{}\"", written.join("\\$"))
}

/// For double quotes, where only the `${` of the text keeps its meaning.
fn with_variables(text: &str) -> String {
    let escaped = text.replace('\\', r"\\").replace('"', "\\\"").replace('`', "\\`");
    escaped.replace('$', "\\$").replace("\\${", "${")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(line: &str, expected: &str) {
        assert_eq!(read(line).unwrap(), expected);
    }

    #[test]
    fn a_program_keeps_its_words() {
        check(r#"ExecStart=/usr/sbin/nginx -g "daemon off;""#, "/usr/sbin/nginx -g 'daemon off;'");
        check("ExecStartPre=-/bin/rm \\\n  -f a\\x20b", "/bin/rm -f 'a b'");
        check(r"date +%%F '$$5'", "date +%F '$5'");
        check(r"find a -exec b \;", "find a -exec b ';'");
    }

    #[test]
    fn the_script_of_a_shell_goes_alone() {
        check(r#"ExecStart=/bin/sh -c 'echo "$$HOME" | sed s/\\./-/'"#, r#"echo "$HOME" | sed s/\./-/"#);
    }

    #[test]
    fn variables_get_their_value_in_the_same_words() {
        check("run $OPTIONS --home=${HOME}/a", "run $OPTIONS \"--home=${HOME}/a\"");
        check("run 'a$b $$c ${D}'", r#"run "a\$b \$c ${D}""#);
    }

    #[test]
    fn a_dollar_that_does_not_end_after_its_name_is_an_error() {
        assert!(read("ExecStart=sh -c '$HOME/bin/run'").unwrap_err().contains("all of $HOME/bin/run"));
        assert!(read("ExecStart=echo $1").unwrap_err().contains("all of $1"));
        assert!(read("ExecStart=sh -c 'echo ${a%.txt}'").unwrap_err().contains("all of ${a%.txt}"));
        check("ExecStart=sh -c 'echo $${a%%.txt}'", "echo ${a%.txt}");
    }

    #[test]
    fn a_program_called_as_a_word_of_the_shell_gets_quotes() {
        check("ExecStart=time -v ls", "'time' -v ls");
    }

    #[test]
    fn a_specifier_is_an_error() {
        assert!(read("ExecStart=run %h/a").unwrap_err().contains("%h"));
        assert!(read("ExecStart=date +%c").unwrap_err().contains("%c"));
    }
}
