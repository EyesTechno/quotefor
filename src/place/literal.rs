//! Texts written so that JSON, Python and YAML read them back the same.

/// JSON does not need these escaped, but YAML can take them for the end of a line.
const OTHER_LINE_ENDS: [char; 3] = ['\u{85}', '\u{2028}', '\u{2029}'];

/// Other words can be a number or `true` for YAML, so they always go in quotes.
const CLEAR_IN_YAML: [&str; 3] = ["sh", "bash", "-c"];

/// Python reads a text written like this in the same way as JSON.
pub fn json(text: &str) -> String {
    let mut written = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            '\n' => written.push_str("\\n"),
            '\t' => written.push_str("\\t"),
            _ if character.is_control() || OTHER_LINE_ENDS.contains(&character) => {
                written.push_str(&format!("\\u{:04x}", u32::from(character)));
            }
            _ => written.push(character),
        }
    }
    written.push('"');
    written
}

/// `["sh", "-c", "ls | wc -l"]`
pub fn json_list(texts: &[String]) -> String {
    let written: Vec<String> = texts.iter().map(|text| json(text)).collect();
    format!("[{}]", written.join(", "))
}

/// The `command` of a container. A text that would need escapes goes in a block, where it can be read.
pub fn yaml_command(arguments: &[String]) -> String {
    let is_clear_in_quotes = |text: &String| !text.contains(['"', '\\', '\n']);
    if arguments.iter().all(is_clear_in_quotes) || !arguments.iter().all(|text| can_be_block(text)) {
        return format!("command: {}", json_list(arguments));
    }
    let items: Vec<String> = arguments.iter().map(|argument| yaml_item(argument)).collect();
    format!("command:\n{}", items.join("\n"))
}

/// A block takes its margin from its first line, and cannot have control characters.
fn can_be_block(text: &str) -> bool {
    let is_special = |character: char| character.is_control() && character != '\n' && character != '\t';
    !text.starts_with([' ', '\t', '\n'])
        && !text.ends_with('\n')
        && !text.contains(is_special)
        && !text.contains(OTHER_LINE_ENDS)
}

fn yaml_item(text: &str) -> String {
    if CLEAR_IN_YAML.contains(&text) {
        return format!("  - {text}");
    }
    if !text.contains(['"', '\\', '\n']) {
        return format!("  - {}", json(text));
    }
    let mut block = String::from("  - |-");
    for line in text.lines() {
        let margin = if line.is_empty() { "" } else { "    " };
        block.push_str(&format!("\n{margin}{line}"));
    }
    block
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(script: &str) -> String {
        yaml_command(&["sh".to_string(), "-c".to_string(), script.to_string()])
    }

    #[test]
    fn a_text_is_escaped_for_json() {
        assert_eq!(json("a \"b\" \\ \n\t\u{1b}é"), r#""a \"b\" \\ \n\t\u001bé""#);
    }

    #[test]
    fn a_simple_command_goes_in_one_line() {
        assert_eq!(command("ls | wc -l"), r#"command: ["sh", "-c", "ls | wc -l"]"#);
    }

    #[test]
    fn a_text_with_quotes_goes_in_a_block_without_escapes() {
        assert_eq!(command("echo \"a\"\nls"), "command:\n  - sh\n  - -c\n  - |-\n    echo \"a\"\n    ls");
    }
}
