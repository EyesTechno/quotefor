//! Writes a script of several lines in only one, for the files that do not accept more.

use super::dialect::{for_command, Shell};
use super::lexer::{tokens, REDIRECTIONS};
use super::token::{Kind, Token};

/// After these the shell expects a command, so there is no `;`.
const KEYWORDS_BEFORE_A_COMMAND: [&str; 12] =
    ["if", "then", "elif", "else", "while", "until", "do", "{", "!", "in", "[[", "time"];

/// What goes between the last visible piece and the next one.
#[derive(Clone, Copy, PartialEq)]
enum Gap<'a> {
    None,
    Blank(&'a str),
    NewCommand,
}

/// A text of one line stays as it is.
pub fn one_line(script: &str) -> Result<String, String> {
    if !script.contains('\n') {
        return Ok(script.to_string());
    }
    let pieces = tokens(script)?;
    Ok(joined(&pieces).unwrap_or_else(|| through_printf(script, for_command(&pieces))))
}

/// `None` if a line ends inside a text, where a `;` would change it.
fn joined(pieces: &[Token]) -> Option<String> {
    let mut line = String::new();
    let mut gap = Gap::None;
    let mut last: Option<&Token> = None;
    for piece in pieces {
        gap = match (piece.kind, gap) {
            (Kind::Continuation | Kind::Comment, _) => continue,
            (Kind::Newline, _) => Gap::NewCommand,
            (Kind::Blank | Kind::SoftNewline, Gap::NewCommand) => Gap::NewCommand,
            (Kind::Blank, Gap::None) => Gap::Blank(piece.text),
            (Kind::Blank | Kind::SoftNewline, _) => Gap::Blank(" "),
            // An empty one has no line break, and it still needs its own line.
            (Kind::HereDocument, _) => return None,
            _ if piece.text.contains('\n') => return None,
            _ => {
                line.push_str(separator(gap, last, piece));
                line.push_str(piece.text);
                last = Some(piece);
                Gap::None
            }
        };
    }
    Some(line)
}

fn separator<'a>(gap: Gap<'a>, last: Option<&Token>, next: &Token) -> &'a str {
    let Some(last) = last else { return "" };
    match gap {
        Gap::None => "",
        Gap::Blank(text) => text,
        Gap::NewCommand if is_open(last) || matches!(next.kind, Kind::CloseCommand | Kind::CloseGroup) => "",
        Gap::NewCommand if expects_command(last) || ends_command(next) => " ",
        Gap::NewCommand => "; ",
    }
}

/// `;;` or `)`, but not the `>` of `> file` in its own line, which is a command.
fn ends_command(piece: &Token) -> bool {
    piece.kind == Kind::Operator && !piece.is_operator(&REDIRECTIONS)
}

fn is_open(piece: &Token) -> bool {
    matches!(piece.kind, Kind::OpenCommand | Kind::OpenGroup)
}

fn expects_command(piece: &Token) -> bool {
    matches!(piece.kind, Kind::Operator | Kind::PatternEnd | Kind::FunctionParens)
        || piece.is_keyword(&KEYWORDS_BEFORE_A_COMMAND)
}

/// `printf` writes the script again, and a new shell runs it. A backslash goes as `\134`, because some files change
/// two of them together.
pub fn through_printf(script: &str, shell: Shell) -> String {
    let format = script.replace('\\', r"\134").replace('%', "%%").replace('\n', r"\n").replace('\'', r"'\''");
    format!("{} -c \"$(printf '{format}')\"", shell.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(script: &str, expected: &str) {
        assert_eq!(one_line(script).unwrap(), expected);
    }

    #[test]
    fn lines_that_go_on_are_joined() {
        check("docker run \\\n    --rm \\\n    alpine", "docker run --rm alpine");
        check("ls |\n  wc -l", "ls | wc -l");
        check("make &&\n  make install", "make && make install");
    }

    #[test]
    fn each_command_gets_its_semicolon() {
        check("cd /srv\n\n# get the changes\ngit pull # now\nmake", "cd /srv; git pull; make");
        check("sleep 1 &\nwait", "sleep 1 & wait");
    }

    #[test]
    fn blocks_keep_their_shape() {
        check("if true\nthen\n  ls\nelse\n  pwd\nfi", "if true; then ls; else pwd; fi");
        check("for a in b c; do\n  ls $a\ndone", "for a in b c; do ls $a; done");
        check("for a\n\n  in b c\ndo\n  ls $a\ndone", "for a in b c; do ls $a; done");
        check("for a\ndo\n  ls $a\ndone", "for a; do ls $a; done");
        check("(\n  ls\n)", "(ls)");
        check("a=$(\n  ls\n)", "a=$(ls)");
        check("f() {\n  ls\n}\nf", "f() { ls; }; f");
        check("function f {\n  ls\n}\nf", "function f { ls; }; f");
        check("function f\n{\n  ls\n}\nf", "function f { ls; }; f");
    }

    #[test]
    fn a_file_that_is_emptied_in_its_own_line_is_another_command() {
        check("cp a b\n> a.log\nls", "cp a b; > a.log; ls");
        check("if true; then\n  > a.log\nfi", "if true; then > a.log; fi");
    }

    #[test]
    fn a_case_keeps_its_patterns() {
        check("case $a in\n  b)\n    ls\n    ;;\n  *) pwd ;;\nesac", "case $a in b) ls ;; *) pwd ;; esac");
    }

    #[test]
    fn a_list_does_not_get_semicolons() {
        check("a=(\n  b # first\n  c\n)\nls", "a=( b c ); ls");
        check("a=()\nls", "a=(); ls");
    }

    #[test]
    fn a_text_of_several_lines_goes_through_printf() {
        check("echo 'a\n50%'", r#"sh -c "$(printf 'echo '\''a\n50%%'\''')""#);
        check("cat <<EOF\n\\a\nEOF", r#"sh -c "$(printf 'cat <<EOF\n\134a\nEOF')""#);
        check("cat > a <<EOF\nEOF\nls", r#"sh -c "$(printf 'cat > a <<EOF\nEOF\nls')""#);
    }
}
