//! What the person asked for in the command line.

use crate::origin::Origin;

pub const HELP: &str = "\
quotefor: writes a shell command so that it still works inside a crontab, a Makefile, ssh and others

Usage: quotefor WHERE... < command
       quotefor WHERE...            and paste the command, then press Ctrl-D
       quotefor --from FILE [WHERE...] < line

A file where the command goes:
  crontab, crontab:'0 3 * * *'      A line, after its schedule
  makefile                          A line of a recipe
  systemd                           ExecStart=
  dockerfile                        CMD
  compose, kubernetes               command:
  github                            A step of a workflow, - run:
  gitlab                            A line of script:
  jenkinsfile                       A step, sh '...'
  ansible                           ansible.builtin.shell:
  terraform                         command =
  package.json                      The text of a script
  python                            subprocess.run()
  powershell, pwsh                  A line for the PowerShell of Windows, or for PowerShell 7.3 and later

What carries it to where it runs:
  ssh:HOST   sudo   sudo:USER   docker:CONTAINER   kubectl:POD   sh   bash
  'ssh -p 2222 web1'                Any command that takes the text at its end, if it has a space

They can go together, from the outside to the inside: quotefor crontab ssh:web1 docker:db

Options:
  --from FILE     The input is a line of a crontab, a makefile or a systemd unit. Alone, it writes the command
                  to try it in a terminal
  -h, --help      Show this help
  -V, --version   Show the version

It only writes the command, and never runs it. It ends with 2 if the command is not complete.
";

#[derive(Debug, PartialEq)]
pub enum Action {
    Help,
    Version,
    Write { origin: Option<Origin>, steps: Vec<String> },
}

pub fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Action, String> {
    let mut origin = None;
    let mut steps = Vec::new();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--from" => origin = Some(Origin::named(&arguments.next().unwrap_or_default())?),
            option if option.starts_with("--from=") => origin = Some(Origin::named(&option["--from=".len()..])?),
            option if option.starts_with('-') => return Err(format!("there is no option {option}; see --help")),
            _ => steps.push(argument),
        }
    }
    if steps.is_empty() && origin.is_none() {
        return Err("say where the command goes, as in: quotefor crontab; see --help".to_string());
    }
    Ok(Action::Write { origin, steps })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<Action, String> {
        parse(arguments.iter().map(|argument| argument.to_string()))
    }

    #[test]
    fn it_needs_to_know_where() {
        assert!(parsed(&[]).unwrap_err().contains("where"));
        let expected = Action::Write { origin: None, steps: vec!["make".to_string()] };
        assert_eq!(parsed(&["make"]), Ok(expected));
    }

    #[test]
    fn a_line_of_a_file_can_go_to_the_terminal() {
        let expected = Action::Write { origin: Some(Origin::Crontab), steps: Vec::new() };
        assert_eq!(parsed(&["--from=crontab"]), Ok(expected));
        assert!(parsed(&["--from"]).unwrap_err().contains("systemd"));
        assert!(parsed(&["--from", "python"]).unwrap_err().contains("python"));
    }

    #[test]
    fn an_unknown_option_is_an_error() {
        assert!(parsed(&["make", "--shel"]).unwrap_err().contains("--shel"));
    }
}
