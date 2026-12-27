package main

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"

	"gopkg.in/yaml.v3"
)

// Case is a command that a person wrote.
type Case struct {
	Name string
	Text string
}

// These could be looked at while programming. The others are the unseen sample.
var seenRepositories = map[string]bool{
	"cli_cli": true, "prometheus_prometheus": true, "grafana_loki": true, "neovim_neovim": true, "astral-sh_ruff": true,
	"vitejs_vite": true, "helm_helm": true, "redis_redis": true, "hashicorp_vault": true, "pypa_pip": true,
}

const seenLines = 10

// GitHub replaces these before the shell sees the script.
var expression = regexp.MustCompile(`\$\{\{.*?\}\}`)

// oneLiners gives the commands of NL2Bash: one line in ten is of the seen sample.
func oneLiners(wantSeen bool) []Case {
	content, err := os.ReadFile("cases/all.cm")
	check(err)
	var cases []Case
	for index, line := range strings.Split(string(content), "\n") {
		text := strings.TrimSpace(line)
		isSeen := (index+1)%seenLines == 0
		if text != "" && isSeen == wantSeen {
			cases = append(cases, Case{fmt.Sprintf("line%d", index+1), text})
		}
	}
	return cases
}

// scripts gives the `run:` of several lines of the workflows, each text once.
func scripts(wantSeen bool) []Case {
	files, err := filepath.Glob("cases/workflows/*/*")
	check(err)
	known := map[string]bool{}
	var cases []Case
	for _, file := range files {
		if seenRepositories[filepath.Base(filepath.Dir(file))] != wantSeen {
			continue
		}
		content, err := os.ReadFile(file)
		check(err)
		var document yaml.Node
		if yaml.Unmarshal(content, &document) != nil {
			continue
		}
		for index, text := range runs(&document) {
			text = strings.TrimRight(expression.ReplaceAllString(text, "EXPRESSION"), "\n")
			if !strings.Contains(text, "\n") || known[text] {
				continue
			}
			known[text] = true
			name := strings.ReplaceAll(strings.TrimPrefix(file, "cases/workflows/"), "/", "_")
			cases = append(cases, Case{fmt.Sprintf("%s_%d", name, index), text})
		}
	}
	return cases
}

// runs finds the steps with a script for sh or bash.
func runs(node *yaml.Node) []string {
	var found []string
	if node.Kind == yaml.MappingNode {
		fields := map[string]string{}
		for index := 0; index+1 < len(node.Content); index += 2 {
			fields[node.Content[index].Value] = node.Content[index+1].Value
		}
		shell := fields["shell"]
		if fields["run"] != "" && (shell == "" || strings.HasPrefix(shell, "bash") || shell == "sh") {
			found = append(found, fields["run"])
		}
	}
	for _, child := range node.Content {
		found = append(found, runs(child)...)
	}
	return found
}
