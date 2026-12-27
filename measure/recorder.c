//go:build ignore

/* Takes the place of the shell: it writes down the command that it gets, and does not run it. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int count, char **arguments) {
    const char *folder = getenv("RECORDS");
    const char *name = getenv("CASE");
    char path[4096];
    if (!folder || !name || count != 3 || strcmp(arguments[1], "-c") != 0) {
        return 1;
    }
    snprintf(path, sizeof path, "%s/%s", folder, name);
    FILE *record = fopen(path, "w");
    if (!record) {
        return 1;
    }
    fputs(arguments[2], record);
    return fclose(record);
}
