//! The pieces of a shell command.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Blank,
    /// Ends a command.
    Newline,
    /// Only separates words, as in `list=(`, after `case $x` or before the `in` of a `for`.
    SoftNewline,
    /// A backslash at the end of a line, which joins it with the next one.
    Continuation,
    Comment,
    Operator,
    OpenGroup,
    CloseGroup,
    /// The `)` after the patterns of a `case`.
    PatternEnd,
    /// The `()` of `name() { ... }`.
    FunctionParens,
    /// A word such as `if` or `{` where it has its special meaning.
    Keyword,
    Plain,
    /// `\x` outside quotes.
    Escape,
    /// `'...'`
    Single,
    /// `$'...'`
    AnsiC,
    /// The `"` that opens or closes.
    DoubleQuote,
    DoubleText,
    /// `\$`, `\"`, `\\` or an escaped backtick inside double quotes.
    DoubleEscape,
    /// `$name`, `$1` or `$?`
    Variable,
    /// `$(`, `<(` or `>(`
    OpenCommand,
    CloseCommand,
    /// `${...}`, whole.
    Braces,
    /// `$((...))` or `((...))`, whole.
    Arithmetic,
    /// A command between backticks, whole.
    Backticks,
    /// The lines that a `<<EOF` reads, with the last `EOF`.
    HereDocument,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
}

impl Token<'_> {
    pub fn is_keyword(&self, words: &[&str]) -> bool {
        self.kind == Kind::Keyword && words.contains(&self.text)
    }

    pub fn is_operator(&self, operators: &[&str]) -> bool {
        self.kind == Kind::Operator && operators.contains(&self.text)
    }

    /// True if a word that has started goes on after this piece. After `$(` a new one starts.
    pub fn leaves_word_open(&self) -> bool {
        self.is_part_of_word() && self.kind != Kind::OpenCommand
    }

    /// True for what forms words, and false for what goes between them.
    pub fn is_part_of_word(&self) -> bool {
        use Kind::*;
        matches!(
            self.kind,
            Plain
                | Escape
                | Single
                | AnsiC
                | DoubleQuote
                | DoubleText
                | DoubleEscape
                | Variable
                | OpenCommand
                | CloseCommand
                | Braces
                | Backticks
        ) || self.kind == Arithmetic && self.text.starts_with('$')
    }
}
