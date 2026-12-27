//! The commands that carry another one to where it runs, such as `ssh web1 '...'`.

use crate::shell::{for_command, for_container, quoted, tokens, words_without_shell};

#[derive(Debug, Clone, PartialEq)]
pub enum Carrier {
    /// They run a program in this machine, and it can be a shell: `sudo sh -c '...'`.
    RunsProgram(String),
    /// The same, in a container: `docker exec app sh -c '...'`.
    RunsInContainer(String),
    /// They give the text to a shell themselves: `ssh web1 '...'`.
    RunsText(String),
}

impl Carrier {
    /// `None` if there is no carrier with this name. The target is what comes after the colon.
    pub fn named(name: &str, target: Option<&str>) -> Option<Result<Carrier, String>> {
        let needs = |what: &str| Err(format!("{name} needs a {what}, as in {name}:{}", example(name)));
        let carrier = match (name, target) {
            ("ssh", Some(host)) => Ok(Carrier::RunsText(format!("ssh {}", word(host)))),
            ("ssh", None) => needs("host"),
            ("docker", Some(container)) => Ok(Carrier::RunsInContainer(format!("docker exec {}", word(container)))),
            ("docker", None) => needs("container"),
            ("kubectl", Some(pod)) => Ok(Carrier::RunsInContainer(format!("kubectl exec {} --", word(pod)))),
            ("kubectl", None) => needs("pod"),
            ("sudo", Some(user)) => Ok(Carrier::RunsProgram(format!("sudo -u {}", word(user)))),
            ("sudo", None) => Ok(Carrier::RunsProgram("sudo".to_string())),
            ("sh" | "bash", None) => Ok(Carrier::RunsText(format!("{name} -c"))),
            ("sh" | "bash", Some(_)) => Err(format!("{name} goes alone, without a colon")),
            _ => return None,
        };
        Some(carrier)
    }

    /// Any other command that takes the text as its last argument, as the person writes it.
    pub fn written_by_hand(command: &str) -> Result<Carrier, String> {
        tokens(command)?;
        Ok(Carrier::RunsText(command.trim().to_string()))
    }

    pub fn carry(&self, command: &str) -> Result<String, String> {
        let (program, shell) = match self {
            Carrier::RunsText(start) => return Ok(format!("{start} {}", quoted(command))),
            Carrier::RunsProgram(start) => (start, for_command(&tokens(command)?)),
            Carrier::RunsInContainer(start) => (start, for_container(&tokens(command)?)),
        };
        if words_without_shell(command).is_some() {
            return Ok(format!("{program} {command}"));
        }
        Ok(format!("{program} {} -c {}", shell.name(), quoted(command)))
    }
}

fn example(name: &str) -> &'static str {
    match name {
        "ssh" => "web1",
        "docker" => "shop-db",
        _ => "shop-6d4cf56db6-x7k2p",
    }
}

/// A name goes without quotes when it does not need them.
fn word(name: &str) -> String {
    let is_simple = |character: char| character.is_ascii_alphanumeric() || "@%_+:./-".contains(character);
    if !name.is_empty() && name.chars().all(is_simple) {
        name.to_string()
    } else {
        quoted(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carried(name: &str, target: Option<&str>, command: &str) -> String {
        Carrier::named(name, target).unwrap().unwrap().carry(command).unwrap()
    }

    #[test]
    fn a_shell_is_added_only_when_the_command_needs_it() {
        assert_eq!(carried("docker", Some("db"), "psql -l"), "docker exec db psql -l");
        assert_eq!(carried("docker", Some("db"), "ls | wc -l"), "docker exec db sh -c 'ls | wc -l'");
        assert_eq!(carried("sudo", None, "echo a > /etc/b"), "sudo sh -c 'echo a > /etc/b'");
        assert_eq!(carried("kubectl", Some("p"), "[[ -f a ]]"), "kubectl exec p -- bash -c '[[ -f a ]]'");
    }

    #[test]
    fn ssh_always_gives_the_text_to_a_shell() {
        assert_eq!(carried("ssh", Some("me@web1"), "ls 'a b'"), r#"ssh me@web1 "ls 'a b'""#);
    }

    #[test]
    fn a_missing_target_is_an_error_with_an_example() {
        assert_eq!(Carrier::named("ssh", None), Some(Err("ssh needs a host, as in ssh:web1".to_string())));
    }
}
