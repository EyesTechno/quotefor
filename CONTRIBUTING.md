# Contributing

## A command that does not arrive the same

Open an issue with the command, the steps that you gave to `quotefor`, what it wrote and what the command received. Take out private names first, but keep the quotes, the dollars and the backslashes as they were.

## Run the checks

You need [Rust](https://rustup.rs) 1.80 or later. There are no dependencies.

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets -- --deny warnings
```

GitHub runs the same, on Linux, macOS and Windows. On Linux and macOS, some tests give the result to the real `sh` and `make`.

## Where each thing is

| Path | What it does |
| --- | --- |
| `src/shell/` | Reads a command, and never runs it |
| `src/place/` | The rules to write a command in each kind of file |
| `src/origin/` | The rules to read it from one |
| `src/carrier.rs` | The commands that carry another one, such as `ssh` |
| `src/route.rs` | Joins the steps that the person asked for |
| `measure/` | Repeats the numbers of the README |

## Add a kind of file

1. Find in the documentation, or in the code of the program that reads the file, what it does with quotes, dollars, percent signs, backslashes and line breaks, and which shell it uses. Put the link in the pull request.
2. Add it to `Place` in `src/place/mod.rs`: its name, and how to write it. If its rules need more than a line or two, give them their own file, as in `src/place/jenkinsfile.rs`.
3. Add tests with the hard characters, and the file to the README.
4. If the program that reads it can run in a container, add it to `measure/`. It is the only proof that a command arrives the same.

If a command cannot be written in a file, the program has to say why. It must not write one that does something else.

## Measure

`measure/` needs a container for arm64 Linux with Rust and GCC. `collect.sh` downloads the commands and the programs that read them, and is the only part that needs the network. `build.sh` builds, and `tools/measure unseen` counts.
