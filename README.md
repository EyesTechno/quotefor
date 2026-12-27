# quotefor

Your command works in the terminal. `quotefor` writes it so that it still works **inside a crontab, a Makefile, `ssh`, YAML** and others, where `%`, `$`, `\` and quotes mean something else.

```console
$ cat command
docker logs app | grep -c "$(date +%F)" > /tmp/today

$ quotefor crontab:'0 3 * * *' < command
0 3 * * * docker logs app | grep -c "$(date +\%F)" > /tmp/today

$ quotefor makefile < command
	docker logs app | grep -c "$$(date +%F)" > /tmp/today

$ quotefor systemd < command
ExecStart=sh -c 'docker logs app | grep -c "$$(date +%%F)" > /tmp/today'

$ quotefor ssh:web1 sudo < command
ssh web1 "sudo sh -c 'docker logs app | grep -c \"\$(date +%F)\" > /tmp/today'"
```

It only writes text: it never runs the command, opens no files and does not use the network.

## Install

[Download the program](https://github.com/EyesTechno/quotefor/releases/latest) for Linux, macOS or Windows and put it in a folder of your `PATH`. On Linux and macOS, this gets the right one:

```bash
case $(uname -sm) in
  'Darwin arm64') target=aarch64-apple-darwin ;;
  'Darwin x86_64') target=x86_64-apple-darwin ;;
  'Linux aarch64') target=aarch64-unknown-linux-musl ;;
  *) target=x86_64-unknown-linux-musl ;;
esac
curl -fsSL "https://github.com/EyesTechno/quotefor/releases/latest/download/quotefor-$target.tar.gz" | tar -xz
sudo mkdir -p /usr/local/bin && sudo install "quotefor-$target/quotefor" /usr/local/bin/
```

With [Rust](https://rustup.rs) 1.80 or later:

```bash
cargo install --git https://github.com/EyesTechno/quotefor
```

## Use

Give it the command in its input, so that you do not have to quote it for `quotefor` too. Without `<` or a pipe, it waits for you to paste the command and press Ctrl-D (in Windows, Ctrl-Z and Enter).

```bash
quotefor makefile                      # paste, Enter, Ctrl-D
pbpaste | quotefor compose | pbcopy    # from the clipboard to the clipboard, on macOS
quotefor crontab ssh:web1 docker:db    # a line of cron that enters web1, and there the container db
```

| Where | What it writes |
| --- | --- |
| `crontab`, `crontab:'0 3 * * *'` | A line, after its schedule |
| `makefile` | A line of a recipe |
| `systemd` | `ExecStart=` |
| `dockerfile` | `CMD [...]` |
| `compose`, `kubernetes` | `command:` |
| `github` | A step of a workflow of GitHub Actions, `- run:` |
| `gitlab` | A line of `script:` of GitLab CI |
| `jenkinsfile` | A step, `sh '...'` |
| `ansible` | `ansible.builtin.shell:` |
| `terraform` | `command =` |
| `package.json` | The text of a script |
| `python` | `subprocess.run([...])` |
| `powershell`, `pwsh` | A line to write in PowerShell, with what carries your command: `quotefor powershell ssh:web1` |
| `ssh:HOST`, `sudo`, `sudo:USER`, `docker:CONTAINER`, `kubectl:POD`, `sh`, `bash` | The command that carries yours |
| `'ssh -p 2222 web1'`, `'docker compose exec web sh -c'` | Any other command that takes the text at its end |

They go from the outside to the inside, and a file can only be the first.

- **Several lines:** a crontab and a Makefile accept only one, so `quotefor` joins them: `;` where a command ends, a space after `then`, `|` or `&&`, and no comments. If a quoted text has several lines, or there is a `<<EOF`, the script goes through `printf`, which is right but hard to read.
- **`sh` or `bash`:** most of these places use `sh`. If the command has something that only bash understands, such as `[[ ]]` or `<( )`, it calls `bash`. Also if `sh` would take it and do another thing without saying it, as with `$UID`, `$(< file)` or, outside a container, `$HOSTNAME`. If you ask for `sh` yourself, it says that the command needs bash. With `ssh`, the shell is the one of the user in that machine, so if it can be `sh` or `dash`, add `bash`: `quotefor ssh:web1 bash`.
- **No shell when it is not needed:** `nginx -g 'daemon off;'` is `CMD ["nginx", "-g", "daemon off;"]`.
- **Variables** such as `$HOME` get their value where the command ends up running, not in your terminal.
- **PowerShell:** `powershell` is the 5.1 that comes with Windows, which loses the double quotes if they have no `\`, and `pwsh` is 7.3 or later, which does not. There `<` does not work, so use `Get-Clipboard | quotefor powershell ssh:web1`.
- **If the command is cut**, with a quote that is not closed or a backslash at the end, it says so, writes nothing and ends with 2. The same with a line that is too long for cron.

## From a file to the terminal

With `--from`, the input is a line of a crontab, a Makefile or a systemd unit, and `quotefor` writes the command that its shell gets, to try it in a terminal. With a place after it, the line goes from one file to the other:

```console
$ cat line
0 3 * * * tar -czf "/backup/$(date +\%F).tgz" /srv

$ quotefor --from crontab < line
tar -czf "/backup/$(date +%F).tgz" /srv

$ quotefor --from crontab systemd < line
ExecStart=sh -c 'tar -czf "/backup/$$(date +%%F).tgz" /srv'
```

It also says why a line does not work, such as a `%` that cuts the command in a crontab, or a `\d` that systemd does not accept. If the line has something that only its file knows, such as `$(CC)` in a Makefile or `%h` in a unit, it says what to replace and ends with 2. The user in the lines of `/etc/crontab` stays as the first word.

## How well it works

Checked in December 2026 with commands that people wrote and that were not used to write the program. The programs that really read each file (GNU make, the cron of Debian 12, the code of systemd, Compose, Kubernetes, Ansible and Terraform, the Groovy of Jenkins and the parser of PowerShell) read the result, and a program in the place of the shell wrote down what it got. None of the commands was run.

| Commands | Result at the first attempt, in each of 19 places |
| --- | --- |
| 11,286 of one line, from [NL2Bash](https://github.com/TellinaTool/nl2bash) | 11,272 arrive the same. The other 14 are cut at the end, and it says so |
| 1,464 scripts of several lines, from the workflows of 34 public repositories | 1,463 arrive the same, and 1 is cut. In a crontab, 104 more are too long, and it says so |

The same 11,286 commands, pasted as they are:

| Pasted in | Do not arrive the same |
| --- | --- |
| Terraform, `command = "..."` | 44 % |
| Jenkinsfile, `sh '...'` | 41 % |
| `ExecStart=sh -c '...'` | 41 % |
| `ssh web1 '...'` in PowerShell | 28 % |
| `ssh web1 '...'` | 24 % |
| Makefile | 21 % |
| crontab | 5 % |
| Ansible, `shell: ...` | 2 % |
| GitHub Actions and GitLab CI | 2 % |

With `--from`, the lines of the first table come back the same, and the ones of the second are read as GNU make, cron and systemd read them, or refused with the reason (the measure cannot compare one of them). For systemd, this is after correcting 1,724 of the 11,286, which at the first attempt were read in another way: it did not know that systemd takes `$HOME/bin` or `${a%.txt}` for a name, and refuses `\;` inside quotes.

The first count gave one command and one script more as changed, but the mistake was in the measure: both already started with `sh -c` or `bash -c`. The first count of Ansible was also wrong, because the measure did not start it well. PowerShell 5.1 is not in these numbers: the tests check it in Windows, with eight commands. For 5 of the commands `quotefor` did not see that they need bash; that is corrected. "The same" means the same text or, where the lines or the quotes had to change, the same syntax tree for [mvdan/sh](https://github.com/mvdan/sh).

## What it does not do

- `cmd` of Windows, and commands written in the language of PowerShell: yours is always for `sh` or `bash`.
- Remote users whose shell is not like `sh`, such as fish.
- The cron of BusyBox, in Alpine: there `%` is a normal character, so paste the command as it is.
- Choose how `echo 'a\nb'` is written: the `sh` of Debian makes a line break of the `\n`, and `bash` does not. With `printf 'a\nb\n'` it is the same everywhere.
- See everything that only bash does. `ls [^a]*`, `~+`, `$SHLVL`, `exit -1` and `printf "%'d"` go to `sh` without a warning, and there they can fail or do another thing. Add `bash` for them: `quotefor crontab bash`.
- Hide secrets: the command is written as it is.

## Development

```bash
cargo test
```

If a command does not arrive the same, open an issue with it, after taking out private names. [CONTRIBUTING.md](CONTRIBUTING.md) says where each thing is, how to add a kind of file and how to repeat the numbers above.

## License

[MIT](LICENSE)
