//! Which shell a command needs. Many files run it with `sh`, which does not understand everything that bash does.

use super::bash_commands::has_bash_command;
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

    fn bash_if(needs_bash: bool) -> Shell {
        if needs_bash {
            Shell::Bash
        } else {
            Shell::Sh
        }
    }
}

/// `time` is here because in many systems it is only a word of bash, and not a program.
const BASH_KEYWORDS: [&str; 5] = ["[[", "function", "select", "coproc", "time"];
const BASH_OPERATORS: [&str; 6] = ["<<<", "&>", "&>>", "|&", ";&", ";;&"];
/// In `sh` they are empty, and it does not say it.
const BASH_VARIABLES: [&str; 24] = [
    "RANDOM",
    "SRANDOM",
    "SECONDS",
    "EPOCHSECONDS",
    "EPOCHREALTIME",
    "UID",
    "EUID",
    "GROUPS",
    "REPLY",
    "OSTYPE",
    "HOSTTYPE",
    "MACHTYPE",
    "PIPESTATUS",
    "FUNCNAME",
    "DIRSTACK",
    "BASH",
    "BASHPID",
    "BASHOPTS",
    "BASH_COMMAND",
    "BASH_LINENO",
    "BASH_REMATCH",
    "BASH_SOURCE",
    "BASH_VERSINFO",
    "BASH_VERSION",
];
/// Bash gives it a value, and a container has it already for every program.
const HOST_NAME: &str = "HOSTNAME";
/// Bash opens a connection when a command reads or writes there.
const BASH_CONNECTIONS: [&str; 2] = ["/dev/tcp/", "/dev/udp/"];

/// The shell for a command that runs in a machine.
pub fn for_command(pieces: &[Token]) -> Shell {
    Shell::bash_if(needs_bash(pieces) || pieces.iter().any(|piece| variable_name(piece) == Some(HOST_NAME)))
}

/// The shell for a command that runs in a container, where often there is no bash.
pub fn for_container(pieces: &[Token]) -> Shell {
    Shell::bash_if(needs_bash(pieces))
}

fn needs_bash(pieces: &[Token]) -> bool {
    has_bash_shebang(pieces)
        || pieces.iter().any(is_only_in_bash)
        || pieces.windows(2).any(|pair| is_bash_pair(&pair[0], &pair[1]))
        || (0..pieces.len()).any(|index| only_reads_a_file(&pieces[index..]) || writes_errors_too(&pieces[index..]))
        || has_bash_command(pieces)
}

fn has_bash_shebang(pieces: &[Token]) -> bool {
    pieces.first().is_some_and(|piece| piece.text.starts_with("#!") && piece.text.contains("bash"))
}

fn is_only_in_bash(piece: &Token) -> bool {
    if variable_name(piece).is_some_and(|name| BASH_VARIABLES.contains(&name)) {
        return true;
    }
    match piece.kind {
        Kind::Keyword => piece.is_keyword(&BASH_KEYWORDS),
        Kind::Operator => piece.is_operator(&BASH_OPERATORS),
        Kind::AnsiC => true,
        Kind::DoubleQuote => piece.text == "$\"",
        Kind::OpenCommand => piece.text != "$(",
        Kind::Arithmetic => is_bash_arithmetic(piece.text),
        Kind::Backticks => {
            let inside = piece.text.trim_matches('`').replace(r"\`", "`");
            tokens(&inside).is_ok_and(|pieces| needs_bash(&pieces))
        }
        Kind::Braces => is_bash_expansion(&piece.text[2..piece.text.len() - 1]),
        Kind::Plain => has_brace_list(piece.text) || BASH_CONNECTIONS.iter().any(|start| piece.text.starts_with(start)),
        _ => false,
    }
}

/// The name in `$name` or `${name...}`.
fn variable_name<'a>(piece: &Token<'a>) -> Option<&'a str> {
    match piece.kind {
        Kind::Variable => Some(&piece.text[1..]),
        Kind::Braces => Some(split_name(&piece.text[2..]).0),
        _ => None,
    }
}

fn split_name(text: &str) -> (&str, &str) {
    let end = text.find(|character: char| character != '_' && !character.is_ascii_alphanumeric());
    text.split_at(end.unwrap_or(text.len()))
}

fn is_bash_arithmetic(text: &str) -> bool {
    let mut names = text.split(|character: char| character != '_' && !character.is_ascii_alphanumeric());
    text.starts_with("((")
        || ["++", "**", "<<<"].iter().any(|operator| text.contains(operator))
        || names.any(|name| BASH_VARIABLES.contains(&name))
}

fn is_bash_pair(before: &Token, next: &Token) -> bool {
    match (before.kind, next.kind) {
        // `!(a|b)` or `@(a|b)`
        (Kind::Plain, Kind::OpenGroup) => before.text.ends_with(['!', '@', '?', '*', '+']),
        // `$[1 + 2]`
        (Kind::Plain, Kind::Plain) => before.text == "$" && next.text.starts_with('['),
        _ => false,
    }
}

/// `>& file`, and not `>&2` or `>&-`.
fn writes_errors_too(pieces: &[Token]) -> bool {
    let [operator, rest @ ..] = pieces else { return false };
    let is_descriptor = |text: &str| text.starts_with(|character: char| character == '-' || character.is_ascii_digit());
    let is_file = |piece: &Token| piece.kind == Kind::Plain && !is_descriptor(piece.text);
    operator.is_operator(&[">&"]) && without_blank(rest).first().is_some_and(is_file)
}

/// `$(< file)`. In `sh` it gives nothing, and says nothing.
fn only_reads_a_file(pieces: &[Token]) -> bool {
    let [open, rest @ ..] = pieces else { return false };
    let [operator, rest @ ..] = without_blank(rest) else { return false };
    let from_file = without_blank(rest);
    let is_in_word = |piece: &&Token| piece.is_part_of_word() && piece.kind != Kind::CloseCommand;
    let after_file = without_blank(&from_file[from_file.iter().take_while(is_in_word).count()..]);
    let is_closed = after_file.first().is_some_and(|piece| piece.kind == Kind::CloseCommand);
    open.kind == Kind::OpenCommand && operator.is_operator(&["<"]) && is_closed
}

fn without_blank<'a, 'b>(pieces: &'a [Token<'b>]) -> &'a [Token<'b>] {
    match pieces {
        [first, rest @ ..] if first.kind == Kind::Blank => rest,
        _ => pieces,
    }
}

/// `${name/a/b}`,`${name:1:2}`, `${name^^}`, `${name[0]}`, `${@:2}` or `${!name}`, by what is between the braces.
fn is_bash_expansion(inside: &str) -> bool {
    let (name, operation) = match inside.strip_prefix(['@', '*']) {
        Some(operation) => ("@", operation),
        None => split_name(inside),
    };
    if name.is_empty() && operation.len() > 1 && operation.starts_with('!') {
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

#[cfg(test)]
mod tests {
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
            "kill -TERM $! && kill -9 1",
            "trap 'rm a' EXIT INT",
            "echo -hello $(cat < a) $(< a wc)",
            "echo a >&2; exec 3>&-",
            "read -r a; set -eu; local a=1",
            "printf '%s %d' a 1",
            "echo $UIDS \"$@\" ${@}",
            "sudo time ls",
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

    #[test]
    fn what_sh_does_in_another_way_needs_bash() {
        for command in [
            "chown $UID a",
            "echo ${EUID}",
            "echo $((RANDOM % 9))",
            "while read; do echo \"$REPLY\"; done",
            "echo $(< a)",
            "rm $(<\"$list\")",
            "echo ${@:2}",
            "echo $[1 + 2]",
            "time make",
            "kill -SIGTERM 1",
            "kill -s SIGHUP 1",
            "trap 'rm a' SIGINT",
            "trap 'echo a' ERR",
            "read -rsn1 key",
            "read -t5 key",
            "echo -nE a",
            "set -eE",
            "f() { local -r a=1; }",
            "type -p ls",
            "wait -n",
            "[ -v a ]",
            "printf '%q' a",
            r"printf '\x1b[0m'",
            "ls >& log",
            "echo > /dev/tcp/db/5432",
        ] {
            assert_eq!(shell(command), Shell::Bash, "{command}");
        }
    }

    #[test]
    fn a_container_has_the_name_of_the_host_without_bash() {
        let command = "tar -cf $HOSTNAME.tar ${HOSTNAME}";
        assert_eq!(shell(command), Shell::Bash);
        assert_eq!(for_container(&tokens(command).unwrap()), Shell::Sh);
    }
}
