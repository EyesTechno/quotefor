//! The words of a command that does not need a shell, such as `nginx -g 'daemon off;'`.

use super::lexer::tokens;
use super::token::{Kind, Token};

/// Commands that are inside the shell, and are not programs. `echo`, `test` and others are both.
const ONLY_IN_THE_SHELL: &[&str] = &[
    ".",
    ":",
    "alias",
    "bg",
    "bind",
    "break",
    "builtin",
    "caller",
    "cd",
    "command",
    "compgen",
    "complete",
    "continue",
    "declare",
    "dirs",
    "disown",
    "enable",
    "eval",
    "exec",
    "exit",
    "export",
    "fc",
    "fg",
    "getopts",
    "hash",
    "help",
    "history",
    "jobs",
    "let",
    "local",
    "logout",
    "mapfile",
    "popd",
    "pushd",
    "read",
    "readarray",
    "readonly",
    "return",
    "set",
    "shift",
    "shopt",
    "source",
    "trap",
    "type",
    "typeset",
    "ulimit",
    "umask",
    "unalias",
    "unset",
    "wait",
];
/// The shell can replace a word with these by the names of files, or by several words.
const CAN_EXPAND: [char; 6] = ['*', '?', '[', '{', '~', '!'];

/// `None` if the command has anything that only a shell understands.
pub fn words_without_shell(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut is_inside_word = false;
    for piece in tokens(command).ok()? {
        match piece.kind {
            Kind::Continuation => continue,
            Kind::Blank => {
                is_inside_word = false;
                continue;
            }
            _ => {}
        }
        let text = literal(&piece)?;
        if !is_inside_word {
            words.push(String::new());
            is_inside_word = true;
        }
        words.last_mut()?.push_str(text);
    }
    let program = words.first()?;
    let needs_shell =
        program.is_empty() || program.contains(['=', '$']) || ONLY_IN_THE_SHELL.contains(&program.as_str());
    (!needs_shell).then_some(words)
}

/// What a piece leaves in its word, without quotes.
fn literal<'a>(piece: &Token<'a>) -> Option<&'a str> {
    let text = piece.text;
    match piece.kind {
        Kind::Plain if text.contains(CAN_EXPAND) => None,
        Kind::Plain | Kind::DoubleText => Some(text),
        Kind::Escape | Kind::DoubleEscape => Some(&text[1..]),
        Kind::Single => Some(&text[1..text.len() - 1]),
        Kind::DoubleQuote if text == "\"" => Some(""),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_go_away_and_words_stay() {
        let words = words_without_shell(r#"nginx -g 'daemon off;' "a \"b\"" c\ d ''"#).unwrap();
        assert_eq!(words, ["nginx", "-g", "daemon off;", "a \"b\"", "c d", ""]);
    }

    #[test]
    fn a_word_can_go_on_in_the_next_line() {
        assert_eq!(words_without_shell("ls \\\n  -l\\\na").unwrap(), ["ls", "-la"]);
    }

    #[test]
    fn what_only_a_shell_understands_needs_one() {
        for command in ["ls | wc", "echo $HOME", "ls *.txt", "cd /srv", "A=1 make", "ls ~", "a; b", "echo {a,b}"] {
            assert_eq!(words_without_shell(command), None, "{command}");
        }
    }
}
