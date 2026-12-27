//! Cuts a shell command into pieces, without running anything. Joined again, the pieces are the same text.

use super::span;
use super::token::{Kind, Token};

/// Longer ones first, because the first that fits is taken.
const OPERATORS: [&str; 21] = [
    "&>>", "<<<", "<<-", ";;&", "&&", "||", ";;", ";&", "|&", "&>", "<<", ">>", "<&", ">&", "<>", ">|", "|", "&", ";",
    "<", ">",
];
pub const REDIRECTIONS: [&str; 12] = ["&>>", "<<<", "<<-", "&>", "<<", ">>", "<&", ">&", "<>", ">|", "<", ">"];
const CASE_SEPARATORS: [&str; 3] = [";;", ";&", ";;&"];

const KEYWORDS: [&str; 20] = [
    "if", "then", "elif", "else", "fi", "for", "select", "while", "until", "do", "done", "case", "esac", "function",
    "{", "}", "!", "[[", "time", "coproc",
];
/// After these comes a name or a word, and not another command.
const KEYWORDS_BEFORE_A_WORD: [&str; 5] = ["for", "select", "case", "function", "[["];
const SPECIAL_PARAMETERS: &str = "@*#?-$!0123456789";
const ENDS_PLAIN_TEXT: &str = " \t\n'\"\\$`()|&;<>";
const ENDS_WORD: &str = " \t\n()|&;<>";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Group {
    Commands,
    /// `name=(a b)`
    List,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum CasePart {
    /// Between `case` and `in`.
    Header,
    Patterns,
    Commands,
}

struct Case {
    part: CasePart,
    /// How many groups were open before, to know if a `)` ends a pattern or a group.
    groups_outside: usize,
}

/// The text of a file, or what is inside `$(...)`.
struct CommandFrame {
    start: usize,
    groups: Vec<(Group, usize)>,
    cases: Vec<Case>,
    is_command_start: bool,
    is_function_header: bool,
}

impl CommandFrame {
    fn new(start: usize) -> Self {
        let (groups, cases) = (Vec::new(), Vec::new());
        CommandFrame { start, groups, cases, is_command_start: true, is_function_header: false }
    }

    fn case_part(&self) -> Option<CasePart> {
        let case = self.cases.last()?;
        (case.groups_outside == self.groups.len()).then_some(case.part)
    }

    fn enter_case_part(&mut self, part: CasePart) {
        if let Some(case) = self.cases.last_mut() {
            case.part = part;
        }
    }

    fn newline_only_separates_words(&self) -> bool {
        let is_in_list = matches!(self.groups.last(), Some((Group::List, _)));
        is_in_list || self.case_part() == Some(CasePart::Header) || self.is_function_header
    }
}

enum Frame {
    Commands(CommandFrame),
    /// Inside double quotes that open at this position.
    Double(usize),
}

struct HereDocument {
    delimiter: String,
    has_tabs_before: bool,
}

struct Lexer<'a> {
    text: &'a str,
    position: usize,
    tokens: Vec<Token<'a>>,
    frames: Vec<Frame>,
    here_documents: Vec<HereDocument>,
}

/// Fails with the reason if a quote or a parenthesis is not closed.
pub fn tokens(text: &str) -> Result<Vec<Token<'_>>, String> {
    let frames = vec![Frame::Commands(CommandFrame::new(0))];
    let mut lexer = Lexer { text, position: 0, tokens: Vec::new(), frames, here_documents: Vec::new() };
    while lexer.position < text.len() {
        lexer.next_token()?;
    }
    lexer.check_all_is_closed()?;
    Ok(lexer.tokens)
}

impl<'a> Lexer<'a> {
    fn next_token(&mut self) -> Result<(), String> {
        match self.frames.last() {
            Some(Frame::Double(_)) => self.next_in_double_quotes(),
            _ => self.next_in_commands(),
        }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.position..]
    }

    fn push(&mut self, kind: Kind, length: usize) {
        let text = &self.rest()[..length];
        self.tokens.push(Token { kind, text });
        self.position += length;
    }

    /// Pushes something that is kept whole.
    fn push_whole(&mut self, kind: Kind, length: Option<usize>, opening: &str) -> Result<(), String> {
        let length = length.ok_or_else(|| self.unclosed(opening, self.position))?;
        self.push(kind, length);
        Ok(())
    }

    fn unclosed(&self, opening: &str, position: usize) -> String {
        let line = self.text[..position].matches('\n').count() + 1;
        format!("the command is not complete: the {opening} in line {line} is not closed")
    }

    fn check_all_is_closed(&self) -> Result<(), String> {
        match self.frames.last() {
            Some(Frame::Double(start)) => Err(self.unclosed("\"", *start)),
            Some(Frame::Commands(frame)) if !frame.groups.is_empty() => {
                Err(self.unclosed("(", frame.groups[frame.groups.len() - 1].1))
            }
            Some(Frame::Commands(frame)) if self.frames.len() > 1 => Err(self.unclosed("$(", frame.start)),
            _ => Ok(()),
        }
    }

    /// The frame of commands on top. Only called when the text is not inside double quotes.
    fn frame(&mut self) -> &mut CommandFrame {
        match self.frames.last_mut() {
            Some(Frame::Commands(frame)) => frame,
            _ => unreachable!("commands are only read outside double quotes"),
        }
    }

    fn is_word_start(&self) -> bool {
        !self.tokens.last().is_some_and(Token::leaves_word_open)
    }

    /// Just after the `(` of `[[ $a =~ ^(#?b)$ ]]`, which goes on with the word before it.
    fn is_in_pattern_group(&self) -> bool {
        let [before @ .., last] = self.tokens.as_slice() else { return false };
        // A list, `a=(`, can have a comment.
        let is_after_word = before.last().is_some_and(|token| token.is_part_of_word() && !token.text.ends_with('='));
        let is_after_match = matches!(before, [.., operator, _] if operator.text == "=~");
        last.kind == Kind::OpenGroup && (is_after_word || is_after_match)
    }

    fn next_in_double_quotes(&mut self) -> Result<(), String> {
        let rest = self.rest();
        match rest.chars().next() {
            Some('"') => {
                self.push(Kind::DoubleQuote, 1);
                self.frames.pop();
            }
            Some('$') => return self.dollar(true),
            Some('`') => return self.push_whole(Kind::Backticks, span::backticks(rest), "`"),
            Some('\\') if rest.starts_with("\\\n") => self.push(Kind::Continuation, 2),
            Some('\\') if rest[1..].starts_with(['$', '"', '\\', '`']) => self.push(Kind::DoubleEscape, 2),
            // The backslash of `\%` is normal text.
            Some('\\') => self.push(Kind::DoubleText, 1),
            _ => self.push(Kind::DoubleText, rest.find(['"', '$', '`', '\\']).unwrap_or(rest.len())),
        }
        Ok(())
    }

    fn next_in_commands(&mut self) -> Result<(), String> {
        let rest = self.rest();
        match rest.chars().next() {
            Some(' ' | '\t') => {
                let end = rest.find(|character| character != ' ' && character != '\t');
                self.push(Kind::Blank, end.unwrap_or(rest.len()));
            }
            Some('\n') => self.newline(),
            Some('#') if self.is_word_start() && !self.is_in_pattern_group() => {
                self.push(Kind::Comment, rest.find('\n').unwrap_or(rest.len()))
            }
            Some('\\') if rest.starts_with("\\\n") => self.push(Kind::Continuation, 2),
            Some('(') => return self.open_group(),
            Some(')') => return self.close_group(),
            Some('<' | '>') if rest[1..].starts_with('(') => self.open_command(),
            Some('|' | '&' | ';' | '<' | '>') => self.operator(),
            _ => return self.part_of_word(),
        }
        Ok(())
    }

    fn part_of_word(&mut self) -> Result<(), String> {
        let rest = self.rest();
        match rest.chars().next() {
            Some('\'') => self.push_whole(Kind::Single, span::single(rest), "'")?,
            Some('`') => self.push_whole(Kind::Backticks, span::backticks(rest), "`")?,
            Some('"') => self.open_double_quotes(1),
            Some('$') => self.dollar(false)?,
            Some('\\') if rest.len() == 1 => {
                return Err("the command is not complete: it ends with a backslash".to_string());
            }
            Some('\\') => self.push(Kind::Escape, 1 + first_width(&rest[1..])),
            _ => return self.plain(),
        }
        if let Some(Frame::Commands(frame)) = self.frames.last_mut() {
            frame.is_command_start = matches!(self.tokens.last(), Some(token) if token.kind == Kind::OpenCommand);
        }
        Ok(())
    }

    /// The command that contains the quotes goes on after them, so its state is changed before entering.
    fn open_double_quotes(&mut self, length: usize) {
        self.frame().is_command_start = false;
        self.frames.push(Frame::Double(self.position));
        self.push(Kind::DoubleQuote, length);
    }

    fn open_command(&mut self) {
        if let Some(Frame::Commands(frame)) = self.frames.last_mut() {
            frame.is_command_start = false;
        }
        self.frames.push(Frame::Commands(CommandFrame::new(self.position)));
        self.push(Kind::OpenCommand, 2);
    }

    fn dollar(&mut self, is_in_double_quotes: bool) -> Result<(), String> {
        let rest = self.rest();
        let after = &rest[1..];
        if after.starts_with("((") {
            if let Some(length) = span::arithmetic(rest) {
                self.push(Kind::Arithmetic, length);
                return Ok(());
            }
        }
        match after.chars().next() {
            Some('(') => self.open_command(),
            Some('{') => return self.push_whole(Kind::Braces, span::braces(rest), "${"),
            Some('\'') if !is_in_double_quotes => return self.push_whole(Kind::AnsiC, span::ansi_c(rest), "$'"),
            Some('"') if !is_in_double_quotes => self.open_double_quotes(2),
            Some(character) if SPECIAL_PARAMETERS.contains(character) => self.push(Kind::Variable, 2),
            Some(character) if character == '_' || character.is_ascii_alphabetic() => {
                let end = after.find(|character: char| character != '_' && !character.is_ascii_alphanumeric());
                self.push(Kind::Variable, 1 + end.unwrap_or(after.len()));
            }
            _ if is_in_double_quotes => self.push(Kind::DoubleText, 1),
            _ => self.push(Kind::Plain, 1),
        }
        Ok(())
    }

    fn plain(&mut self) -> Result<(), String> {
        let rest = self.rest();
        let end = rest.find(|character| ENDS_PLAIN_TEXT.contains(character)).unwrap_or(rest.len());
        let word = &rest[..end];
        let is_whole_word = self.is_word_start() && rest[end..].chars().next().map_or(true, |c| ENDS_WORD.contains(c));
        match is_whole_word && self.has_special_meaning(word) {
            true => self.keyword(end),
            false => {
                self.push(Kind::Plain, end);
                let frame = self.frame();
                // After the name of `function name {` comes a command.
                frame.is_command_start = frame.is_function_header;
            }
        }
        Ok(())
    }

    fn has_special_meaning(&mut self, word: &str) -> bool {
        let frame = self.frame();
        match frame.case_part() {
            Some(CasePart::Header) => word == "in",
            Some(CasePart::Patterns) => word == "esac" && frame.is_command_start,
            _ => frame.is_command_start && KEYWORDS.contains(&word),
        }
    }

    fn keyword(&mut self, length: usize) {
        let word = &self.rest()[..length];
        self.push(Kind::Keyword, length);
        let frame = self.frame();
        frame.is_command_start = !KEYWORDS_BEFORE_A_WORD.contains(&word);
        match word {
            "case" => frame.cases.push(Case { part: CasePart::Header, groups_outside: frame.groups.len() }),
            "in" => frame.enter_case_part(CasePart::Patterns),
            "esac" => {
                frame.cases.pop();
            }
            "function" => frame.is_function_header = true,
            "{" => frame.is_function_header = false,
            _ => {}
        }
    }

    fn operator(&mut self) {
        let rest = self.rest();
        let operator = OPERATORS.iter().find(|operator| rest.starts_with(**operator)).map_or("", |found| *found);
        self.push(Kind::Operator, operator.len());
        if operator == "<<" || operator == "<<-" {
            let delimiter = delimiter(self.rest());
            self.here_documents.push(HereDocument { delimiter, has_tabs_before: operator == "<<-" });
        }
        if REDIRECTIONS.contains(&operator) {
            return;
        }
        let frame = self.frame();
        frame.is_command_start = true;
        if CASE_SEPARATORS.contains(&operator) {
            frame.enter_case_part(CasePart::Patterns);
        }
    }

    fn newline(&mut self) {
        let is_soft = self.frame().newline_only_separates_words() || self.is_between_for_and_in();
        self.push(if is_soft { Kind::SoftNewline } else { Kind::Newline }, 1);
        if !is_soft {
            self.frame().is_command_start = true;
        }
        for document in std::mem::take(&mut self.here_documents) {
            let length = here_document_length(self.rest(), &document);
            self.push(Kind::HereDocument, length);
        }
    }

    /// After the name of `for name`, when the next line starts with `in`.
    fn is_between_for_and_in(&self) -> bool {
        let is_visible = |token: &&Token| !matches!(token.kind, Kind::Blank | Kind::Continuation | Kind::SoftNewline);
        let mut last_ones = self.tokens.iter().rev().filter(is_visible);
        let is_name = last_ones.next().is_some_and(|token| token.kind == Kind::Plain);
        let is_after_for = last_ones.next().is_some_and(|token| token.is_keyword(&["for", "select"]));
        is_name && is_after_for && self.rest().split_whitespace().next() == Some("in")
    }

    fn open_group(&mut self) -> Result<(), String> {
        let rest = self.rest();
        let previous = self.tokens.last().copied();
        let is_after_word = previous.is_some_and(|token| token.is_part_of_word());
        let is_after_for = self.last_visible().is_some_and(|token| token.is_keyword(&["for"]));
        if rest.starts_with("((") && (self.frame().is_command_start || is_after_for) {
            if let Some(length) = span::arithmetic(rest) {
                self.push(Kind::Arithmetic, length);
                return Ok(());
            }
        }
        if self.frame().case_part() == Some(CasePart::Patterns) {
            self.push(Kind::Operator, 1);
            return Ok(());
        }
        let is_list = is_after_word && previous.is_some_and(|token| token.text.ends_with('='));
        if let Some(length) = function_parens(rest).filter(|_| !is_list) {
            self.push(Kind::FunctionParens, length);
            self.frame().is_command_start = true;
            return Ok(());
        }
        let group = if is_list { Group::List } else { Group::Commands };
        let position = self.position;
        self.push(Kind::OpenGroup, 1);
        let frame = self.frame();
        frame.groups.push((group, position));
        frame.is_command_start = !is_list;
        frame.is_function_header = false;
        Ok(())
    }

    fn close_group(&mut self) -> Result<(), String> {
        let is_inside_command = self.frames.len() > 1;
        let frame = self.frame();
        if matches!(frame.case_part(), Some(CasePart::Patterns | CasePart::Header)) {
            frame.enter_case_part(CasePart::Commands);
            frame.is_command_start = true;
            self.push(Kind::PatternEnd, 1);
        } else if frame.groups.pop().is_some() {
            frame.is_command_start = false;
            self.push(Kind::CloseGroup, 1);
        } else if is_inside_command {
            self.push(Kind::CloseCommand, 1);
            self.frames.pop();
        } else {
            let line = self.text[..self.position].matches('\n').count() + 1;
            return Err(format!("the command is not complete: line {line} has a ) without its ("));
        }
        Ok(())
    }

    fn last_visible(&self) -> Option<&Token<'a>> {
        self.tokens.iter().rev().find(|token| !matches!(token.kind, Kind::Blank | Kind::Continuation))
    }
}

fn first_width(text: &str) -> usize {
    text.chars().next().map_or(0, char::len_utf8)
}

/// The length of `()` or `( )`.
fn function_parens(text: &str) -> Option<usize> {
    let inside = text[1..].trim_start_matches([' ', '\t']);
    inside.starts_with(')').then(|| text.len() - inside.len() + 1)
}

/// The word after `<<`, without its quotes.
fn delimiter(text: &str) -> String {
    let word = text.trim_start_matches([' ', '\t']);
    let end = word.find(|character| ENDS_WORD.contains(character)).unwrap_or(word.len());
    word[..end].replace(['\'', '"', '\\'], "")
}

/// Up to the line that is only the delimiter. Without it, the shell reads up to the end.
fn here_document_length(text: &str, document: &HereDocument) -> usize {
    let mut length = 0;
    for line in text.split('\n') {
        let content = if document.has_tabs_before { line.trim_start_matches('\t') } else { line };
        if content == document.delimiter {
            return length + line.len();
        }
        length += line.len() + 1;
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<Kind> {
        let found = tokens(text).unwrap();
        assert_eq!(found.iter().map(|token| token.text).collect::<String>(), text);
        found.iter().map(|token| token.kind).filter(|kind| *kind != Kind::Blank).collect()
    }

    #[test]
    fn a_command_inside_quotes_has_its_own_quotes() {
        use Kind::*;
        let expected = [Plain, DoubleQuote, DoubleText, OpenCommand, Plain, DoubleQuote, Variable, DoubleQuote];
        assert_eq!(kinds(r#"echo "in $(ls "$dir")""#)[..8], expected);
    }

    #[test]
    fn a_keyword_is_one_only_where_a_command_starts() {
        assert_eq!(kinds("if"), [Kind::Keyword]);
        assert_eq!(kinds("echo if"), [Kind::Plain, Kind::Plain]);
        assert_eq!(kinds("'if'"), [Kind::Single]);
    }

    #[test]
    fn the_parenthesis_of_a_pattern_does_not_close_the_command() {
        let found = kinds("$(case $a in b) c;; esac)");
        assert_eq!(found.iter().filter(|kind| **kind == Kind::PatternEnd).count(), 1);
        assert_eq!(found.last(), Some(&Kind::CloseCommand));
    }

    #[test]
    fn a_here_document_goes_up_to_its_last_line() {
        let found = tokens("cat <<'E' | wc\nit's\nE\nls").unwrap();
        let document = found.iter().find(|token| token.kind == Kind::HereDocument).unwrap();
        assert_eq!(document.text, "it's\nE");
    }

    #[test]
    fn a_hash_inside_a_word_is_not_a_comment() {
        assert_eq!(kinds("echo a#b #c"), [Kind::Plain, Kind::Plain, Kind::Comment]);
    }

    #[test]
    fn a_hash_in_a_regular_expression_is_not_a_comment() {
        for text in ["[[ $a =~ ^(#?b)$ ]]", "[[ $a =~ (#b|c) ]]"] {
            assert!(!kinds(text).contains(&Kind::Comment), "{text}");
        }
        for text in ["a=(# b\nc)", "(# b\nls)", "a=$(# b\nls)"] {
            assert!(kinds(text).contains(&Kind::Comment), "{text}");
        }
    }

    #[test]
    fn what_is_not_closed_is_an_error_with_its_line() {
        assert!(tokens("ls\necho 'a").unwrap_err().contains("the ' in line 2"));
        assert!(tokens("echo \"a").unwrap_err().contains("the \" in line 1"));
        assert!(tokens("(ls").unwrap_err().contains("the ( in line 1"));
        assert!(tokens("echo $(ls").unwrap_err().contains("the $( in line 1"));
        assert!(tokens("ls)").is_err());
    }
}
