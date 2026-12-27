//! Kubernetes replaces `$(NAME)` in `command` and `args` if the container has that variable, and reads `$$` as a
//! dollar. This follows its reader, so that only what it would change is written in another way.

enum Dollar {
    /// Kubernetes would change it, so it is written twice.
    Double,
    /// It stays as it is, and Kubernetes reads this many bytes at once.
    Keep(usize),
}

pub fn escape(text: &str) -> String {
    let mut escaped = String::new();
    let mut rest = text;
    while let Some(position) = rest.find('$') {
        let (before, from_dollar) = rest.split_at(position);
        escaped.push_str(before);
        let length = match read_dollar(from_dollar) {
            Dollar::Keep(length) => length,
            Dollar::Double => {
                escaped.push('$');
                1
            }
        };
        escaped.push_str(&from_dollar[..length]);
        rest = &from_dollar[length..];
    }
    escaped.push_str(rest);
    escaped
}

fn read_dollar(text: &str) -> Dollar {
    let after = &text[1..];
    let Some(inside) = after.strip_prefix('(') else {
        return match after.chars().next() {
            Some('$') => Dollar::Double,
            next => Dollar::Keep(1 + next.map_or(0, char::len_utf8)),
        };
    };
    match inside.find(')') {
        Some(end) if can_be_variable(&inside[..end]) => Dollar::Double,
        Some(end) => Dollar::Keep("$()".len() + end),
        None => Dollar::Keep("$(".len()),
    }
}

/// A container cannot have a variable whose name has a space, such as the `cat file` of `$(cat file)`.
fn can_be_variable(name: &str) -> bool {
    !name.contains(|character: char| character.is_whitespace() || character == '$')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_variables_stay() {
        assert_eq!(escape("echo $HOME ${HOME}"), "echo $HOME ${HOME}");
        assert_eq!(escape("echo $(cat file)"), "echo $(cat file)");
    }

    #[test]
    fn what_kubernetes_would_replace_is_escaped() {
        assert_eq!(escape("kill $$"), "kill $$$");
        assert_eq!(escape("kill $$ now"), "kill $$$ now");
        assert_eq!(escape("echo $(HOSTNAME)"), "echo $$(HOSTNAME)");
    }

    #[test]
    fn what_is_inside_another_command_is_not_read_again() {
        assert_eq!(escape("echo $(cat $(ls))"), "echo $(cat $(ls))");
    }
}
