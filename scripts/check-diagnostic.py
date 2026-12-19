"""Exercise the production Mac diagnostic in a synthetic Apple Silicon bundle."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

# Record actual image identity independently of argv[0]. All fixture IO is
# relative to the test directory, without environment switches in production.
RECORDER = r"""
#include <mach-o/dyld.h>
#include <pwd.h>
#include <stdio.h>
#include <unistd.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    char image[4096];
    uint32_t n = sizeof image;
    FILE *log = fopen("calls", "a");
    if (!log || _NSGetExecutablePath(image, &n)) return 3;
    fprintf(log, "%s\n", image);
    fclose(log);
    struct passwd *account = getpwuid(geteuid());
    if (argc != 3 || strcmp(argv[0], image) || strcmp(argv[1], "capabilities") ||
        strcmp(argv[2], "--json") || getchar() != EOF ||
        getenv("MACUS_STATE_DIR") || getenv("TIM_STATE_DIR") ||
        getenv("MACUS_FIXTURE") || getenv("TOKEN") || getenv("DYLD_FRAMEWORK_PATH") ||
        !account || !getenv("HOME") || strcmp(getenv("HOME"), account->pw_dir)) return 4;
    FILE *reply = fopen("reply", "r");
    if (!reply) return 5;
    int c;
    while ((c = fgetc(reply)) != EOF) putchar(c);
    return 0;
}
"""

flag = "--check-macus-helper"
binary = Path(sys.argv[1])
if flag.encode() not in binary.read_bytes():
    raise SystemExit("Refusing to run a binary without the diagnostic marker")
fixture = Path("crates/macus-helper/tests/fixtures/capabilities.json").read_bytes()

with tempfile.TemporaryDirectory() as directory:
    root = Path(directory).resolve()
    contents = root / "Macus Test.app/Contents"
    desktop = contents / "MacOS/Macus"
    helper = contents / "Helpers/macus"
    other = root / "Second.app/Contents/Helpers/macus"
    for path in (desktop, helper, other):
        path.parent.mkdir(parents=True)
    shutil.copy(binary, desktop)
    subprocess.run(["/usr/bin/cc", "-x", "c", "-", "-o", other],
                   input=RECORDER, text=True, check=True)
    other.chmod(0o755)
    env = dict(PATH=str(other.parent), HOME=str(root), MACUS_STATE_DIR="canary",
               TIM_STATE_DIR="canary", MACUS_FIXTURE="canary", TOKEN="canary",
               DYLD_FRAMEWORK_PATH=str(root))

    def check(status, code, *args, reply=None):
        calls = root / "calls"
        calls.write_bytes(b"")
        (root / "reply").write_bytes(reply or b"canary")
        result = subprocess.run([desktop, *args], cwd=root, env=env, input=b"canary",
                                capture_output=True, timeout=20)
        expected = f'{{"status":"{status}"}}\n'.encode()
        if (result.returncode, result.stdout, result.stderr) != (code, expected, b""):
            raise SystemExit(f"Unexpected diagnostic response for {status} (exit {result.returncode})")
        if calls.read_text().splitlines() != ([] if reply is None else [str(helper)]):
            raise SystemExit(f"Unexpected helper invocation for {status}")

    check("refused", 1, flag)
    helper.symlink_to(other)
    check("refused", 1, flag)
    helper.unlink()
    shutil.copy(other, helper)
    check("invalid_request", 2, flag, "--json")
    check("invalid_request", 2, "start", flag)
    check("invalid_request", 2, flag + "=start")
    check("incompatible", 1, flag, reply=b'{"token":"canary"}')
    unsupported = dict(json.loads(fixture), supported=False)
    check("unsupported_host", 1, flag, reply=json.dumps(unsupported).encode())
    check("compatible", 0, flag, reply=fixture)
