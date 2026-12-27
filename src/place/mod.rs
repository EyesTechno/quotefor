//! The files where a command can go. Each one reads some characters in its own way before the shell sees them.

use crate::shell::{for_command, quoted, tokens, words_without_shell};

mod crontab;
mod kubernetes;
mod literal;
mod systemd;

#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    Crontab { schedule: Option<String> },
    Makefile,
    Systemd,
    Dockerfile,
    Compose,
    Kubernetes,
    PackageJson,
    Python,
}

impl Place {
    /// `None` if there is no place with this name. The detail is what comes after the colon.
    pub fn named(name: &str, detail: Option<&str>) -> Option<Result<Place, String>> {
        let place = match name.to_ascii_lowercase().as_str() {
            "cron" | "crontab" => {
                let schedule = detail.map(|schedule| schedule.trim().to_string());
                return Some(Ok(Place::Crontab { schedule }));
            }
            "make" | "makefile" => Place::Makefile,
            "systemd" => Place::Systemd,
            "dockerfile" => Place::Dockerfile,
            "compose" | "compose.yaml" | "docker-compose.yml" => Place::Compose,
            "kubernetes" | "k8s" => Place::Kubernetes,
            "npm" | "package.json" => Place::PackageJson,
            "python" => Place::Python,
            _ => return None,
        };
        Some(match detail {
            Some(_) => Err(format!("{name} goes alone, without a colon")),
            None => Ok(place),
        })
    }

    /// True if a command cannot go on in the next line of the file.
    pub fn needs_one_line(&self) -> bool {
        matches!(self, Place::Crontab { .. } | Place::Makefile)
    }

    /// The text to paste in the file.
    pub fn write(&self, command: &str) -> Result<String, String> {
        Ok(match self {
            Place::Crontab { schedule } => crontab::line(schedule.as_deref(), &for_sh(command)?)?,
            Place::Makefile => format!("\t{}", double_dollars(&for_sh(command)?)),
            Place::PackageJson => literal::json(&for_sh(command)?),
            Place::Systemd => systemd::exec_start(&arguments(command)?),
            Place::Dockerfile => format!("CMD {}", literal::json_list(&arguments(command)?)),
            Place::Python => format!("subprocess.run({})", literal::json_list(&arguments(command)?)),
            Place::Compose => literal::yaml_command(&escaped(arguments(command)?, double_dollars)),
            Place::Kubernetes => literal::yaml_command(&escaped(arguments(command)?, kubernetes::escape)),
        })
    }
}

/// These files give their text to `sh`, so a command for bash has to call it.
fn for_sh(command: &str) -> Result<String, String> {
    let shell = for_command(&tokens(command)?);
    Ok(match shell {
        crate::shell::Shell::Sh => command.to_string(),
        crate::shell::Shell::Bash => format!("{} -c {}", shell.name(), quoted(command)),
    })
}

/// The program and its arguments, with a shell only if the command needs it.
fn arguments(command: &str) -> Result<Vec<String>, String> {
    if let Some(words) = words_without_shell(command) {
        return Ok(words);
    }
    let shell = for_command(&tokens(command)?).name();
    Ok(vec![shell.to_string(), "-c".to_string(), command.to_string()])
}

fn escaped(arguments: Vec<String>, escape: fn(&str) -> String) -> Vec<String> {
    arguments.iter().map(|argument| escape(argument)).collect()
}

/// Make and Compose replace `$name`, and read `$$` as a dollar.
fn double_dollars(text: &str) -> String {
    text.replace('$', "$$")
}
