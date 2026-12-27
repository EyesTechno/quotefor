//! What the program knows about shell commands: it reads them, and never runs them.

mod dialect;
mod lexer;
mod one_line;
mod quote;
mod span;
mod token;
mod words;

pub use dialect::{for_command, Shell};
pub use lexer::tokens;
pub use one_line::{one_line, through_printf};
pub use quote::quoted;
pub use token::{Kind, Token};
pub use words::words_without_shell;
