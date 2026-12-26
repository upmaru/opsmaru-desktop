// Native test double. Read the script from the private fixture directory.
// This file is compiled only by the macOS tests.
#include <assert.h>
#include <fcntl.h>
#include <libgen.h>
#include <libproc.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

extern char **environ;

static void append(FILE *out, const char *name) {
    FILE *in = fopen(name, "r");
    if (!in) return;
    int c;
    while ((c = getc(in)) != EOF) putc(c, out);
    fclose(in);
    fflush(out);
}

static void wait_for(const char *name) {
    for (int i = 0; i < 200 && access(name, F_OK); ++i) usleep(50000);
}

// Setup as Macus runs it: a header with this process, what "events" has, and
// after "release" appears what "result" has.
static int setup(const char *path) {
    int only_log = fcntl(1, F_GETFL) == fcntl(2, F_GETFL) && fcntl(3, F_GETFL) == -1;
    FILE *seen = fopen("seen", "w");
    fprintf(seen, "leader %d\nhangup %d\npipe %d\nonly log %d\n", getsid(0) == getpid(),
            signal(SIGHUP, SIG_DFL) == SIG_DFL, signal(SIGPIPE, SIG_DFL) == SIG_DFL,
            only_log);
    for (char **entry = environ; *entry; ++entry) fprintf(seen, "%s\n", *entry);
    fclose(seen);
    unlink(path);
    int fd = open(path, O_WRONLY | O_CREAT | O_EXCL, 0600);
    assert(fd >= 0);
    FILE *progress = fdopen(fd, "w");
    struct proc_bsdinfo info;
    assert(proc_pidinfo(getpid(), PROC_PIDTBSDINFO, 0, &info, sizeof info) == sizeof info);
    time_t started = info.pbi_start_tvsec;
    char time[32];
    strftime(time, sizeof time, "%Y-%m-%dT%H:%M:%SZ", gmtime(&started));
    fprintf(progress, "{\"setup\":1,\"run_id\":\"00000000-0000-4000-8000-%012d\",\"pid\":%d,"
            "\"started_at\":\"%s\"}\n", getpid(), getpid(), time);
    fflush(progress);
    append(progress, "events");
    puts("out");
    fputs("err\n", stderr);
    wait_for("release");
    append(progress, "result");
    return 0;
}

int main(int argc, char **argv) {
    assert(chdir(dirname(argv[0])) == 0);
    assert(getchar() == EOF);
    FILE *record = fopen("calls", "a");
    assert(record);
    for (int i = 1; i < argc; ++i)
        fprintf(record, "%s%s", i > 1 ? " " : "", argv[i]);
    fprintf(record, "\n");
    fclose(record);
    FILE *mode = fopen("mode", "r");
    if (!mode) return 1;
    char action[32];
    assert(fscanf(mode, "%31s", action) == 1);
    fclose(mode);
    if (!strcmp(action, "signal")) raise(SIGKILL);
    if (!strcmp(action, "stall")) {
        signal(SIGTERM, SIG_IGN);
        FILE *pid = fopen("pid", "w");
        fprintf(pid, "%d", getpid());
        fclose(pid);
        fputs("partial", stderr);
        usleep(30000);
        fputs(" progress\n", stderr);
        sleep(30);
    }
    if (!strcmp(action, "setup")) return setup(argv[argc - 1]);
    if (!strcmp(action, "silent")) {
        wait_for("release");
        return 0;
    }
    // Like a change that must not stop halfway: "finished" shows that it did not.
    if (!strcmp(action, "change")) {
        FILE *begun = fopen("begun", "w");
        fclose(begun);
        wait_for("release");
        FILE *done = fopen("finished", "w");
        fclose(done);
    }
    if (!strcmp(action, "refuse")) {
        append(stderr, "response");
        return 1;
    }
    if (!strcmp(action, "inherit")) {
        pid_t child = fork();
        assert(child >= 0);
        if (child == 0) {
            for (int i = 0; i < 120 && access("release", F_OK); ++i)
                usleep(100000);
            FILE *done = fopen("survived", "w");
            if (done) fclose(done);
            _exit(0);
        }
    }
    if (!strcmp(action, "full")) {
        for (int i = 0; i < 1024; i++) {
            printf("%1024s", "");
            fprintf(stderr, "%1023s\n", "progress");
        }
        return 0;
    }
    if (!strcmp(action, "stdout") || !strcmp(action, "stderr")) {
        fprintf(!strcmp(action, "stdout") ? stdout : stderr, "%1048577s", "");
        return 0;
    }
    FILE *reply = fopen("response", "r");
    assert(reply);
    int c;
    while ((c = getc(reply)) != EOF) putchar(c);
    fclose(reply);
    return 0;
}
