//! Splits a line of a unit in words, as systemd does. Its quotes and backslashes are not the ones of a shell.

use std::str::Chars;

pub fn split(line: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut rest = line.trim_start();
    while !rest.is_empty() {
        // Only these two have a meaning without quotes and as a whole word.
        let (word, after) = match rest.split_whitespace().next() {
            Some(";") => return Err("the line has several commands, with ; between them: give only one".to_string()),
            Some(r"\;") => (";".to_string(), &rest[r"\;".len()..]),
            _ => next_word(rest)?,
        };
        words.push(word);
        rest = after.trim_start();
    }
    Ok(words)
}

/// The first word, and what comes after it. Quotes can be in any part of the word, and a backslash has the same
/// meaning inside and outside them.
fn next_word(text: &str) -> Result<(String, &str), String> {
    let mut characters = text.chars();
    // Bytes, because several `\xNN` together can be one character.
    let mut word = Vec::new();
    let mut open_quote = None;
    while let Some(character) = characters.next() {
        match character {
            _ if open_quote.is_none() && character.is_whitespace() => break,
            '\\' => word.extend(escaped(&mut characters)?),
            '"' | '\'' if open_quote.is_none() => open_quote = Some(character),
            _ if open_quote == Some(character) => open_quote = None,
            _ => word.extend(bytes(character)),
        }
    }
    if let Some(quote) = open_quote {
        return Err(format!("the line is not complete: a {quote} is not closed"));
    }
    let word = String::from_utf8(word).map_err(|_| "the bytes of a \\x in the line are not UTF-8 text")?;
    Ok((word, characters.as_str()))
}

fn bytes(character: char) -> Vec<u8> {
    character.to_string().into_bytes()
}

/// What a backslash and the characters after it mean.
fn escaped(characters: &mut Chars) -> Result<Vec<u8>, String> {
    let character = characters.next().ok_or("the line is not complete: it ends with a backslash")?;
    let found = match character {
        'x' => number(characters, 2, 16).and_then(one_byte),
        'u' => number(characters, 4, 16).and_then(char::from_u32).map(bytes),
        'U' => number(characters, 8, 16).and_then(char::from_u32).map(bytes),
        '0'..='7' => {
            let first = character.to_digit(8);
            first.zip(number(characters, 2, 8)).and_then(|(first, rest)| one_byte(first * 64 + rest))
        }
        _ => simple_escape(character).map(bytes),
    };
    // No argument can have a zero inside.
    let found = found.filter(|bytes| bytes != b"\0");
    found.ok_or_else(|| format!("systemd does not accept \\{character}: write \\\\{character} for a backslash"))
}

fn one_byte(code: u32) -> Option<Vec<u8>> {
    u8::try_from(code).ok().map(|byte| vec![byte])
}

fn simple_escape(character: char) -> Option<char> {
    Some(match character {
        'a' => '\u{7}',
        'b' => '\u{8}',
        'f' => '\u{c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'v' => '\u{b}',
        's' => ' ',
        '\\' | '"' | '\'' => character,
        _ => return None,
    })
}

fn number(characters: &mut Chars, length: usize, base: u32) -> Option<u32> {
    let mut value = 0;
    for _ in 0..length {
        value = value * base + characters.next()?.to_digit(base)?;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backslash_is_the_same_inside_quotes() {
        assert_eq!(split(r#"a\x20b 'it\'s' c"d e""#).unwrap(), ["a b", "it's", "cd e"]);
        assert_eq!(split(r"'\xc3\xa9\u00e9\101'").unwrap(), ["ééA"]);
    }

    #[test]
    fn a_semicolon_alone_has_a_meaning() {
        assert_eq!(split(r"find a -exec b \;").unwrap(), ["find", "a", "-exec", "b", ";"]);
        assert_eq!(split("sh -c 'a ; b'").unwrap(), ["sh", "-c", "a ; b"]);
        assert!(split("a ; b").unwrap_err().contains("several"));
        assert!(split(r"sh -c 'find a -exec b \;'").unwrap_err().contains(r"does not accept \;"));
    }

    #[test]
    fn what_is_not_complete_is_an_error() {
        assert!(split("a 'b").unwrap_err().contains("not closed"));
        assert!(split(r"grep '\d'").unwrap_err().contains(r"does not accept \d"));
        assert!(split(r"tr a '\000'").unwrap_err().contains(r"does not accept \0"));
    }
}
