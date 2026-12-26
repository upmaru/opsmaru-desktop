// Only the test executable includes this harness. Exchange directories so
// that the pinned file keeps its inode, link count and change time.
#include <libproc.h>
#include <spawn.h>
#include <stdio.h>
#include <string.h>

static const char *helper;
static int path_matched;

static int swap_helpers(void) {
    return renamex_np("Helpers", "Substitute", RENAME_SWAP);
}

static int read_then_restore(int pid, void *buffer, uint32_t size) {
    int length = proc_pidpath(pid, buffer, size);
    if (swap_helpers() != 0)
        return 0; // Let the caller kill and reap the suspended child.
    path_matched = length > 0 && strcmp(buffer, helper) == 0;
    return length;
}

// Exchange after validation, restore after Darwin reports the image path.
// Leave the mapped image lookup and the final reopen untouched.
#define posix_spawn(...) (swap_helpers() == 0 ? posix_spawn(__VA_ARGS__) : -1)
#define proc_pidpath read_then_restore
#include "../src/spawn.c"

int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    helper = argv[1];
    int pinned = open(helper, O_RDONLY | O_NOFOLLOW_ANY);
    int sink = open("/dev/null", O_WRONLY);
    struct stat before, after;
    if (pinned < 0 || sink < 3 || fstat(pinned, &before) != 0)
        return 1;
    char *args[] = {argv[1], "capabilities", "--json", NULL};
    char *env[] = {NULL};
    int pid = macus_spawn(helper, pinned, args, env, sink, sink, 0);
    if (pid > 0) {
        // Mirror the runner's success path so a missed swap leaves a marker.
        kill(pid, SIGCONT);
        while (waitpid(pid, NULL, 0) < 0 && errno == EINTR) {}
        return 1;
    }
    if (pid != -2 || !path_matched || waitpid(-1, NULL, WNOHANG) != -1 || errno != ECHILD)
        return 1;
    // A path-only check would accept the restored original.
    return stat(helper, &after) != 0 || before.st_dev != after.st_dev ||
        before.st_ino != after.st_ino || before.st_nlink != after.st_nlink ||
        before.st_ctimespec.tv_sec != after.st_ctimespec.tv_sec ||
        before.st_ctimespec.tv_nsec != after.st_ctimespec.tv_nsec;
}
