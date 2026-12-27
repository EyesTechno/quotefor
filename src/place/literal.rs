//! Texts written so that JSON and Python read them back the same.

/// JSON does not need these escaped, but YAML can take them for the end of a line.
pub const OTHER_LINE_ENDS: [char; 3] = ['\u{85}', '\u{2028}', '\u{2029}'];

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_escaped_for_json() {
        assert_eq!(json("a \"b\" \\ \n\t\u{1b}é"), r#""a \"b\" \\ \n\t\u001bé""#);
    }
}
