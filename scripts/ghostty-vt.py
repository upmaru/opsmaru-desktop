"""Fetch and build the terminal engine, libghostty-vt, for this computer.

Usage: python3 scripts/ghostty-vt.py fetch
       python3 scripts/ghostty-vt.py build

`fetch` is the only step that uses the network. It keeps three files in
`.engine/downloads`, and it checks the size and SHA-256 of each, also of one
that is already there. `build` checks them again, unpacks them into a new
directory and builds a static library into `.engine/<target>`. Zig gets its
packages from the checked files and an empty cache, so it fetches nothing.

`crates/ghostty-vt/build.rs` accepts the library only if it was made by this
version of this script. Changing a file, an option or anything else here means
building again.
"""
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parent.parent
ENGINE = ROOT / ".engine"
LICENSES = ROOT / "crates" / "ghostty-vt" / "licenses"

VERSION = "1.1.0"
ZIG = "0.17.1"
GHOSTTY_FILES = f"https://release.files.ghostty.org/libghostty-vt/{VERSION}"
ZIG_FILES = f"https://ziglang.org/download/{ZIG}"
# Address, size and SHA-256. The owner approves a change of any of them.
SOURCE = (f"{GHOSTTY_FILES}/libghostty-vt-{VERSION}.tar.gz", 4_648_103,
          "e6bc7f1299b57c74c61fbf8d8a05cc102974d0a848731dae568bb7a362eee570")
PACKAGES = (f"{GHOSTTY_FILES}/libghostty-vt-{VERSION}-deps.tar.gz", 5_865_320,
            "a4165a3ad16193a0740eb77d1b1379d43cfd90f42d42a89bf74ce21794eb5ac8")
# Rust target -> Zig's target and Zig for this computer. The glibc version is
# that of the candidate baseline.
TARGETS = {
    "x86_64-unknown-linux-gnu": (
        "x86_64-linux-gnu.2.39",
        (f"{ZIG_FILES}/zig-x86_64-linux-{ZIG}.tar.xz", 57_411_036,
         "3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a")),
    "aarch64-unknown-linux-gnu": (
        "aarch64-linux-gnu.2.39",
        (f"{ZIG_FILES}/zig-aarch64-linux-{ZIG}.tar.xz", 52_977_364,
         "a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795")),
    "aarch64-apple-darwin": (
        "aarch64-macos",
        (f"{ZIG_FILES}/zig-aarch64-macos-{ZIG}.tar.xz", 54_001_240,
         "75f1bc7a1e9852f17ec9a0c1895f767c4ec56d46bc8a834920eece1d0359dd8d")),
}
# ReleaseSafe ends the app on a fault instead of writing to memory it does not
# own. Images, custom glyphs, saved sessions, search and input encoding are
# left out of the library, and so is debug information, which holds paths of the
# computer that built it.
OPTIONS = ("-Doptimize=ReleaseSafe", "-Dcpu=baseline", "-Dstrip=true",
           "-Dvt-features=-all,+render-state,+selection,+grid-introspection,+formatter")
# The parts that these options link in: Ghostty's own code, then its packages.
HIGHWAY = "N-V-__8AAGmZhABbsPJLfbqrh6JTHsXhY6qCaLAQyx25e0XE"
UUCODE = "uucode-0.2.0-ZZjBPm6FVgBcY-79AHV8ckQj86z0JwOyVyj89VeZrEiv"
PARTS = {"", "pkg/highway", HIGHWAY, "pkg/simdutf", UUCODE}
# License text in this repository -> the unpacked file that it is in. Zig's own
# library is linked in too.
TEXTS = {
    "ghostty.txt": ("source", "LICENSE"),
    "highway-Apache-2.0.txt": ("packages", f"{HIGHWAY}/LICENSE"),
    "highway-BSD-3-Clause.txt": ("packages", f"{HIGHWAY}/LICENSE-BSD3"),
    "simdutf-Apache-2.0.txt": ("source", "pkg/simdutf/vendor/LICENSE-APACHE"),
    "simdutf-MIT.txt": ("source", "pkg/simdutf/vendor/LICENSE-MIT"),
    "uucode.txt": ("packages", f"{UUCODE}/LICENSE.md"),
    "zig.txt": ("zig", "LICENSE"),
}
# uucode's own license text names these two. Its package lacks them, so they
# come from its repository and cannot be compared here.
APART = {"uucode-unicode.txt", "uucode-utf8-decoder.txt"}


def host():
    machine = {"amd64": "x86_64", "arm64": "aarch64"}.get(
        platform.machine().lower(), platform.machine().lower())
    system = {"Linux": "unknown-linux-gnu", "Darwin": "apple-darwin"}.get(platform.system())
    target = f"{machine}-{system}"
    if target not in TARGETS:
        raise SystemExit(f"The terminal engine is not built for {target}")
    return target


def name(file):
    return file[0].rsplit("/", 1)[1]


def check(path, file):
    """The bytes of a fetched file, or nothing at all if they are not the pinned ones."""
    _, size, digest = file
    # One byte more shows that a file is too long.
    with open(path, "rb") as source:
        data = source.read(size + 1)
    if len(data) != size:
        raise SystemExit(f"{path.name} has the wrong size. It was not unpacked.")
    if hashlib.sha256(data).hexdigest() != digest:
        raise SystemExit(f"{path.name} does not match its SHA-256. It was not unpacked.")
    return data


def download(file, directory):
    address, size, _ = file
    path = directory / name(file)
    if path.exists():
        check(path, file)
        print(f"Kept {path.name}")
        return
    directory.mkdir(parents=True, exist_ok=True)
    handle, part = tempfile.mkstemp(dir=directory, prefix=f".{path.name}.")
    part = Path(part)
    try:
        # Ghostty's server refuses the default name of Python's client.
        request = urllib.request.Request(address, headers={"User-Agent": "terminal-engine-build"})
        with os.fdopen(handle, "wb") as out:
            try:
                with urllib.request.urlopen(request, timeout=60) as reply:
                    left = size + 1
                    while left and (block := reply.read(min(left, 1 << 20))):
                        out.write(block)
                        left -= len(block)
            except OSError as error:
                raise SystemExit(f"{path.name} could not be fetched: {error}") from None
        try:
            check(part, file)
        except SystemExit as error:
            raise SystemExit(str(error).replace(part.name, path.name)) from None
        part.replace(path)
    finally:
        part.unlink(missing_ok=True)
    print(f"Fetched {path.name}, {size:,} bytes")


def unpack(path, file, directory):
    """Unpack a checked archive with a single top directory, and return that."""
    import io
    data = check(path, file)
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        members = archive.getmembers()
        tops = set()
        for member in members:
            parts = PurePosixPath(member.name).parts
            if (not parts or member.name.startswith("/") or ".." in parts
                    or not (member.isfile() or member.isdir())):
                raise SystemExit(f"{path.name} contains {member.name!r}. It was not unpacked.")
            tops.add(parts[0])
        if len(tops) != 1:
            raise SystemExit(f"{path.name} has more than one top directory. It was not unpacked.")
        directory.mkdir()
        for member in members:
            # Only the owner may write, and nothing is set-user-ID.
            member.mode = 0o755 if member.isdir() or member.mode & 0o100 else 0o644
            member.uid = member.gid = 0
            member.uname = member.gname = ""
            if hasattr(tarfile, "data_filter"):
                archive.extract(member, directory, filter="data")
            else:
                archive.extract(member, directory)
    return directory / tops.pop()


def recipe():
    return hashlib.sha256(Path(__file__).read_bytes()).hexdigest()


def record(library):
    """What `build.rs` compares: this script and the library it made."""
    digest = hashlib.sha256(library.read_bytes()).hexdigest()
    return f"recipe {recipe()}\nlibrary {digest}\n"


def check_licenses(at, directory=None):
    """The committed texts are those of the unpacked files, and none is missing."""
    directory = directory or LICENSES
    want = {label: (at[part] / path).read_bytes() for label, (part, path) in TEXTS.items()}
    have = {path.name: path.read_bytes() for path in directory.glob("*.txt")}
    wrong = sorted(label for label in want.keys() | (have.keys() - APART)
                   if want.get(label) != have.get(label))
    wrong += sorted(APART - have.keys())
    if wrong:
        raise SystemExit(f"License texts differ from the source: {', '.join(wrong)}")


def check_parts(report):
    """What is linked in, as the library's own build reports it."""
    parts = {part["hash"] for part in json.loads(report.read_text())["packages"]
             if part["linked_paths"]}
    if parts != PARTS:
        raise SystemExit(f"Review the licenses of what is linked: {sorted(parts ^ PARTS)}")


def compile_library(zig, source, packages, target, work):
    cache = work / "cache"
    cache.mkdir()
    # Nothing in the caller's environment may change the build.
    kept = {key: os.environ[key] for key in ("PATH", "HOME", "TMPDIR", "DEVELOPER_DIR")
            if key in os.environ}
    out = work / "out"
    command = [zig / "zig", "build", "install", "lib-vt-packages", "--prefix", out, "--system", packages,
               f"-Dtarget={TARGETS[target][0]}", *OPTIONS]
    subprocess.run([str(part) for part in command], cwd=source, check=True,
                   env={**kept, "ZIG_GLOBAL_CACHE_DIR": str(cache)})
    check_parts(out / "lib-vt-packages.json")
    return out / "lib" / "libghostty-vt.a"


def fetch(target, engine=None):
    for file in (SOURCE, PACKAGES, TARGETS[target][1]):
        download(file, (engine or ENGINE) / "downloads")


def build(target, engine=None):
    engine = engine or ENGINE
    downloads = engine / "downloads"
    files = {"source": SOURCE, "packages": PACKAGES, "zig": TARGETS[target][1]}
    missing = [name(file) for file in files.values() if not (downloads / name(file)).is_file()]
    if missing:
        raise SystemExit(f"Missing {', '.join(missing)}. Run: python3 scripts/ghostty-vt.py fetch")
    work = Path(tempfile.mkdtemp(dir=engine, prefix="work-"))
    try:
        # All three are checked before the first one is unpacked.
        for file in files.values():
            check(downloads / name(file), file)
        at = {label: unpack(downloads / name(file), file, work / label)
              for label, file in files.items()}
        check_licenses(at)
        library = compile_library(at["zig"], at["source"], at["packages"], target, work)
        ready = work / "ready"
        ready.mkdir()
        shutil.copyfile(library, ready / library.name)
        (ready / "record").write_text(record(ready / library.name))
        place = engine / target
        if place.exists():
            shutil.rmtree(place)
        ready.rename(place)
    finally:
        shutil.rmtree(work)
    print(f"Built {place / library.name}")


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in ("fetch", "build"):
        raise SystemExit(__doc__)
    {"fetch": fetch, "build": build}[sys.argv[1]](host())
