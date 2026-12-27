package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"

	"github.com/compose-spec/compose-go/v2/loader"
	"github.com/compose-spec/compose-go/v2/types"
	"github.com/hashicorp/hcl/v2"
	"github.com/hashicorp/hcl/v2/hclsyntax"
	"gopkg.in/yaml.v3"
	"quotefor/measure/expansion"
)

// Written is what quotefor wrote for a case, and what the real reader of that file gives to the system.
type Written struct {
	Case      Case
	Text      string
	Arguments []string
	Err       error
}

// eachOne makes a reader of many cases from a reader of one.
func eachOne(read func(string) ([]string, error)) func([]*Written) {
	return func(all []*Written) {
		for _, one := range all {
			one.Arguments, one.Err = read(one.Text)
		}
	}
}

const batchSize = 200

func inBatches(read func([]*Written)) func([]*Written) {
	return func(all []*Written) {
		for start := 0; start < len(all); start += batchSize {
			read(all[start:min(start+batchSize, len(all))])
		}
	}
}

// readRecords takes what the recorder wrote down in place of running it.
func readRecords(folder string, batch []*Written) {
	for _, one := range batch {
		content, err := os.ReadFile(filepath.Join(folder, one.Case.Name))
		if err != nil {
			one.Err = errors.New("its command was not started")
			continue
		}
		one.Arguments = []string{"sh", "-c", string(content)}
	}
}

func absolute(path string) string {
	full, err := filepath.Abs(path)
	check(err)
	return full
}

func readMakefile(batch []*Written) {
	folder, err := os.MkdirTemp("", "make")
	check(err)
	defer os.RemoveAll(folder)
	var makefile strings.Builder
	fmt.Fprintf(&makefile, "SHELL := %s\nexport RECORDS := %s\n", absolute("tools/recorder"), folder)
	targets := []string{"-k", "-s", "-f", filepath.Join(folder, "Makefile")}
	for _, one := range batch {
		fmt.Fprintf(&makefile, "%s: export CASE = %s\n%s:\n%s\n", one.Case.Name, one.Case.Name, one.Case.Name, one.Text)
		targets = append(targets, one.Case.Name)
	}
	check(os.WriteFile(filepath.Join(folder, "Makefile"), []byte(makefile.String()), 0o600))
	// Its exit code does not matter: a command that was not started has no record.
	_ = exec.Command("make", targets...).Run()
	readRecords(folder, batch)
}

func readCrontab(batch []*Written) {
	root, err := os.MkdirTemp("", "cron")
	check(err)
	defer os.RemoveAll(root)
	records := filepath.Join(root, "records")
	for _, folder := range []string{"etc", "var/run", "run", "var/spool/cron/crontabs", "records"} {
		check(os.MkdirAll(filepath.Join(root, folder), 0o755))
	}
	var crontab strings.Builder
	fmt.Fprintf(&crontab, "SHELL=%s\nRECORDS=%s\n", absolute("tools/recorder"), records)
	for _, one := range batch {
		fmt.Fprintf(&crontab, "CASE=%s\n@reboot root %s\n", one.Case.Name, one.Text)
	}
	check(os.WriteFile(filepath.Join(root, "etc/crontab"), []byte(crontab.String()), 0o600))
	cron := exec.Command("tools/root/usr/sbin/cron", "-f")
	libraries := "LD_LIBRARY_PATH=" + absolute("tools/root/usr/lib/aarch64-linux-gnu")
	cron.Env = []string{"LD_PRELOAD=" + absolute("tools/cron_without_root.so"), "CRON_ROOT=" + root, libraries}
	check(cron.Start())
	waitForRecords(records, len(batch))
	check(cron.Process.Kill())
	_ = cron.Wait()
	readRecords(records, batch)
}

// waitForRecords stops when they are all there, or when no new one has come for a while.
func waitForRecords(folder string, wanted int) {
	const patience = 30
	previous, quietChecks := 0, 0
	for quietChecks < patience {
		time.Sleep(100 * time.Millisecond)
		files, err := os.ReadDir(folder)
		check(err)
		if len(files) == wanted {
			time.Sleep(200 * time.Millisecond)
			return
		}
		quietChecks++
		if len(files) != previous {
			previous, quietChecks = len(files), 0
		}
	}
}

func readDockerfile(text string) ([]string, error) {
	var arguments []string
	return arguments, json.Unmarshal([]byte(strings.TrimPrefix(text, "CMD ")), &arguments)
}

func readPackageJSON(text string) ([]string, error) {
	var command string
	err := json.Unmarshal([]byte(text), &command)
	return []string{"sh", "-c", command}, err
}

const pythonReader = `
import ast, json, sys
for text in sys.stdin.read().split("\0"):
    print(json.dumps(ast.literal_eval(ast.parse(text).body[0].value.args[0])))
`

var readerSettings = []string{"PYTHONPATH=tools/wheels", "LC_ALL=C.UTF-8", "DOTNET_SYSTEM_GLOBALIZATION_INVARIANT=1"}

// inOneProcess gives all the texts to a program that writes, for each one, a line with a list of arguments or null.
func inOneProcess(program ...string) func([]*Written) {
	return func(all []*Written) {
		if len(all) == 0 {
			return
		}
		var texts []string
		for _, one := range all {
			texts = append(texts, one.Text)
		}
		reader := exec.Command(program[0], program[1:]...)
		reader.Stdin = strings.NewReader(strings.Join(texts, "\x00"))
		reader.Env = append(os.Environ(), readerSettings...)
		reader.Stderr = os.Stderr
		output, err := reader.Output()
		check(err)
		for index, line := range strings.Split(strings.TrimSpace(string(output)), "\n") {
			one := all[index]
			one.Err = json.Unmarshal([]byte(line), &one.Arguments)
			if one.Err == nil && one.Arguments == nil {
				one.Err = errors.New("it cannot be read")
			}
		}
	}
}

var readPython = inOneProcess("python3", "-I", "-c", pythonReader)
var readAnsible = inOneProcess("python3", "ansible_task.py")
var readJenkinsfile = inOneProcess(
	"tools/jre/bin/java", "-cp", "tools/groovy.jar", "groovy.ui.GroovyMain", "jenkinsfile.groovy")

var parsePowerShell = inOneProcess("tools/powershell/pwsh", "-NoProfile", "-File", "powershell.ps1")

// readPowerShell takes the text that ssh gets. The parser is the same in both versions, but it does not show how the
// PowerShell of Windows calls a program: the tests of the program do, in Windows.
func readPowerShell(all []*Written) {
	parsePowerShell(all)
	for _, one := range all {
		if one.Err != nil {
			continue
		}
		if len(one.Arguments) != 3 || one.Arguments[0] != "ssh" {
			one.Err = errors.New("ssh does not get one text")
			continue
		}
		one.Arguments = []string{"sh", "-c", one.Arguments[2]}
	}
}

func readTerraform(text string) ([]string, error) {
	file, problems := hclsyntax.ParseConfig([]byte(text+"\n"), "main.tf", hcl.InitialPos)
	if problems.HasErrors() {
		return nil, problems
	}
	attributes, problems := file.Body.JustAttributes()
	if problems.HasErrors() {
		return nil, problems
	}
	command, problems := attributes["command"].Expr.Value(nil)
	if problems.HasErrors() {
		return nil, problems
	}
	// A text of several lines always has the end of the last one.
	return []string{"sh", "-c", strings.TrimSuffix(command.AsString(), "\n")}, nil
}

func readCompose(text string) ([]string, error) {
	file := "name: a\nservices:\n  a:\n    image: a\n    " + strings.ReplaceAll(text, "\n", "\n    ") + "\n"
	details := types.ConfigDetails{
		WorkingDir:  "/",
		ConfigFiles: []types.ConfigFile{{Filename: "compose.yaml", Content: []byte(file)}},
		Environment: types.Mapping{},
	}
	project, err := loader.LoadWithContext(context.Background(), details)
	if err != nil {
		return nil, err
	}
	return project.Services["a"].Command, nil
}

// A command that is pasted as it is can end the list before it starts, as `--- a` does.
var errNotOne = errors.New("the list does not have one command")

// GitHub and GitLab read YAML with other libraries, which are not for Go. This one follows the same rules.
func readGitHub(text string) ([]string, error) {
	var steps []struct{ Run string }
	if err := yaml.Unmarshal([]byte(text), &steps); err != nil {
		return nil, err
	}
	if len(steps) != 1 {
		return nil, errNotOne
	}
	return []string{"bash", "-c", steps[0].Run}, nil
}

func readGitLab(text string) ([]string, error) {
	var lines []string
	if err := yaml.Unmarshal([]byte(text), &lines); err != nil {
		return nil, err
	}
	if len(lines) != 1 {
		return nil, errNotOne
	}
	return []string{"sh", "-c", lines[0]}, nil
}

// readKubernetes takes the container to have every variable that it could have, all with the same wrong value.
func readKubernetes(text string) ([]string, error) {
	var container struct{ Command []string }
	if err := yaml.Unmarshal([]byte(text), &container); err != nil {
		return nil, err
	}
	value := func(name string) string {
		if strings.ContainsAny(name, " \t\n$") {
			return "$(" + name + ")"
		}
		return "WRONG"
	}
	var arguments []string
	for _, argument := range container.Command {
		arguments = append(arguments, expansion.Expand(argument, value))
	}
	return arguments, nil
}

// readCarrier takes the command after its known start. A text for a shell comes back as the arguments of one.
func readCarrier(start []string, givesText bool) func(string) ([]string, error) {
	return func(text string) ([]string, error) {
		found, err := words(text)
		if err != nil {
			return nil, err
		}
		if len(found) <= len(start) || strings.Join(found[:len(start)], " ") != strings.Join(start, " ") {
			return nil, errors.New("it does not start as it has to")
		}
		rest := found[len(start):]
		if givesText && len(rest) != 1 {
			return nil, errors.New("the text is not one argument")
		}
		if givesText {
			return []string{"sh", "-c", rest[0]}, nil
		}
		return rest, nil
	}
}

func readThrough(readers ...func(string) ([]string, error)) func(string) ([]string, error) {
	return func(text string) ([]string, error) {
		var arguments []string
		for index, read := range readers {
			var err error
			if arguments, err = read(text); err != nil {
				return nil, err
			}
			if index+1 < len(readers) {
				text = arguments[len(arguments)-1]
			}
		}
		return arguments, nil
	}
}
