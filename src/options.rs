//! What the person asked for in the command line.

pub const HELP: &str = "\
quotefor: writes a shell command so that it still works inside a crontab, a Makefile, ssh and others

Usage: quotefor WHERE... < command
       quotefor WHERE...            and paste the command, then press Ctrl-D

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

What carries it to where it runs:
  ssh:HOST   sudo   sudo:USER   docker:CONTAINER   kubectl:POD   sh   bash
  'ssh -p 2222 web1'                Any command that takes the text at its end, if it has a space

They can go together, from the outside to the inside: quotefor crontab ssh:web1 docker:db

Options:
  -h, --help      Show this help
  -V, --version   Show the version

It only writes the command, and never runs it. It ends with 2 if the command is not complete.
";

#[derive(Debug, PartialEq)]
pub enum Action {
    Help,
    Version,
    Write(Vec<String>),
}

pub fn parse(arguments: impl Iterator<Item = String>) -> Result<Action, String> {
    let mut steps = Vec::new();
    for argument in arguments {
        match argument.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            option if option.starts_with('-') => return Err(format!("there is no option {option}; see --help")),
            _ => steps.push(argument),
        }
    }
    if steps.is_empty() {
        return Err("say where the command goes, as in: quotefor crontab; see --help".to_string());
    }
    Ok(Action::Write(steps))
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
        assert_eq!(parsed(&["make"]), Ok(Action::Write(vec!["make".to_string()])));
    }

    #[test]
    fn an_unknown_option_is_an_error() {
        assert!(parsed(&["make", "--shel"]).unwrap_err().contains("--shel"));
    }
}
