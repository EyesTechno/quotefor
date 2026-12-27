package main

/*
#cgo LDFLAGS: -L${SRCDIR}/tools/root/usr/lib/aarch64-linux-gnu/systemd -l:libsystemd-shared-252.so
#include <stdlib.h>
#include <stddef.h>

// From extract-word.h and specifier.h of systemd 252.
enum { EXTRACT_CUNESCAPE = 1 << 1, EXTRACT_UNQUOTE = 1 << 5 };
typedef struct Specifier { char specifier; void *lookup; const void *data; } Specifier;
int extract_first_word(const char **text, char **word, const char *separators, int flags);
int specifier_printf(const char *text, size_t max, const Specifier table[], const char *root, const void *data,
    char **result);
char **replace_env_argv(char **arguments, char **environment);

static int next_word(const char **text, char **word) {
    return extract_first_word(text, word, NULL, EXTRACT_UNQUOTE | EXTRACT_CUNESCAPE);
}

static char *without_specifiers(const char *text) {
    static const Specifier none[] = {{0}};
    char *result = NULL;
    return specifier_printf(text, 1 << 20, none, NULL, NULL, &result) < 0 ? NULL : result;
}
*/
import "C"

import (
	"errors"
	"strings"
	"unsafe"
)

// execStart reads the line as systemd does: it splits it, and then replaces the specifiers and the variables.
func execStart(line string) ([]string, error) {
	value, isExec := strings.CutPrefix(line, "ExecStart=")
	if !isExec || strings.Contains(value, "\n") {
		return nil, errors.New("it is not one ExecStart line")
	}
	text := C.CString(value)
	defer C.free(unsafe.Pointer(text))
	rest := text
	var arguments []*C.char
	for {
		var word *C.char
		result := C.next_word(&rest, &word)
		if result < 0 {
			return nil, errors.New("systemd cannot split it")
		}
		if result == 0 {
			break
		}
		plain := C.without_specifiers(word)
		if plain == nil {
			return nil, errors.New("systemd does not accept a specifier")
		}
		arguments = append(arguments, plain)
	}
	arguments = append(arguments, nil)
	environment := []*C.char{nil}
	replaced := C.replace_env_argv(&arguments[0], &environment[0])
	if replaced == nil {
		return nil, errors.New("systemd cannot replace the variables")
	}
	var found []string
	for _, argument := range unsafe.Slice(replaced, len(arguments)) {
		if argument == nil {
			break
		}
		found = append(found, C.GoString(argument))
	}
	return found, nil
}
