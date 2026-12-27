package main

import (
	"errors"
	"strings"

	"mvdan.cc/sh/v3/syntax"
)

// Marks a character that has quotes and would be special without them, so that '*' and * are not the same.
const quotedMark = "\u0001"
const specialWithoutQuotes = "*?[]{}~!=#"

func parse(text string, language syntax.LangVariant) (*syntax.File, error) {
	return syntax.NewParser(syntax.Variant(language)).Parse(strings.NewReader(text), "")
}

// meaning writes the syntax tree of a command in one way, so that two commands that do the same are the same text
// even if their quotes or their lines are different.
func meaning(text string) (string, error) {
	file, err := parse(text, syntax.LangBash)
	if err != nil {
		return "", err
	}
	syntax.Walk(file, func(node syntax.Node) bool {
		if word, isWord := node.(*syntax.Word); isWord {
			word.Parts = joinedParts(word.Parts)
		}
		return true
	})
	var written strings.Builder
	err = syntax.NewPrinter(syntax.SingleLine(true)).Print(&written, file)
	return written.String(), err
}

// joinedParts makes one literal of the ones that are together, without their quotes.
func joinedParts(parts []syntax.WordPart) []syntax.WordPart {
	var joined []syntax.WordPart
	for _, part := range parts {
		text, isLiteral := literalPart(part)
		if !isLiteral {
			joined = append(joined, part)
			continue
		}
		if last := len(joined) - 1; last >= 0 {
			if previous, isLiteral := joined[last].(*syntax.SglQuoted); isLiteral {
				previous.Value += text
				continue
			}
		}
		joined = append(joined, &syntax.SglQuoted{Value: text})
	}
	return joined
}

func literalPart(part syntax.WordPart) (string, bool) {
	switch part := part.(type) {
	case *syntax.Lit:
		return withoutEscapes(part.Value, func(byte) bool { return true }), true
	case *syntax.SglQuoted:
		if part.Dollar {
			return "", false
		}
		return marked(part.Value), true
	case *syntax.DblQuoted:
		if part.Dollar {
			return "", false
		}
		var text strings.Builder
		for _, inside := range part.Parts {
			literal, isLiteral := inside.(*syntax.Lit)
			if !isLiteral {
				return "", false
			}
			text.WriteString(marked(unescapedInDoubleQuotes(literal.Value)))
		}
		return text.String(), true
	}
	return "", false
}

func unescapedInDoubleQuotes(text string) string {
	isEscaped := func(next byte) bool { return strings.IndexByte("$`\"\\\n", next) >= 0 }
	return strings.ReplaceAll(withoutEscapes(text, isEscaped), quotedMark, "")
}

func withoutEscapes(text string, isEscaped func(byte) bool) string {
	var plain strings.Builder
	for index := 0; index < len(text); index++ {
		if text[index] == '\\' && index+1 < len(text) && isEscaped(text[index+1]) {
			index++
			if text[index] != '\n' {
				plain.WriteString(marked(text[index : index+1]))
			}
			continue
		}
		plain.WriteByte(text[index])
	}
	return plain.String()
}

func marked(text string) string {
	var written strings.Builder
	for _, character := range text {
		if strings.ContainsRune(specialWithoutQuotes, character) {
			written.WriteString(quotedMark)
		}
		written.WriteRune(character)
	}
	return written.String()
}

// canExpand tells if the shell could put the names of files, or several words, in place of a text.
func canExpand(text string) bool {
	for index, character := range text {
		if strings.ContainsRune("*?[{~", character) && !strings.HasSuffix(text[:index], quotedMark) {
			return true
		}
	}
	return false
}

var errNotWords = errors.New("it is not a command with only words")

// words gives the program and its arguments, if no shell is needed to know them.
func words(text string) ([]string, error) {
	file, err := parse(text, syntax.LangBash)
	if err != nil {
		return nil, err
	}
	if len(file.Stmts) != 1 {
		return nil, errNotWords
	}
	statement := file.Stmts[0]
	call, isCall := statement.Cmd.(*syntax.CallExpr)
	if !isCall || len(call.Assigns) > 0 || len(statement.Redirs) > 0 || statement.Background || statement.Negated {
		return nil, errNotWords
	}
	var found []string
	for _, word := range call.Args {
		var text strings.Builder
		for _, part := range word.Parts {
			literal, isLiteral := literalPart(part)
			if !isLiteral || canExpand(literal) {
				return nil, errNotWords
			}
			text.WriteString(literal)
		}
		found = append(found, strings.ReplaceAll(text.String(), quotedMark, ""))
	}
	return found, nil
}
