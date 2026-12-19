// Native test double. Read the script from the private fixture directory.
// This file is compiled only by the macOS tests.
#include <assert.h>
#include <libgen.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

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
