//go:build ignore

/* Lets Debian's cron read a crontab of the folder CRON_ROOT without being root. How it reads the lines and what it
 * gives to the shell does not change. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <grp.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static const char *moved(const char *path, char *buffer, size_t size) {
    const char *root = getenv("CRON_ROOT");
    int is_table = strncmp(path, "/etc/cron", 9) == 0;
    int is_state = strncmp(path, "/var/", 5) == 0 || strncmp(path, "/run/", 5) == 0;
    if (root && (is_table || is_state)) {
        snprintf(buffer, size, "%s%s", root, path);
        return buffer;
    }
    return path;
}

#define REAL(name) ((__typeof__(&name))dlsym(RTLD_NEXT, #name))

int open(const char *path, int flags, ...) {
    char buffer[4096];
    va_list rest;
    va_start(rest, flags);
    int mode = va_arg(rest, int);
    va_end(rest);
    return REAL(open)(moved(path, buffer, sizeof buffer), flags, mode);
}

int open64(const char *path, int flags, ...) {
    char buffer[4096];
    va_list rest;
    va_start(rest, flags);
    int mode = va_arg(rest, int);
    va_end(rest);
    return REAL(open64)(moved(path, buffer, sizeof buffer), flags, mode);
}

FILE *fopen(const char *path, const char *mode) {
    char buffer[4096];
    return REAL(fopen)(moved(path, buffer, sizeof buffer), mode);
}

int creat(const char *path, mode_t mode) {
    char buffer[4096];
    return REAL(creat)(moved(path, buffer, sizeof buffer), mode);
}

int access(const char *path, int mode) {
    char buffer[4096];
    return REAL(access)(moved(path, buffer, sizeof buffer), mode);
}

int chdir(const char *path) {
    char buffer[4096];
    return REAL(chdir)(moved(path, buffer, sizeof buffer));
}

static int owned_by_root(int result, struct stat *status) {
    status->st_uid = 0;
    status->st_gid = 0;
    return result;
}

int stat(const char *path, struct stat *status) {
    char buffer[4096];
    return owned_by_root(REAL(stat)(moved(path, buffer, sizeof buffer), status), status);
}

int lstat(const char *path, struct stat *status) {
    char buffer[4096];
    return owned_by_root(REAL(lstat)(moved(path, buffer, sizeof buffer), status), status);
}

int fstat(int file, struct stat *status) { return owned_by_root(REAL(fstat)(file, status), status); }

/* There is no log of the system in a container. */
void __syslog_chk(int priority, int flag, const char *format, ...) {
    va_list values;
    va_start(values, format);
    vfprintf(stderr, format, values);
    va_end(values);
    fputc('\n', stderr);
}

int setuid(uid_t user) { return 0; }
int setgid(gid_t group) { return 0; }
int seteuid(uid_t user) { return 0; }
int setegid(gid_t group) { return 0; }
int initgroups(const char *user, gid_t group) { return 0; }

int pam_start(const char *service, const char *user, const void *talk, void **handle) { *handle = (void *)1; return 0; }
int pam_set_item(void *handle, int type, const void *item) { return 0; }
int pam_acct_mgmt(void *handle, int flags) { return 0; }
int pam_setcred(void *handle, int flags) { return 0; }
int pam_open_session(void *handle, int flags) { return 0; }
int pam_close_session(void *handle, int flags) { return 0; }
int pam_end(void *handle, int status) { return 0; }
char **pam_getenvlist(void *handle) { return calloc(1, sizeof(char *)); }
const char *pam_strerror(void *handle, int status) { return ""; }
