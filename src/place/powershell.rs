//! PowerShell in Windows, where a person writes `ssh web1 '...'`. Inside its single quotes only the quote is special,
//! but the PowerShell of Windows loses the double quotes when it calls a program.

use crate::shell::words_without_shell;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Version {
    /// `powershell`, the 5.1 that Windows has.
    Windows,
    /// `pwsh`, from 7.3.
    Core,
}

/// For PowerShell these are quotes too, and a pasted text can have them.
const SINGLE_QUOTES: [char; 5] = ['\'', '\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'];

pub fn line(command: &str, version: Version) -> Result<String, String> {
    let words = words_without_shell(command).ok_or(
        "PowerShell can only start a program with its arguments: say what carries the command, as in ssh:web1, \
         without ~, * or $",
    )?;
    let written: Vec<String> = words.iter().map(|text| argument(text, version)).collect();
    Ok(written.join(" "))
}

fn argument(text: &str, version: Version) -> String {
    if is_simple(text) {
        return text.to_string();
    }
    let text = match version {
        Version::Windows => with_kept_quotes(text),
        Version::Core => text.to_string(),
    };
    let mut quoted = String::from("'");
    for character in text.chars() {
        quoted.push(character);
        if SINGLE_QUOTES.contains(&character) {
            quoted.push(character);
        }
    }
    quoted.push('\'');
    quoted
}

fn is_simple(text: &str) -> bool {
    let is_simple = |character: char| character.is_ascii_alphanumeric() || "_+:./=-@".contains(character);
    // PowerShell cuts `-a.b` in two arguments, and `@name` is a variable.
    let is_cut = text.starts_with('-') && text.contains(['.', ':']);
    !text.is_empty() && text.chars().all(is_simple) && !is_cut && !text.starts_with('@')
}

/// A program of Windows reads `\"` as a quote, and then the backslashes before it have to be doubled.
fn with_kept_quotes(text: &str) -> String {
    if text.is_empty() {
        return "\"\"".to_string();
    }
    let mut written = String::new();
    let mut backslashes = 0;
    for character in text.chars() {
        if character == '"' {
            written.push_str(&"\\".repeat(backslashes + 1));
        }
        backslashes = if character == '\\' { backslashes + 1 } else { 0 };
        written.push(character);
    }
    if backslashes > 0 && text.contains(char::is_whitespace) {
        // PowerShell would add quotes because of the space, and the last backslash would escape the one at the end.
        return format!("\"{written}{}\"", "\\".repeat(backslashes));
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_is_written_twice() {
        let command = r#"ssh web1 "echo 'a' \$HOME""#;
        assert_eq!(line(command, Version::Core).unwrap(), "ssh web1 'echo ''a'' $HOME'");
    }

    #[test]
    fn the_powershell_of_windows_needs_a_backslash_before_double_quotes() {
        let command = r#"ssh web1 'echo "a\\" "b"'"#;
        assert_eq!(line(command, Version::Core).unwrap(), r#"ssh web1 'echo "a\\" "b"'"#);
        assert_eq!(line(command, Version::Windows).unwrap(), r#"ssh web1 'echo \"a\\\\\" \"b\"'"#);
    }

    #[test]
    fn the_powershell_of_windows_keeps_a_backslash_at_the_end() {
        assert_eq!(line(r"ssh web1 'ls a\\'", Version::Windows).unwrap(), r#"ssh web1 '"ls a\\\\"'"#);
        assert_eq!(line(r"ssh web1 'ls\\'", Version::Windows).unwrap(), r"ssh web1 'ls\\'");
        assert_eq!(line("run ''", Version::Windows).unwrap(), r#"run '""'"#);
    }

    #[test]
    fn an_option_with_a_dot_is_not_cut() {
        assert_eq!(line("ssh -p2222 -Fa.conf me@web1 ls", Version::Core).unwrap(), "ssh -p2222 '-Fa.conf' me@web1 ls");
    }

    #[test]
    fn a_command_for_a_shell_needs_something_that_carries_it() {
        assert!(line("ls | wc", Version::Core).unwrap_err().contains("ssh:web1"));
    }
}
