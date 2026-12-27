//! Which shell a command needs. Many files run it with `sh`, which does not understand everything that bash does.

use super::lexer::tokens;
use super::token::{Kind, Token};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Sh,
    Bash,
}

impl Shell {
    pub fn name(self) -> &'static str {
        match self {
            Shell::Sh => "sh",
            Shell::Bash => "bash",
        }
    }
}

const BASH_KEYWORDS: [&str; 4] = ["[[", "function", "select", "coproc"];
const BASH_OPERATORS: [&str; 6] = ["<<<", "&>", "&>>", "|&", ";&", ";;&"];
const BASH_COMMANDS: [&str; 12] = [
    "source",
    "declare",
    "typeset",
    "shopt",
    "mapfile",
    "readarray",
    "let",
    "pushd",
    "popd",
    "disown",
    "enable",
    "compgen",
];
/// Commands that `sh` has too, with an option that it does not have.
const BASH_OPTIONS: [(&str, &[&str]); 5] = [
    ("read", &["-a", "-d", "-n", "-N", "-p", "-s", "-t", "-ra", "-rd", "-rn", "-rp", "-rs", "-sp", "-rsp"]),
    ("echo", &["-e", "-ne", "-en", "-E"]),
    ("export", &["-f"]),
    ("printf", &["-v"]),
    ("trap", &["ERR", "DEBUG", "RETURN"]),
];
const BASH_VARIABLES: [&str; 8] =
    ["RANDOM", "SECONDS", "PIPESTATUS", "FUNCNAME", "BASH_SOURCE", "BASH_VERSION", "BASH_REMATCH", "EPOCHSECONDS"];

pub fn for_command(pieces: &[Token]) -> Shell {
    let uses_bash = has_bash_shebang(pieces)
        || pieces.iter().any(is_only_in_bash)
        || pieces.windows(2).any(|pair| is_bash_pattern(&pair[0], &pair[1]))
        || has_bash_command(pieces);
    if uses_bash {
        Shell::Bash
    } else {
        Shell::Sh
    }
}

fn has_bash_shebang(pieces: &[Token]) -> bool {
    pieces.first().is_some_and(|piece| piece.text.starts_with("#!") && piece.text.contains("bash"))
}

fn is_only_in_bash(piece: &Token) -> bool {
    match piece.kind {
        Kind::Keyword => piece.is_keyword(&BASH_KEYWORDS),
        Kind::Operator => piece.is_operator(&BASH_OPERATORS),
        Kind::AnsiC => true,
        Kind::DoubleQuote => piece.text == "$\"",
        Kind::OpenCommand => piece.text != "$(",
        Kind::Arithmetic => {
            piece.text.starts_with("((") || ["++", "**", "<<<"].iter().any(|operator| piece.text.contains(operator))
        }
        Kind::Backticks => {
            let inside = piece.text.trim_matches('`').replace(r"\`", "`");
            tokens(&inside).is_ok_and(|pieces| for_command(&pieces) == Shell::Bash)
        }
        Kind::Variable => BASH_VARIABLES.contains(&&piece.text[1..]),
        Kind::Braces => is_bash_expansion(&piece.text[2..piece.text.len() - 1]),
        Kind::Plain => has_brace_list(piece.text),
        _ => false,
    }
}

/// `!(a|b)` or `@(a|b)`
fn is_bash_pattern(before: &Token, group: &Token) -> bool {
    group.kind == Kind::OpenGroup && before.kind == Kind::Plain && before.text.ends_with(['!', '@', '?', '*', '+'])
}

/// `${name/a/b}`,`${name:1:2}`, `${name^^}`, `${name[0]}` or `${!name}`, by what is between the braces.
fn is_bash_expansion(inside: &str) -> bool {
    let name_end = inside.find(|character: char| character != '_' && !character.is_ascii_alphanumeric());
    let (name, operation) = inside.split_at(name_end.unwrap_or(inside.len()));
    if BASH_VARIABLES.contains(&name) || name.is_empty() && operation.len() > 1 && operation.starts_with('!') {
        return true;
    }
    match operation.strip_prefix(':') {
        Some(rest) => !rest.starts_with(['-', '=', '+', '?']),
        None => operation.starts_with(['/', '^', ',', '[', '@']) && !name.is_empty(),
    }
}

/// `{a,b}` or `{1..9}`
fn has_brace_list(text: &str) -> bool {
    let Some((_, after)) = text.split_once('{') else { return false };
    let Some((inside, _)) = after.split_once('}') else { return false };
    inside.contains(',') || inside.contains("..")
}

/// Looks at the first word of each command, and at the options that come after it.
fn has_bash_command(pieces: &[Token]) -> bool {
    let mut command: Option<&str> = None;
    let mut previous: Option<&Token> = None;
    for (index, piece) in pieces.iter().enumerate() {
        if starts_command(piece) {
            command = None;
        }
        let is_word = piece.kind == Kind::Plain && !previous.is_some_and(Token::leaves_word_open);
        previous = Some(piece);
        if !is_word {
            continue;
        }
        let is_whole_word = !pieces.get(index + 1).is_some_and(Token::is_part_of_word);
        match command {
            None if piece.text.contains('=') => {
                let is_list = pieces.get(index + 1).is_some_and(|next| next.kind == Kind::OpenGroup);
                if is_list || piece.text.contains("+=") {
                    return true;
                }
            }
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
                | Kind::OpenCommand
                | Kind::OpenGroup
                | Kind::CloseCommand
                | Kind::CloseGroup
                | Kind::PatternEnd
                | Kind::FunctionParens
        )
}

fn is_bash_argument(command: &str, argument: &str) -> bool {
    let has_option = |(name, options): &(&str, &[&str])| *name == command && options.contains(&argument);
    match command {
        "[" | "test" => argument == "==",
        "set" => argument == "pipefail",
        _ => BASH_OPTIONS.iter().any(has_option),
    }
}

#[cfg(test)]
mod tests {
    use super::super::lexer::tokens;
    use super::*;

    fn shell(command: &str) -> Shell {
        for_command(&tokens(command).unwrap())
    }

    #[test]
    fn common_commands_work_in_sh() {
        for command in [
            "ls | wc -l",
            "echo ${a:-b} ${a%.txt} ${#a} $?",
            "[ $a = b ] && echo '[[ ]]'",
            "find . -name '*.txt' -exec rm {} +",
            "echo source $((1 + 2))",
            "f() { ls; }; f > a 2>&1",
        ] {
            assert_eq!(shell(command), Shell::Sh, "{command}");
        }
    }

    #[test]
    fn what_only_bash_has_needs_bash() {
        for command in [
            "[[ -f a ]]",
            "diff <(ls a) <(ls b)",
            "cat <<< a",
            "echo {1..9}",
            "source env",
            "set -euo pipefail",
            "echo ${a//b/c}",
            "echo ${a:1:2}",
            "echo ${!a}",
            "a=(b c)",
            "ls &> log",
            "echo -e 'a\\tb'",
            "[ a == b ]",
            "read -p Name: name",
            "echo $'a\\tb'",
            "ls !(*.txt)",
            "echo `cat <<< a`",
        ] {
            assert_eq!(shell(command), Shell::Bash, "{command}");
        }
    }
}
