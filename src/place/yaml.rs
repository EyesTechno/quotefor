//! Texts written so that YAML reads them back the same.

use super::literal::{json, json_list, OTHER_LINE_ENDS};

/// Other words can be a number or `true` for YAML, so they always go in quotes.
const CLEAR_ARGUMENTS: [&str; 3] = ["sh", "bash", "-c"];
/// Alone, some readers take these for a value that is not a text.
const NOT_TEXTS: [&str; 9] = ["true", "false", "yes", "no", "on", "off", "null", "y", "n"];

/// The `command` of a container. A text that would need escapes goes in a block, where it can be read.
pub fn command(arguments: &[String]) -> String {
    let is_clear_in_quotes = |text: &String| !text.contains(['"', '\\', '\n']);
    if arguments.iter().all(is_clear_in_quotes) || !arguments.iter().all(|text| can_be_block(text)) {
        return format!("command: {}", json_list(arguments));
    }
    let items: Vec<String> = arguments.iter().map(|argument| argument_item(argument)).collect();
    format!("command:\n{}", items.join("\n"))
}

fn argument_item(text: &str) -> String {
    if CLEAR_ARGUMENTS.contains(&text) {
        return format!("  - {text}");
    }
    if !text.contains(['"', '\\', '\n']) {
        return format!("  - {}", json(text));
    }
    format!("  - {}", block(text, "    "))
}

/// The value after `name:` or `-`, as a person would write it. The margin is for a text of several lines.
pub fn value(text: &str, margin: &str) -> String {
    if can_be_plain(text) {
        text.to_string()
    } else if can_be_block(text) {
        block(text, margin)
    } else {
        json(text)
    }
}

/// Without quotes, `: ` makes a key, ` #` a comment, and many symbols at the start have a meaning.
fn can_be_plain(text: &str) -> bool {
    let has_clear_start = text.starts_with(|character: char| character.is_ascii_alphabetic() || character == '/');
    (has_clear_start || text.starts_with("./"))
        && !text.contains(": ")
        && !text.contains(" #")
        && !text.contains(char::is_control)
        && !text.contains(OTHER_LINE_ENDS)
        && !text.ends_with([' ', ':'])
        && !NOT_TEXTS.contains(&text.to_ascii_lowercase().as_str())
}

/// A block takes its margin from its first line, and cannot have control characters.
fn can_be_block(text: &str) -> bool {
    let is_special = |character: char| character.is_control() && character != '\n' && character != '\t';
    !text.starts_with([' ', '\t', '\n'])
        && !text.ends_with('\n')
        && !text.contains(is_special)
        && !text.contains(OTHER_LINE_ENDS)
}

fn block(text: &str, margin: &str) -> String {
    let mut block = String::from("|-");
    for line in text.lines() {
        let margin = if line.is_empty() { "" } else { margin };
        block.push_str(&format!("\n{margin}{line}"));
    }
    block
}

#[cfg(test)]
mod tests {
    use super::*;

    fn container(script: &str) -> String {
        command(&["sh".to_string(), "-c".to_string(), script.to_string()])
    }

    #[test]
    fn a_simple_command_goes_in_one_line() {
        assert_eq!(container("ls | wc -l"), r#"command: ["sh", "-c", "ls | wc -l"]"#);
    }

    #[test]
    fn a_text_with_quotes_goes_in_a_block_without_escapes() {
        assert_eq!(container("echo \"a\"\nls"), "command:\n  - sh\n  - -c\n  - |-\n    echo \"a\"\n    ls");
    }

    #[test]
    fn a_value_without_special_characters_stays_as_it_is() {
        for text in ["grep -c \"a\" b | wc", "curl https://example.com/#a", "./build.sh"] {
            assert_eq!(value(text, "  "), text);
        }
    }

    #[test]
    fn a_value_that_yaml_would_read_in_another_way_goes_in_a_block() {
        assert_eq!(value("echo 'a: b'", "  "), "|-\n  echo 'a: b'");
        assert_eq!(value("ls # all", "  "), "|-\n  ls # all");
        assert_eq!(value("[ -f a ]", "  "), "|-\n  [ -f a ]");
        assert_eq!(value("true", "  "), "|-\n  true");
        assert_eq!(value("cd a\n\nls", "  "), "|-\n  cd a\n\n  ls");
    }

    #[test]
    fn a_value_that_cannot_be_a_block_goes_in_quotes() {
        assert_eq!(value("echo '\u{1b}'", "  "), r#""echo '\u001b'""#);
    }
}
