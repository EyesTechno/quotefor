// Measures quotefor with commands that people wrote. Each file is read by the program that really reads it, and the
// shell at the end is a program that writes down what it gets. No command is run.
//
//	measure seen|unseen [WHERE...]
package main

import (
	"bytes"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"slices"
	"strings"
	"sync"

	"mvdan.cc/sh/v3/syntax"
)

const program = "../target/release/quotefor"

// The lines of Debian's cron cannot be longer.
const longestCronCommand = 990
const workers = 3

type destination struct {
	steps []string
	read  func([]*Written)
}

var throughSSH = readCarrier([]string{"ssh", "web1"}, true)
var throughDocker = readCarrier([]string{"docker", "exec", "app"}, false)

var destinations = []destination{
	{[]string{"crontab"}, inBatches(readCrontab)},
	{[]string{"makefile"}, inBatches(readMakefile)},
	{[]string{"systemd"}, eachOne(execStart)},
	{[]string{"dockerfile"}, eachOne(readDockerfile)},
	{[]string{"compose"}, eachOne(readCompose)},
	{[]string{"kubernetes"}, eachOne(readKubernetes)},
	{[]string{"github"}, eachOne(readGitHub)},
	{[]string{"gitlab"}, eachOne(readGitLab)},
	{[]string{"jenkinsfile"}, readJenkinsfile},
	{[]string{"ansible"}, readAnsible},
	{[]string{"terraform"}, eachOne(readTerraform)},
	{[]string{"package.json"}, eachOne(readPackageJSON)},
	{[]string{"python"}, readPython},
	{[]string{"pwsh", "ssh:web1"}, readPowerShell},
	{[]string{"ssh:web1"}, eachOne(throughSSH)},
	{[]string{"sudo"}, eachOne(readCarrier([]string{"sudo"}, false))},
	{[]string{"docker:app"}, eachOne(throughDocker)},
	{[]string{"kubectl:pod"}, eachOne(readCarrier([]string{"kubectl", "exec", "pod", "--"}, false))},
	{[]string{"ssh:web1", "docker:app"}, eachOne(readThrough(throughSSH, throughDocker))},
}

func check(err error) {
	if err != nil {
		panic(err)
	}
}

func main() {
	if len(os.Args) < 2 || os.Args[1] != "seen" && os.Args[1] != "unseen" {
		fmt.Fprintln(os.Stderr, "usage: measure seen|unseen [WHERE...]")
		os.Exit(2)
	}
	wantSeen := os.Args[1] == "seen"
	check(os.MkdirAll("results", 0o755))
	measure(os.Args[1]+"-one-liners", oneLiners(wantSeen))
	measure(os.Args[1]+"-scripts", scripts(wantSeen))
}

// isWanted is true for the places in the command line, or for all of them if there are none.
func isWanted(place string) bool {
	return len(os.Args) == 2 || slices.Contains(os.Args[2:], place)
}

func measure(sample string, all []Case) {
	var cases []Case
	for _, one := range all {
		if _, err := parse(one.Text, syntax.LangBash); err == nil {
			cases = append(cases, one)
		}
	}
	fmt.Printf("%s: %d, and %d more that are not complete commands\n", sample, len(cases), len(all)-len(cases))
	var report strings.Builder
	for _, to := range destinations {
		if isWanted(to.steps[0]) {
			measureDestination(to, cases, &report)
		}
	}
	measureOrigins(cases, &report)
	pasted(cases)
	check(os.WriteFile("results/"+sample+".txt", []byte(report.String()), 0o600))
}

func measureDestination(to destination, cases []Case, report *strings.Builder) {
	name := strings.Join(to.steps, " ")
	written, refused := writeAll(to.steps, cases, report)
	to.read(written)
	changed, wrongShell := 0, 0
	for _, one := range written {
		err := one.Err
		if err == nil {
			err = compare(one.Case.Text, one.Arguments)
		}
		if err != nil {
			changed++
			fmt.Fprintf(report, "CHANGED %s %s: %v\n<<<\n%s\n===\n%s\n>>>\n", name, one.Case.Name, err, one.Case.Text, one.Text)
			continue
		}
		if usesWrongShell(one) {
			wrongShell++
			fmt.Fprintf(report, "SHELL %s %s\n<<<\n%s\n>>>\n", name, one.Case.Name, one.Case.Text)
		}
	}
	right := len(written) - changed
	fmt.Printf("  %-20s right %5d  refused %3d  changed %3d  needs bash without saying it %3d\n",
		name, right, refused, changed, wrongShell)
}

func writeAll(steps []string, cases []Case, report *strings.Builder) ([]*Written, int) {
	all := make([]*Written, len(cases))
	var group sync.WaitGroup
	for worker := range workers {
		group.Go(func() {
			for index := worker; index < len(cases); index += workers {
				all[index] = write(steps, cases[index])
			}
		})
	}
	group.Wait()
	var accepted []*Written
	for _, one := range all {
		if one.Err != nil {
			fmt.Fprintf(report, "REFUSED %v %s: %v\n<<<\n%s\n>>>\n", steps, one.Case.Name, one.Err, one.Case.Text)
			continue
		}
		accepted = append(accepted, one)
	}
	return accepted, len(all) - len(accepted)
}

func write(steps []string, one Case) *Written {
	command := exec.Command(program, steps...)
	command.Stdin = strings.NewReader(one.Text)
	var output, message bytes.Buffer
	command.Stdout, command.Stderr = &output, &message
	if command.Run() != nil {
		return &Written{Case: one, Err: errors.New(strings.TrimSpace(message.String()))}
	}
	return &Written{Case: one, Text: strings.TrimSuffix(output.String(), "\n")}
}

// compare fails if the program at the end does not get the command that the person wrote.
func compare(original string, arguments []string) error {
	expected, notWords := words(original)
	if notWords == nil && slices.Equal(expected, arguments) {
		return nil
	}
	if len(arguments) == 3 && isShell(arguments[0]) && arguments[1] == "-c" {
		return compareText(original, arguments[2])
	}
	return fmt.Errorf("other words: %q", arguments)
}

func isShell(name string) bool { return name == "sh" || name == "bash" }

func compareText(original, received string) error {
	err := compareMeaning(original, received)
	if err == nil {
		return nil
	}
	// quotefor can add a shell. It is looked for only now, because the person can have written one too.
	if text, isPrintf := throughPrintf(received); isPrintf {
		return compareMeaning(original, text)
	}
	if found, notWords := words(received); notWords == nil && len(found) == 3 && isShell(found[0]) && found[1] == "-c" {
		return compareText(original, found[2])
	}
	return err
}

func compareMeaning(original, received string) error {
	if received == original {
		return nil
	}
	expected, err := meaning(original)
	check(err)
	actual, err := meaning(received)
	if err != nil {
		return err
	}
	if actual != expected {
		return fmt.Errorf("other meaning: %s", actual)
	}
	return nil
}

// throughPrintf gives the text of sh -c "$(printf '...')", written by the real printf.
func throughPrintf(received string) (string, bool) {
	file, err := parse(received, syntax.LangBash)
	if err != nil || len(file.Stmts) != 1 {
		return "", false
	}
	call, isCall := file.Stmts[0].Cmd.(*syntax.CallExpr)
	if !isCall || len(call.Args) != 3 || len(call.Args[2].Parts) != 1 {
		return "", false
	}
	quotes, isQuoted := call.Args[2].Parts[0].(*syntax.DblQuoted)
	if !isQuoted || len(quotes.Parts) != 1 {
		return "", false
	}
	inside, isCommand := quotes.Parts[0].(*syntax.CmdSubst)
	if !isCommand || len(inside.Stmts) != 1 {
		return "", false
	}
	var printf strings.Builder
	check(syntax.NewPrinter().Print(&printf, inside.Stmts[0]))
	arguments, err := words(printf.String())
	if err != nil || len(arguments) != 2 || arguments[0] != "printf" {
		return "", false
	}
	output, err := exec.Command("/usr/bin/printf", arguments[1]).Output()
	return string(output), err == nil
}

func usesWrongShell(one *Written) bool {
	last := one.Arguments[len(one.Arguments)-1]
	if one.Arguments[0] != "sh" || strings.HasPrefix(last, "bash -c ") {
		return false
	}
	_, err := parse(one.Case.Text, syntax.LangPOSIX)
	return err != nil
}

// pasted counts what happens with the commands as they are, without quotefor.
func pasted(cases []Case) {
	ways := []struct {
		name string
		wrap func(string) string
		read func([]*Written)
	}{
		{"crontab", func(text string) string { return text }, inBatches(readCrontab)},
		{"makefile", func(text string) string { return "\t" + text }, eachAlone(readMakefile)},
		{"systemd", func(text string) string { return "ExecStart=sh -c '" + text + "'" }, eachOne(execStart)},
		{"github", func(text string) string { return "- run: " + text }, eachOne(readGitHub)},
		{"gitlab", func(text string) string { return "- " + text }, eachOne(readGitLab)},
		{"jenkinsfile", func(text string) string { return "sh '" + text + "'" }, readJenkinsfile},
		{"ansible", func(text string) string { return "shell: " + text }, readAnsible},
		{"terraform", func(text string) string { return "command = \"" + text + "\"" }, eachOne(readTerraform)},
		{"pwsh", func(text string) string { return "ssh web1 '" + text + "'" }, readPowerShell},
		{"ssh:web1", func(text string) string { return "ssh web1 '" + text + "'" }, eachOne(throughSSH)},
	}
	for _, way := range ways {
		if !isWanted(way.name) {
			continue
		}
		var all []*Written
		for _, one := range cases {
			if text := way.wrap(one.Text); !strings.Contains(text, "\n") && len(text) <= longestCronCommand {
				all = append(all, &Written{Case: one, Text: text})
			}
		}
		way.read(all)
		wrong := 0
		for _, one := range all {
			if one.Err != nil || compare(one.Case.Text, one.Arguments) != nil {
				wrong++
			}
		}
		fmt.Printf("  pasted in %-10s wrong %5d of %5d\n", way.name, wrong, len(all))
	}
}

// eachAlone gives each case its own file, because one that is wrong can stop the others.
func eachAlone(read func([]*Written)) func([]*Written) {
	return func(all []*Written) {
		for index := range all {
			read(all[index : index+1])
		}
	}
}
