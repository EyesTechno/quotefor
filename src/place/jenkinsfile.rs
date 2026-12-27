//! A Jenkinsfile is Groovy. Inside its single quotes a `$` is a normal character, but a backslash is not.

use crate::shell::Shell;

const TRIPLE_QUOTES: &str = "'''";

/// `sh '...'`, with three quotes if the script has quotes or several lines.
pub fn step(script: &str, shell: Shell) -> String {
    let script = match shell {
        // Jenkins runs the script with the program of its first line, if there is one.
        Shell::Bash if !script.starts_with("#!") => format!("#!/usr/bin/env bash\n{script}"),
        _ => script.to_string(),
    };
    let escaped = script.replace('\\', r"\\");
    if escaped.contains(['\'', '\n']) {
        format!("sh {TRIPLE_QUOTES}{}{TRIPLE_QUOTES}", without_joined_quotes(&escaped))
    } else {
        format!("sh '{escaped}'")
    }
}

/// Inside three quotes, one alone is normal text. With another one after it, or at the end, they could close.
fn without_joined_quotes(text: &str) -> String {
    let mut written = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\'' && matches!(characters.peek(), Some('\'') | None) {
            written.push('\\');
        }
        written.push(character);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dollar_stays_and_a_backslash_is_doubled() {
        assert_eq!(step(r"ls $HOME | sed s/\./-/", Shell::Sh), r"sh 'ls $HOME | sed s/\\./-/'");
    }

    #[test]
    fn a_script_with_quotes_goes_in_three_of_them() {
        assert_eq!(step("awk '{print $1}' a", Shell::Sh), "sh '''awk '{print $1}' a'''");
        assert_eq!(step("ls\npwd", Shell::Sh), "sh '''ls\npwd'''");
    }

    #[test]
    fn a_quote_at_the_end_does_not_join_the_ones_that_close() {
        assert_eq!(step("echo 'a'", Shell::Sh), r"sh '''echo 'a\''''");
        assert_eq!(step("echo ''", Shell::Sh), r"sh '''echo \'\''''");
        assert_eq!(step(r"echo \'", Shell::Sh), r"sh '''echo \\\''''");
    }

    #[test]
    fn bash_is_asked_for_in_the_first_line() {
        assert_eq!(step("source a", Shell::Bash), "sh '''#!/usr/bin/env bash\nsource a'''");
        assert_eq!(step("#!/bin/bash\nsource a", Shell::Bash), "sh '''#!/bin/bash\nsource a'''");
    }
}
