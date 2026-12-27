//! In a recipe, `$$` is a dollar and any other `$` is of make, which replaces it before the shell sees it.

/// Before the command they say if make shows it, or if it goes on after a failure.
const PREFIXES: [char; 5] = ['@', '-', '+', ' ', '\t'];
/// With a backslash at its end, a line goes on in the next one, which loses its first tab.
const CONTINUATION: &str = "\\\n";

pub fn read(recipe: &str) -> Result<String, String> {
    let line = recipe.trim_end().trim_start_matches(PREFIXES).replace("\\\n\t", CONTINUATION);
    if line.replace(CONTINUATION, "").contains('\n') {
        return Err("give only one line of the recipe: make runs each one in another shell".to_string());
    }
    let mut command = String::new();
    let mut rest = line.as_str();
    while let Some(position) = rest.find('$') {
        let (before, from_dollar) = rest.split_at(position);
        command.push_str(before);
        let Some(after) = from_dollar.strip_prefix("$$") else {
            let name = make_variable(from_dollar);
            return Err(format!("{name} has its value only inside make: write the value in its place, and try again"));
        };
        command.push('$');
        rest = after;
    }
    command.push_str(rest);
    Ok(command)
}

/// `$(name)`, `${name}` or `$@`, from its dollar.
fn make_variable(text: &str) -> &str {
    let close = match text[1..].chars().next() {
        Some('(') => ')',
        Some('{') => '}',
        next => return &text[..1 + next.map_or(0, char::len_utf8)],
    };
    text.find(close).map_or(text, |end| &text[..=end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_dollars_are_one() {
        assert_eq!(read("\techo $$HOME $$(date) $$$$").unwrap(), "echo $HOME $(date) $$");
    }

    #[test]
    fn what_is_only_for_make_goes_away() {
        assert_eq!(read("\t@-ls -l").unwrap(), "ls -l");
        assert_eq!(read("\tls \\\n\t  -l\n").unwrap(), "ls \\\n  -l");
    }

    #[test]
    fn a_variable_of_make_is_an_error_with_its_name() {
        assert!(read("\t$(CC) -o a").unwrap_err().starts_with("$(CC) has"));
        assert!(read("\tcat $< > a").unwrap_err().starts_with("$< has"));
    }

    #[test]
    fn two_lines_are_two_shells() {
        assert!(read("\tcd a\n\tls").unwrap_err().contains("one line"));
    }
}
