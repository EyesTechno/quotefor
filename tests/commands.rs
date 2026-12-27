//! Runs the program as a person does. On Linux and macOS, it also gives what it writes to the real `sh` and `make`,
//! and checks that they do the same as with the command alone.

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn quotefor(steps: &[&str], command: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_quotefor"))
        .args(steps)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // With a wrong step it ends without reading, and then this cannot be written.
    let _ = child.stdin.take().unwrap().write_all(command.as_bytes());
    child.wait_with_output().unwrap()
}

fn written(steps: &[&str], command: &str) -> String {
    let output = quotefor(steps, command);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

fn error(steps: &[&str], command: &str) -> String {
    let output = quotefor(steps, command);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn each_file_gets_the_command_in_its_own_way() {
    let command = "echo \"$HOME\" | grep -c a > /tmp/%a\n";
    let expected = [
        ("crontab:0 3 * * *", "0 3 * * * echo \"$HOME\" | grep -c a > /tmp/\\%a\n"),
        ("makefile", "\techo \"$$HOME\" | grep -c a > /tmp/%a\n"),
        ("systemd", "ExecStart=sh -c 'echo \"$$HOME\" | grep -c a > /tmp/%%a'\n"),
        ("dockerfile", "CMD [\"sh\", \"-c\", \"echo \\\"$HOME\\\" | grep -c a > /tmp/%a\"]\n"),
        ("compose", "command:\n  - sh\n  - -c\n  - |-\n    echo \"$$HOME\" | grep -c a > /tmp/%a\n"),
        ("kubernetes", "command:\n  - sh\n  - -c\n  - |-\n    echo \"$HOME\" | grep -c a > /tmp/%a\n"),
        ("github", "- run: echo \"$HOME\" | grep -c a > /tmp/%a\n"),
        ("gitlab", "- echo \"$HOME\" | grep -c a > /tmp/%a\n"),
        ("jenkinsfile", "sh 'echo \"$HOME\" | grep -c a > /tmp/%a'\n"),
        ("ansible", "ansible.builtin.shell:\n  cmd: echo \"$HOME\" | grep -c a > /tmp/%a\n"),
        ("terraform", "command = <<EOT\necho \"$HOME\" | grep -c a > /tmp/%a\nEOT\n"),
        ("package.json", "\"echo \\\"$HOME\\\" | grep -c a > /tmp/%a\"\n"),
        ("python", "subprocess.run([\"sh\", \"-c\", \"echo \\\"$HOME\\\" | grep -c a > /tmp/%a\"])\n"),
        ("ssh:web1", "ssh web1 'echo \"$HOME\" | grep -c a > /tmp/%a'\n"),
        ("sudo", "sudo sh -c 'echo \"$HOME\" | grep -c a > /tmp/%a'\n"),
    ];
    for (place, text) in expected {
        assert_eq!(written(&[place], command), text, "{place}");
    }
}

#[test]
fn a_command_that_needs_no_shell_goes_without_one() {
    assert_eq!(written(&["dockerfile"], "nginx -g 'daemon off;'"), "CMD [\"nginx\", \"-g\", \"daemon off;\"]\n");
    assert_eq!(written(&["docker:web"], "nginx -s reload"), "docker exec web nginx -s reload\n");
}

#[test]
fn bash_is_called_when_sh_does_not_understand_the_command() {
    assert_eq!(written(&["makefile"], "[[ -f a ]] && ls"), "\tbash -c '[[ -f a ]] && ls'\n");
}

#[test]
fn a_colon_does_not_make_a_key_in_a_workflow() {
    let command = "curl -H 'Accept: text/html' example.com";
    assert_eq!(written(&["github"], command), format!("- run: |-\n    {command}\n"));
    assert_eq!(written(&["gitlab"], command), format!("- |-\n  {command}\n"));
    assert!(error(&["github"], "echo '${{ a }}'").contains("GitHub"));
}

#[test]
fn github_gives_the_text_to_bash_and_gitlab_can_give_it_to_sh() {
    assert_eq!(written(&["github"], "source env && ls"), "- run: source env && ls\n");
    assert_eq!(written(&["gitlab"], "source env && ls"), "- bash -c 'source env && ls'\n");
}

#[test]
fn what_other_files_would_replace_stays() {
    let format = "docker ps --format '{{.Names}}'";
    assert_eq!(written(&["ansible"], format), format!("ansible.builtin.shell:\n  cmd: !unsafe {format}\n"));
    assert_eq!(written(&["terraform"], "echo ${HOME}"), "command = \"echo $${HOME}\"\n");
    assert_eq!(written(&["jenkinsfile"], r"sed s/\./-/ a"), "sh 'sed s/\\\\./-/ a'\n");
}

#[test]
fn a_line_of_a_file_goes_to_the_terminal_or_to_another_file() {
    let line = "0 3 * * * echo \"$(date +\\%F)\" > /tmp/a\n";
    assert_eq!(written(&["--from", "crontab"], line), "echo \"$(date +%F)\" > /tmp/a\n");
    let unit = "ExecStart=sh -c 'echo \"$$(date +%%F)\" > /tmp/a'\n";
    assert_eq!(written(&["--from", "crontab", "systemd"], line), unit);
    assert_eq!(written(&["--from=systemd", "make"], unit), "\techo \"$$(date +%F)\" > /tmp/a\n");
}

#[test]
fn a_line_that_its_file_would_cut_is_explained() {
    assert!(error(&["--from", "crontab"], "@daily echo \"$(date +%F)\"").contains("\\%"));
    assert!(error(&["--from", "makefile"], "\t$(CC) a.c").contains("$(CC)"));
}

#[test]
fn lines_pasted_from_windows_are_the_same() {
    assert_eq!(written(&["crontab"], "cd /srv\r\nmake\r\n"), "cd /srv; make\n");
}

#[test]
fn what_is_wrong_is_said_and_nothing_is_written() {
    assert!(error(&["crontab"], "echo 'a").contains("not complete"));
    assert!(error(&["crontab"], "\n").contains("no command"));
    assert!(error(&["crontab"], &"a".repeat(2000)).contains("script"));
    assert!(error(&["ssh"], "ls").contains("ssh:web1"));
    assert!(error(&["ssh:web1", "crontab"], "ls").contains("first"));
}

#[test]
fn a_command_of_bash_for_sh_is_written_with_a_note() {
    let note = |steps: &[&str], command: &str| String::from_utf8(quotefor(steps, command).stderr).unwrap();
    assert_eq!(written(&["sh"], "[[ -f a ]]"), "sh -c '[[ -f a ]]'\n");
    assert!(note(&["sh"], "[[ -f a ]]").contains("use bash"));
    assert!(note(&["compose", "docker exec app sh -c"], "echo $UID").contains("use bash"));
    assert_eq!(note(&["sh"], "[ -f a ]"), "");
    assert_eq!(note(&["bash"], "[[ -f a ]]"), "");
    assert_eq!(note(&["sh", "bash"], "[[ -f a ]]"), "");
}

#[test]
fn powershell_starts_the_program_that_carries_the_command() {
    let command = "\u{feff}echo \"$HOME\" 'a'\r\n";
    assert_eq!(written(&["pwsh", "ssh:web1"], command), "ssh web1 'echo \"$HOME\" ''a'''\n");
    assert_eq!(written(&["powershell", "ssh:web1"], command), "ssh web1 'echo \\\"$HOME\\\" ''a'''\n");
    assert!(error(&["pwsh"], "ls | wc").contains("ssh:web1"));
}

/// `quotefor --from TEXT` writes the text in its error, so it shows the argument that PowerShell gives to a program.
#[cfg(windows)]
#[test]
fn both_powershells_give_the_same_argument_to_a_program() {
    const COMMANDS: [&str; 8] = [
        r#"echo "a b" 'c d' $HOME `date` "$(ls)""#,
        r#"printf '%s\n' "a\\" 'b\' "\"c\"" | cat"#,
        r#"echo"a""#,
        r#"echo a\"b c"#,
        r"ls a\ b\\",
        r"ls\\",
        "if true; then\n  echo \"two lines\"\nfi",
        "awk '{ print $1 }' a > b && echo 100% @c , ; #d",
    ];
    let folder = std::path::Path::new(env!("CARGO_BIN_EXE_quotefor")).parent().unwrap();
    let path = format!("{};{}", folder.display(), std::env::var("PATH").unwrap());
    let script = std::env::temp_dir().join(format!("quotefor-{}.ps1", std::process::id()));
    for shell in ["powershell", "pwsh"] {
        for command in COMMANDS {
            std::fs::write(&script, written(&[shell, "quotefor --from"], command)).unwrap();
            let arguments = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"];
            let Ok(output) = Command::new(shell).args(arguments).arg(&script).env("PATH", &path).output() else {
                // Windows has the first one, and the second is installed apart.
                assert_eq!(shell, "pwsh");
                break;
            };
            let received = String::from_utf8(output.stderr).unwrap();
            assert!(received.ends_with(&format!("and not {command}\n")), "{shell}: {command}\n{received}");
        }
    }
    std::fs::remove_file(&script).unwrap();
}

#[cfg(unix)]
mod with_real_shells {
    use super::*;

    /// All of them only print, and the same on every computer.
    const COMMANDS: [&str; 8] = [
        r#"printf '%s\n' "it's" 'a "b"' \$HOME '$HOME' "100%""#,
        r#"a='x  y'; printf '%s\n' "$a" "${a%y}" $((1 + 2)) "$(printf '%s' 'in "side"')""#,
        r#"printf '%s\n' 'a\\b' "a\\b" a\\b '\%' "\%" \%"#,
        r#"printf '%s\n' `printf '%s' back`; printf '%s\n' '#no' a#b # yes"#,
        "for a in 1 2; do\n  # each one\n  printf '%s\\n' \"$a\"\ndone\n\
         case x in\n  x)\n    printf 'x\\n'\n    ;;\nesac",
        "f() {\n  printf '%s\\n' \"$1\" \\\n    \"$2\"\n}\nif true\nthen\n  f a 'b c'\nelse\n  f d\nfi",
        "cat <<'END'\nit's 100% \\ $HOME\nEND\nprintf 'after\\n'",
        "printf '%s\\n' 'two\nlines, 50%' &&\n  printf 'end\\n'",
    ];

    fn output(program: &str, arguments: &[&str]) -> String {
        let output = Command::new(program).args(arguments).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn a_shell_inside_others_gets_the_same_command() {
        for command in COMMANDS {
            let expected = output("sh", &["-c", command]);
            assert_eq!(output("sh", &["-c", &written(&["sh", "sh", "bash"], command)]), expected, "{command}");
        }
    }

    #[test]
    fn make_gives_the_same_command_to_the_shell() {
        let folder = std::env::temp_dir().join(format!("quotefor-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let makefile = folder.join("Makefile");
        for command in COMMANDS {
            let expected = output("sh", &["-c", command]);
            std::fs::write(&makefile, format!("all:\n{}", written(&["makefile", "sh"], command))).unwrap();
            assert_eq!(output("make", &["-s", "-f", makefile.to_str().unwrap()]), expected, "{command}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// What cron does to a line is written here in its two versions: some join `\\` and others do not.
    #[test]
    fn every_cron_gives_the_same_command_to_the_shell() {
        for command in COMMANDS {
            let line = written(&["crontab"], command);
            assert!(!line.contains(r"\\"), "{line}");
            let received = line.replace(r"\%", "%");
            assert_eq!(output("sh", &["-c", &received]), output("sh", &["-c", command]), "{command}");
        }
    }
}
