//! The files where a command can come from. It is read as the program of the file does, to know what its shell gets.

use crate::shell::tokens;

mod crontab;
mod makefile;
mod systemd;
mod systemd_words;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin {
    Crontab,
    Makefile,
    Systemd,
}

#[derive(Debug, PartialEq)]
pub struct Found {
    /// As it is written in a terminal.
    pub command: String,
    /// Something that the person may not expect.
    pub note: Option<&'static str>,
}

impl Origin {
    pub fn named(name: &str) -> Result<Origin, String> {
        match name.to_ascii_lowercase().as_str() {
            "cron" | "crontab" => Ok(Origin::Crontab),
            "make" | "makefile" => Ok(Origin::Makefile),
            "systemd" => Ok(Origin::Systemd),
            _ => Err(format!("--from can be crontab, makefile or systemd, and not {name}")),
        }
    }

    pub fn read(self, text: &str) -> Result<Found, String> {
        let without_note = |command| Found { command, note: None };
        let found = match self {
            Origin::Crontab => crontab::read(text)?,
            Origin::Makefile => without_note(makefile::read(text)?),
            Origin::Systemd => without_note(systemd::read(text)?),
        };
        tokens(&found.command)?;
        if found.command.is_empty() {
            return Err("the line has no command".to_string());
        }
        Ok(found)
    }
}
