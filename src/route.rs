//! Where the command goes: the file where it is written, if there is one, and what carries it to where it runs.

use crate::carrier::Carrier;
use crate::place::Place;
use crate::shell::{for_container, one_line, tokens, Shell};

#[derive(Debug, PartialEq)]
pub struct Route {
    place: Option<Place>,
    /// From the outside to the inside.
    carriers: Vec<Carrier>,
}

impl Route {
    pub fn parse(steps: &[String]) -> Result<Route, String> {
        let mut route = Route { place: None, carriers: Vec::new() };
        for (index, step) in steps.iter().enumerate() {
            let (name, detail) = match step.split_once(':') {
                Some((name, detail)) => (name, Some(detail)),
                None => (step.as_str(), None),
            };
            if let Some(place) = Place::named(name, detail) {
                if index > 0 {
                    return Err(format!("{name} is where the command is written, so it can only be the first"));
                }
                route.place = Some(place?);
            } else if let Some(carrier) = Carrier::named(name, detail) {
                route.carriers.push(carrier?);
            } else if step.contains(' ') {
                route.carriers.push(Carrier::written_by_hand(step)?);
            } else {
                return Err(format!("there is no {step}; see --help"));
            }
        }
        Ok(route)
    }

    /// The command as it has to be written.
    pub fn write(&self, command: &str) -> Result<String, String> {
        // Even if nothing has to change, a command that is cut must not go on.
        tokens(command)?;
        let needs_one_line = self.place.as_ref().is_some_and(Place::needs_one_line);
        let mut written = if needs_one_line { one_line(command)? } else { command.to_string() };
        for carrier in self.carriers.iter().rev() {
            written = carrier.carry(&written)?;
        }
        match &self.place {
            Some(place) => place.write(&written),
            None => Ok(written),
        }
    }

    /// The innermost carrier is the one that gives the command to its shell.
    pub fn gives_bash_to_sh(&self, command: &str) -> Result<bool, String> {
        let is_for_sh = self.carriers.last().is_some_and(Carrier::is_sh);
        Ok(is_for_sh && for_container(&tokens(command)?) == Shell::Bash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(steps: &[&str]) -> Result<Route, String> {
        Route::parse(&steps.iter().map(|step| step.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_first_step_is_the_outside() {
        let written = route(&["make", "ssh:web1", "sudo"]).unwrap().write("echo $HOME > /etc/a").unwrap();
        assert_eq!(written, "\tssh web1 \"sudo sh -c 'echo \\$$HOME > /etc/a'\"");
    }

    #[test]
    fn any_command_can_carry_the_text() {
        assert_eq!(route(&["ssh -t web1"]).unwrap().write("ls | wc").unwrap(), "ssh -t web1 'ls | wc'");
    }

    #[test]
    fn a_file_can_only_be_the_first() {
        assert!(route(&["ssh:web1", "make"]).unwrap_err().contains("only be the first"));
    }

    #[test]
    fn a_wrong_name_is_an_error() {
        assert!(route(&["crn"]).unwrap_err().contains("there is no crn"));
    }
}
