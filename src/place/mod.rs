//! The files where a command can go. Each one reads some characters in its own way before the shell sees them.

use crate::shell::{for_command, for_container, quoted, tokens, words_without_shell, Shell, Token};

mod ansible;
mod crontab;
mod jenkinsfile;
mod kubernetes;
mod literal;
mod powershell;
mod systemd;
mod terraform;
mod yaml;

#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    Crontab { schedule: Option<String> },
    Makefile,
    Systemd,
    Dockerfile,
    Compose,
    Kubernetes,
    GitHub,
    GitLab,
    Jenkinsfile,
    Ansible,
    Terraform,
    PackageJson,
    Python,
    PowerShell(powershell::Version),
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
            "github" => Place::GitHub,
            "gitlab" | ".gitlab-ci.yml" => Place::GitLab,
            "jenkins" | "jenkinsfile" => Place::Jenkinsfile,
            "ansible" => Place::Ansible,
            "terraform" => Place::Terraform,
            "npm" | "package.json" => Place::PackageJson,
            "python" => Place::Python,
            "powershell" => Place::PowerShell(powershell::Version::Windows),
            "pwsh" => Place::PowerShell(powershell::Version::Core),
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
            Place::Crontab { schedule } => crontab::line(schedule.as_deref(), &for_sh(command, for_command)?)?,
            Place::Makefile => format!("\t{}", double_dollars(&for_sh(command, for_command)?)),
            Place::PackageJson => literal::json(&for_sh(command, for_command)?),
            Place::Systemd => systemd::exec_start(&arguments(command, for_command)?),
            Place::Python => format!("subprocess.run({})", literal::json_list(&arguments(command, for_command)?)),
            Place::Dockerfile => format!("CMD {}", literal::json_list(&arguments(command, for_container)?)),
            Place::Compose => yaml::command(&escaped(arguments(command, for_container)?, double_dollars)),
            Place::Kubernetes => yaml::command(&escaped(arguments(command, for_container)?, kubernetes::escape)),
            Place::GitHub => github_step(command)?,
            Place::GitLab => format!("- {}", yaml::value(&for_sh(command, for_container)?, "  ")),
            Place::Jenkinsfile => jenkinsfile::step(command, for_command(&tokens(command)?)),
            Place::Ansible => ansible::task(command, for_command(&tokens(command)?)),
            Place::Terraform => terraform::command(&for_sh(command, for_command)?),
            Place::PowerShell(version) => powershell::line(command, *version)?,
        })
    }
}

/// GitHub gives the text to bash, which does not need to be called.
fn github_step(command: &str) -> Result<String, String> {
    if command.contains("${{") {
        return Err("GitHub would replace the ${{ of this command: put it in a script".to_string());
    }
    Ok(format!("- run: {}", yaml::value(command, "    ")))
}

/// These files give their text to `sh`, so a command for bash has to call it.
fn for_sh(command: &str, choose_shell: fn(&[Token]) -> Shell) -> Result<String, String> {
    let shell = choose_shell(&tokens(command)?);
    Ok(match shell {
        Shell::Sh => command.to_string(),
        Shell::Bash => format!("{} -c {}", shell.name(), quoted(command)),
    })
}

/// The program and its arguments, with a shell only if the command needs it.
fn arguments(command: &str, choose_shell: fn(&[Token]) -> Shell) -> Result<Vec<String>, String> {
    if let Some(words) = words_without_shell(command) {
        return Ok(words);
    }
    let shell = choose_shell(&tokens(command)?).name();
    Ok(vec![shell.to_string(), "-c".to_string(), command.to_string()])
}

fn escaped(arguments: Vec<String>, escape: fn(&str) -> String) -> Vec<String> {
    arguments.iter().map(|argument| escape(argument)).collect()
}

/// Make and Compose replace `$name`, and read `$$` as a dollar.
fn double_dollars(text: &str) -> String {
    text.replace('$', "$$")
}
