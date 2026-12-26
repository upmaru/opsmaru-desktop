// Darwin has no public fexecve. Start the image suspended, compare the actual
// executable mapping with the pinned descriptor, and only then let it run.
#include <errno.h>
#include <fcntl.h>
#include <libproc.h>
#include <mach/vm_prot.h>
#include <signal.h>
#include <spawn.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

static int matches_image(pid_t pid, const char *path, const struct stat *pinned) {
    char image[PROC_PIDPATHINFO_MAXSIZE];
    struct proc_regionwithpathinfo region;
    struct stat current;
    if (proc_pidpath(pid, image, sizeof image) <= 0 || strcmp(path, image) != 0)
        return 0;
    // Native Apple Silicon Mach-O binaries map the executable's text first.
    if (proc_pidinfo(pid, PROC_PIDREGIONPATHINFO, 0, &region, sizeof region) != sizeof region ||
        !(region.prp_prinfo.pri_protection & VM_PROT_EXECUTE))
        return 0;
    const struct vinfo_stat *mapped = &region.prp_vip.vip_vi.vi_stat;
    if (mapped->vst_dev != (uint32_t)pinned->st_dev || mapped->vst_ino != pinned->st_ino)
        return 0;
    int fd = open(path, O_RDONLY | O_NOFOLLOW_ANY | O_CLOEXEC | O_NONBLOCK);
    if (fd < 0)
        return 0;
    int valid = fstat(fd, &current) == 0 && current.st_dev == pinned->st_dev &&
        current.st_ino == pinned->st_ino && current.st_nlink == 1 &&
        current.st_ctimespec.tv_sec == pinned->st_ctimespec.tv_sec &&
        current.st_ctimespec.tv_nsec == pinned->st_ctimespec.tv_nsec;
    close(fd);
    return valid;
}

// Return a suspended child pid, -1 on spawn failure, or -2 on identity refusal.
// Rust keeps the verified file and both outputs open through this call. A
// detached child leads a session of its own, so it outlives the app.
int macus_spawn(const char *path, int file, char *const argv[], char *const env[],
                int out, int err, int detached) {
    struct stat pinned;
    if (fstat(file, &pinned) != 0 || !S_ISREG(pinned.st_mode) || pinned.st_nlink != 1 ||
        !(pinned.st_mode & 0111) || (pinned.st_mode & (S_ISUID | S_ISGID | 0022)) ||
        (pinned.st_uid != geteuid() && pinned.st_uid != 0))
        return -2;

    posix_spawnattr_t attr;
    posix_spawn_file_actions_t actions;
    if (posix_spawnattr_init(&attr) != 0)
        return -1;
    if (posix_spawn_file_actions_init(&actions) != 0) {
        posix_spawnattr_destroy(&attr);
        return -1;
    }
    pid_t pid;
    sigset_t mask, defaults;
    sigemptyset(&mask);
    sigemptyset(&defaults);
    sigaddset(&defaults, SIGTERM);
    sigaddset(&defaults, SIGINT);
    short flags = POSIX_SPAWN_START_SUSPENDED | POSIX_SPAWN_CLOEXEC_DEFAULT |
        POSIX_SPAWN_SETSIGMASK | POSIX_SPAWN_SETSIGDEF;
    if (detached) {
        flags |= POSIX_SPAWN_SETSID;
        sigaddset(&defaults, SIGHUP);
        sigaddset(&defaults, SIGPIPE);
    }
    int failed = out < 3 || err < 3 ||
        posix_spawnattr_setflags(&attr, flags) ||
        posix_spawnattr_setsigmask(&attr, &mask) ||
        posix_spawnattr_setsigdefault(&attr, &defaults) ||
        posix_spawn_file_actions_addopen(&actions, STDIN_FILENO, "/dev/null", O_RDONLY, 0) ||
        posix_spawn_file_actions_adddup2(&actions, out, STDOUT_FILENO) ||
        posix_spawn_file_actions_adddup2(&actions, err, STDERR_FILENO) ||
        posix_spawn(&pid, path, &actions, &attr, argv, env);
    posix_spawn_file_actions_destroy(&actions);
    posix_spawnattr_destroy(&attr);
    if (failed)
        return -1;
    if (matches_image(pid, path, &pinned))
        return pid;
    kill(pid, SIGKILL);
    while (waitpid(pid, NULL, 0) < 0 && errno == EINTR) {}
    return -2;
}
