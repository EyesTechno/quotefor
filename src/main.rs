use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;

mod carrier;
mod options;
mod origin;
mod place;
mod route;
mod shell;

use options::{Action, HELP};
use route::Route;

const VERSION: &str = concat!("quotefor ", env!("CARGO_PKG_VERSION"), "\n");
const FAILURE: u8 = 2;
const SH_NOTE: &str = "the command has something that sh does not do as bash does: use bash if it is there";
/// What ends the input in a terminal.
const END_KEYS: &str = if cfg!(windows) { "Ctrl-Z and Enter" } else { "Ctrl-D" };
/// Some programs of Windows write it at the start of a text.
const BYTE_ORDER_MARK: char = '\u{feff}';

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("quotefor: {message}");
            ExitCode::from(FAILURE)
        }
    }
}

fn run() -> Result<(), String> {
    let (origin, steps) = match options::parse(std::env::args().skip(1))? {
        Action::Help => return print(HELP),
        Action::Version => return print(VERSION),
        Action::Write { origin, steps } => (origin, steps),
    };
    // Checked before reading, so that nobody pastes a command for nothing.
    let route = Route::parse(&steps)?;
    let mut command = read_command()?;
    if let Some(origin) = origin {
        let found = origin.read(&command)?;
        if let Some(note) = found.note {
            eprintln!("quotefor: {note}");
        }
        command = found.command;
    }
    let written = route.write(&command)?;
    if route.gives_bash_to_sh(&command)? {
        eprintln!("quotefor: {SH_NOTE}");
    }
    print(&format!("{written}\n"))
}

/// The command without the empty lines around it, which come from pasting.
fn read_command() -> Result<String, String> {
    if io::stdin().is_terminal() {
        eprintln!("Paste the command, press Enter and then {END_KEYS}:");
    }
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).map_err(|error| format!("the command could not be read: {error}"))?;
    let text = text.replace("\r\n", "\n");
    let command = text.trim_start_matches(BYTE_ORDER_MARK).trim_start().trim_end_matches('\n');
    if command.is_empty() {
        return Err("there is no command in the input".to_string());
    }
    Ok(command.to_string())
}

/// `quotefor make | head -1` closes the pipe early, and that is not a failure.
fn print(text: &str) -> Result<(), String> {
    let mut output = io::stdout();
    match output.write_all(text.as_bytes()).and_then(|()| output.flush()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        written => written.map_err(|error| error.to_string()),
    }
}
