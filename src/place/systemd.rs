//! systemd splits `ExecStart=` with its own rules: a backslash is special inside single quotes too, `%` starts a
//! specifier and `$` a variable.

pub fn exec_start(arguments: &[String]) -> String {
    let words: Vec<String> = arguments.iter().enumerate().map(|(index, argument)| word(argument, index == 0)).collect();
    format!("ExecStart={}", words.join(" "))
}

fn word(text: &str, is_program: bool) -> String {
    let is_simple = |character: char| character.is_ascii_alphanumeric() || "_+:,./=@-".contains(character);
    // Before the program, some symbols such as `-` and `@` have a meaning.
    let is_plain = !text.is_empty() && text.chars().all(is_simple);
    let is_clear_program = text.starts_with(|character: char| character.is_ascii_alphanumeric() || character == '/');
    if is_plain && (!is_program || is_clear_program) {
        return text.to_string();
    }
    let quote = if text.contains('"') && !text.contains('\'') { '\'' } else { '"' };
    let mut written = String::from(quote);
    for character in text.chars() {
        match character {
            '\\' => written.push_str("\\\\"),
            '\n' => written.push_str("\\n"),
            '\t' => written.push_str("\\t"),
            '%' => written.push_str("%%"),
            '$' => written.push_str("$$"),
            _ if character == quote => written.extend(['\\', quote]),
            _ if character.is_ascii_control() => written.push_str(&format!("\\x{:02x}", u32::from(character))),
            _ => written.push(character),
        }
    }
    written.push(quote);
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(arguments: &[&str]) -> String {
        exec_start(&arguments.iter().map(|argument| argument.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn simple_words_go_without_quotes() {
        assert_eq!(line(&["nginx", "-g", "daemon off;"]), r#"ExecStart=nginx -g "daemon off;""#);
    }

    #[test]
    fn dollars_percents_and_backslashes_are_escaped() {
        assert_eq!(line(&["sh", "-c", "date +%F \\\n$A"]), r#"ExecStart=sh -c "date +%%F \\\n$$A""#);
    }

    #[test]
    fn the_quotes_are_the_ones_that_the_text_does_not_have() {
        assert_eq!(line(&["sh", "-c", "echo \"a\""]), r#"ExecStart=sh -c 'echo "a"'"#);
        assert_eq!(line(&["sh", "-c", "echo 'a'"]), r#"ExecStart=sh -c "echo 'a'""#);
    }
}
