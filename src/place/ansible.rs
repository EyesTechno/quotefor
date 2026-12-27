//! Ansible replaces `{{ }}` in every text, so the `--format` of Docker needs `!unsafe`. The command goes in `cmd`,
//! because in the line of the module Ansible takes words such as `chdir=/srv` for its own.

use super::yaml;
use crate::shell::Shell;

const TEMPLATE_STARTS: [&str; 3] = ["{{", "{%", "{#"];
const MARGIN: &str = "    ";

/// The module and its arguments, for a task.
pub fn task(command: &str, shell: Shell) -> String {
    let is_template = TEMPLATE_STARTS.iter().any(|start| command.contains(start));
    let tag = if is_template { "!unsafe " } else { "" };
    let mut task = format!("ansible.builtin.shell:\n  cmd: {tag}{}", yaml::value(command, MARGIN));
    if shell == Shell::Bash {
        task.push_str("\n  executable: /bin/bash");
    }
    task
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_of_docker_is_not_a_template() {
        let expected = "ansible.builtin.shell:\n  cmd: !unsafe docker ps --format '{{.Names}}'";
        assert_eq!(task("docker ps --format '{{.Names}}'", Shell::Sh), expected);
    }

    #[test]
    fn the_length_of_a_variable_is_not_a_comment() {
        assert!(task("echo ${#name}", Shell::Sh).contains("!unsafe"));
    }

    #[test]
    fn bash_is_another_argument() {
        let expected = "ansible.builtin.shell:\n  cmd: source env && ls\n  executable: /bin/bash";
        assert_eq!(task("source env && ls", Shell::Bash), expected);
    }
}
