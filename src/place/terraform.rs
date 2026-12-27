//! Terraform replaces `${...}` and runs `%{...}` in its texts, also in the ones of several lines.

use super::literal::json;

const DELIMITER: &str = "EOT";

/// `command = "..."`, or with a `<<EOT` if the text would need escapes. There, a backslash is a normal character.
pub fn command(text: &str) -> String {
    let text = text.replace("${", "$${").replace("%{", "%%{");
    let has_escapes = json(&text).len() > text.len() + "\"\"".len();
    let is_special = |character: char| character.is_control() && character != '\n' && character != '\t';
    if !has_escapes || text.contains(is_special) {
        return format!("command = {}", json(&text));
    }
    let delimiter = delimiter(&text);
    format!("command = <<{delimiter}\n{text}\n{delimiter}")
}

/// One that is not a line of the text.
fn delimiter(text: &str) -> String {
    let mut delimiter = DELIMITER.to_string();
    while text.lines().any(|line| line.trim() == delimiter) {
        delimiter.push('_');
    }
    delimiter
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_terraform_would_replace_is_written_twice() {
        assert_eq!(command("echo $HOME ${HOME}"), r#"command = "echo $HOME $${HOME}""#);
        assert_eq!(command("curl -w '%{http_code}' a"), r#"command = "curl -w '%%{http_code}' a""#);
    }

    #[test]
    fn a_text_that_needs_escapes_goes_in_its_own_lines() {
        assert_eq!(command("echo \"a\"\nls"), "command = <<EOT\necho \"a\"\nls\nEOT");
    }

    #[test]
    fn the_last_line_is_not_one_of_the_text() {
        assert_eq!(command("cat <<EOT\na\nEOT"), "command = <<EOT_\ncat <<EOT\na\nEOT\nEOT_");
    }
}
