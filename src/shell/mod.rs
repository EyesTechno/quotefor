//! What the program knows about shell commands: it reads them, and never runs them.

mod bash_commands;
mod dialect;
mod lexer;
mod one_line;
mod quote;
mod span;
mod token;
mod words;

pub use dialect::{for_command, for_container, Shell};
pub use lexer::tokens;
pub use one_line::{one_line, through_printf};
pub use quote::{quoted, word};
pub use token::{Kind, Token};
pub use words::words_without_shell;
