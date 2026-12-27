package main

import (
	"fmt"
	"regexp"
	"slices"
	"strings"
)

// origin is a file whose lines quotefor can read back.
type origin struct {
	name string
	wrap func(string) string
	read func([]*Written)
}

var origins = []origin{
	{"crontab", func(text string) string { return text }, inBatches(readCrontab)},
	{"makefile", func(text string) string { return "\t" + text }, eachAlone(readMakefile)},
	{"systemd", func(text string) string { return "ExecStart=sh -c '" + text + "'" }, eachOne(execStart)},
}

// The input that cron takes from a line, as quotefor writes it.
var cronInput = regexp.MustCompile(`(?s)^(?:\{ (.*?)\n\}|(.*?)) <<'EOF'\n.*\nEOF$`)

// systemd puts nothing in place of the variables that the unit does not have, and takes away a word that is only one.
var bracedVariable = regexp.MustCompile(`\$\{[A-Za-z_][A-Za-z_0-9]*\}`)
var variableWord = regexp.MustCompile(` \$[A-Za-z_][A-Za-z_0-9]*\b`)

// measureOrigins reads lines of files with quotefor --from, and compares them with what the real reader gives.
func measureOrigins(cases []Case, report *strings.Builder) {
	for _, from := range origins {
		if !isWanted("from-" + from.name) {
			continue
		}
		right, refused := roundTrip(from, cases, report)
		printOrigin(from.name, "quotefor", right, refused, len(cases))
		lines := pastedLines(from, cases)
		right, refused = readLines(from, lines, report)
		printOrigin(from.name, "a person", right, refused, len(lines))
	}
}

func printOrigin(name, writer string, right, refused, all int) {
	fmt.Printf("  from %-10s written by %s  right %5d  refused %4d  of %5d\n", name, writer, right, refused, all)
}

// pastedLines are the ones of someone who does not know the rules of the file.
func pastedLines(from origin, cases []Case) []*Written {
	var lines []*Written
	for _, one := range cases {
		if text := from.wrap(one.Text); !strings.Contains(text, "\n") && len(text) <= longestCronCommand {
			lines = append(lines, &Written{Case: one, Text: text})
		}
	}
	return lines
}

func readLines(from origin, lines []*Written, report *strings.Builder) (int, int) {
	from.read(lines)
	right, refused := 0, 0
	for _, one := range lines {
		found := write([]string{"--from", from.name}, Case{one.Case.Name, one.Text})
		switch {
		case found.Err != nil:
			refused++
			fmt.Fprintf(report, "FROM REFUSED %s %s: %v\n%s\n", from.name, one.Case.Name, found.Err, one.Text)
		case one.Err == nil && isSame(found.Text, one.Arguments):
			right++
		default:
			fmt.Fprintf(report, "FROM WRONG %s %s: %v\n", from.name, one.Case.Name, one.Err)
			fmt.Fprintf(report, "%s\n%s\n%q\n", one.Text, found.Text, one.Arguments)
		}
	}
	return right, refused
}

func roundTrip(from origin, cases []Case, report *strings.Builder) (int, int) {
	written, refused := writeAll([]string{from.name}, cases, report)
	right := 0
	for _, one := range written {
		found := write([]string{"--from", from.name}, Case{one.Case.Name, one.Text})
		if found.Err != nil {
			refused++
			fmt.Fprintf(report, "FROM REFUSED %s %s: %v\n%s\n", from.name, one.Case.Name, found.Err, one.Text)
			continue
		}
		if expected, notWords := words(one.Case.Text); notWords == nil && isSame(found.Text, expected) {
			right++
			continue
		}
		if err := compareText(one.Case.Text, found.Text); err != nil {
			fmt.Fprintf(report, "FROM CHANGED %s %s: %v\n%s\n", from.name, one.Case.Name, err, found.Text)
			continue
		}
		right++
	}
	return right, refused
}

// isSame tells if the command of a terminal is the one that the shell or the system got from the file.
func isSame(command string, arguments []string) bool {
	if parts := cronInput.FindStringSubmatch(command); parts != nil {
		command = parts[1] + parts[2]
	}
	if len(arguments) == 3 && arguments[0] == "sh" && arguments[1] == "-c" {
		if strings.TrimSpace(arguments[2]) == strings.TrimSpace(command) {
			return true
		}
		return bracedVariable.ReplaceAllString(command, "") == arguments[2]
	}
	command = bracedVariable.ReplaceAllString(command, "")
	return hasWords(command, arguments) || hasWords(variableWord.ReplaceAllString(command, ""), arguments)
}

func hasWords(command string, expected []string) bool {
	found, err := words(command)
	return err == nil && slices.Equal(found, expected)
}
