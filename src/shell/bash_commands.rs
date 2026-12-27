//! Finds the commands, and the options of commands, that bash has inside and `sh` does not.

use super::token::{Kind, Token};

const BASH_COMMANDS: [&str; 14] = [
    "source",
    "declare",
    "typeset",
    "shopt",
    "mapfile",
    "readarray",
    "let",
    "pushd",
    "popd",
    "dirs",
    "disown",
    "enable",
    "compgen",
    "builtin",
];
/// Commands that `sh` has too, with the letters of the options that it does not have.
const BASH_FLAGS: [(&str, &str); 10] = [
    ("read", "adeinNpstu"),
    ("export", "fn"),
    ("printf", "v"),
    ("local", "aAgiIlnrux"),
    ("readonly", "aAf"),
    ("type", "aftpP"),
    ("wait", "fnp"),
    ("exec", "acl"),
    ("set", "BEHPT"),
    ("[", "v"),
];
const BASH_TRAPS: [&str; 3] = ["ERR", "DEBUG", "RETURN"];
/// `sh` writes these as they are, in place of what they mean.
const BASH_FORMATS: [&str; 3] = ["%q", "%(", r"\x"];

/// Looks at the first word of each command, and at what comes after it.
pub fn has_bash_command(pieces: &[Token]) -> bool {
    let mut command: Option<&str> = None;
    // The ones that go on after a `$(...)` that is inside them.
    let mut outer_commands: Vec<Option<&str>> = Vec::new();
    let mut previous: Option<&Token> = None;
    for (index, piece) in pieces.iter().enumerate() {
        if piece.kind == Kind::OpenCommand {
            outer_commands.push(command.take());
        } else if piece.kind == Kind::CloseCommand {
            command = outer_commands.pop().flatten();
        } else if starts_command(piece) {
            command = None;
        }
        if command == Some("printf") && BASH_FORMATS.iter().any(|format| piece.text.contains(format)) {
            return true;
        }
        let is_word = piece.kind == Kind::Plain && !previous.is_some_and(Token::leaves_word_open);
        previous = Some(piece);
        if !is_word {
            continue;
        }
        let is_whole_word = !pieces.get(index + 1).is_some_and(Token::is_part_of_word);
        match command {
            None if piece.text.contains("+=") => return true,
            None if piece.text.contains('=') => {}
            None => {
                command = Some(piece.text);
                if is_whole_word && BASH_COMMANDS.contains(&piece.text) {
                    return true;
                }
            }
            Some(command) if is_bash_argument(command, piece.text) => return true,
            Some(_) => {}
        }
    }
    false
}

fn starts_command(piece: &Token) -> bool {
    let is_control = piece.kind == Kind::Operator && piece.text.starts_with(['|', '&', ';']);
    is_control
        || matches!(
            piece.kind,
            Kind::Newline
                | Kind::Keyword
                | Kind::OpenGroup
                | Kind::CloseGroup
                | Kind::PatternEnd
                | Kind::FunctionParens
        )
}

fn is_bash_argument(command: &str, argument: &str) -> bool {
    match command {
        "echo" => is_echo_flag(argument),
        "kill" => argument.trim_start_matches('-').starts_with("SIG"),
        "trap" => argument.starts_with("SIG") || BASH_TRAPS.contains(&argument),
        "[" | "test" if matches!(argument, "==" | "=~") => true,
        "set" if argument == "pipefail" => true,
        "test" => has_bash_flag("[", argument),
        _ => has_bash_flag(command, argument),
    }
}

/// `echo` takes any other text that starts with a `-` as text.
fn is_echo_flag(argument: &str) -> bool {
    let letters = argument.strip_prefix('-').unwrap_or_default();
    letters.contains(['e', 'E']) && letters.trim_matches(['n', 'e', 'E']).is_empty()
}

/// Also when it goes with others, as in `read -rsn1`.
fn has_bash_flag(command: &str, argument: &str) -> bool {
    let Some(flags) = argument.strip_prefix('-') else { return false };
    let Some((_, bash_flags)) = BASH_FLAGS.iter().find(|(name, _)| *name == command) else { return false };
    flags.chars().take_while(char::is_ascii_alphabetic).any(|flag| bash_flags.contains(flag))
}
