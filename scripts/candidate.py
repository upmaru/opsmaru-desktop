"""Build or check a single native desktop executable. No product state is involved."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile

APP = "opsmaru-desktop"
MAC = "aarch64-apple-darwin"
LINUX = "x86_64-unknown-linux-gnu"
LINUX_ARM = "aarch64-unknown-linux-gnu"
# All that differs between the Linux targets: the ELF machine and the dynamic loader.
ELF = {LINUX: (b"\x3e\x00", "/lib64/ld-linux-x86-64.so.2"),
       LINUX_ARM: (b"\xb7\x00", "/lib/ld-linux-aarch64.so.1")}
BASELINES = {MAC: "macOS 26.0", **dict.fromkeys(ELF, "Ubuntu 24.04 / glibc 2.39, Wayland, Vulkan")}
# These are gateway payload versions, independent of the internal observation schema.
PROTOCOLS = {MAC: {"macus-live": {"min": 1, "max": 1}},
             **dict.fromkeys(ELF, {"omacus-owner": {"min": 1, "max": 1}})}
# Loaded at runtime by wayland-sys and ash, absent from the ELF NEEDED table.
LINUX_LOADERS = {"libwayland-client.so.0", "libvulkan.so.1"}
# The icons the production views name. test_candidate.py keeps the two the same.
ICONS = ("activity", "bot", "box", "boxes", "check", "chevron-left", "chevron-right",
         "chevrons-up-down", "circle", "circle-check", "circle-dashed", "circle-x", "clock-alert",
         "close", "copy", "eye", "eye-off", "fingerprint-pattern", "folder", "folder-git-2", "globe", "hand",
         "hard-drive", "info", "laptop", "layout-grid", "list", "loader", "lock", "memory-stick", "minus", "monitor",
         "network", "plus", "refresh-cw", "rotate-ccw-clock", "search", "settings", "shield-check", "terminal",
         "triangle-alert", "users-round")
FONTS = ("HostGrotesk-Regular", "HostGrotesk-Medium", "HostGrotesk-SemiBold",
         "JetBrainsMono-Regular")
# Drawn by artwork.py, each in both themes but for the orb.
PICTURES = ("orb", *(f"{sheet}-{theme}" for sheet in ("parts", "past", "ring", "setup")
                     for theme in ("dark", "light")))
RESOURCES = [*(f"icons/{name}.svg" for name in ICONS),
             *(f"fonts/{name}.ttf" for name in FONTS), "upmaru.json", "mark.svg",
             *(f"pictures/{name}.png" for name in PICTURES)]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def archive(binary):
    # One canonical member. No directory traversal or collection of adjacent files.
    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w", format=tarfile.USTAR_FORMAT) as package:
        entry = tarfile.TarInfo(APP)
        entry.size = len(binary)
        entry.mode = 0o755
        package.addfile(entry, io.BytesIO(binary))
    return output.getvalue()


def check_binary(binary, target, resources):
    if target == MAC:
        # Little-endian Mach-O 64, CPU_TYPE_ARM64, MH_EXECUTE.
        native = (binary[:8] == bytes.fromhex("cffaedfe 0c000001")
                  and binary[12:16] == bytes.fromhex("02000000"))
    else:
        # ELF64 little-endian executable or PIE for this machine.
        native = (binary[:7] == b"\x7fELF\x02\x01\x01"
                  and binary[16:18] in (b"\x02\x00", b"\x03\x00")
                  and binary[18:20] == ELF[target][0])
    require(native, "wrong executable architecture or format")
    for marker in (b"/sample-instances/", b"Cedar Lab 07", b"SAMPLE DATA",
                   b"Component gallery", b"com.upmaru.opsmaru.design-review"):
        require(marker not in binary, "design review data in production")
    require(isinstance(resources, dict), "missing resource inventory")
    differs = sorted(set(resources) ^ set(RESOURCES))
    require(not differs, f"unexpected resource inventory: {', '.join(differs)}")
    for name, item in resources.items():
        offset, size = item["offset"], item["size"]
        require(type(offset) is int and type(size) is int and 0 <= offset < offset + size <= len(binary)
                and name.encode() in binary
                and sha(binary[offset:offset + size]) == item["sha256"],
                f"missing or damaged resource: {name}")


def verify(package, manifest, pin):
    """Check both raw downloads against product-owned pins before interpreting either."""
    require(sha(package) == pin["sha256"], "archive digest mismatch")
    require(sha(manifest) == pin["manifest_sha256"], "manifest digest mismatch")
    data = json.loads(manifest)
    require(type(data["schema"]) is int and data["schema"] == 1, "unknown manifest schema")
    for key in ("target", "revision", "version", "sha256"):
        require(data[key] == pin[key], f"{key} mismatch")
    require(re.fullmatch("[0-9a-f]{40}", data["revision"]), "expected full Git revision")
    require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", data["version"]), "invalid version")
    target = data["target"]
    require(target in BASELINES and data["minimum_platform"] == BASELINES[target],
            "unexpected platform baseline")
    libs = data["libraries"]
    require(isinstance(libs, list) and libs and all(isinstance(lib, str) and lib for lib in libs),
            "missing runtime libraries")
    require(json.dumps(data["protocols"], sort_keys=True) == json.dumps(PROTOCOLS[target], sort_keys=True),
            "unexpected protocol range")
    if target in ELF:
        require(LINUX_LOADERS.issubset(libs), "missing runtime loaders")
        require(pin["protocol"] == "omacus-owner-v1", "incompatible Omacus protocol")
    else:
        require(pin["protocol"] == "macus-live-v1", "incompatible Macus protocol")

    # Read only the pinned size at the first USTAR data block. Byte equality with
    # a fresh canonical archive rejects links, extra members and alternate paths.
    size = data["executable_size"]
    require(type(size) is int and 0 < size <= len(package) - 512, "invalid executable size")
    binary = package[512:512 + size]
    require(package == archive(binary), "unexpected archive inventory or mode")
    check_binary(binary, target, data["resources"])
    return binary


def command(*args):
    return subprocess.check_output(args, text=True).strip()


def libraries(path, target):
    if target == MAC:
        require(re.search(r"minos 26\.0\b", command("otool", "-l", path)),
                "expected macOS deployment target 26.0")
        names = [line.split()[0] for line in command("otool", "-L", path).splitlines()[1:]]
        require(all(lib.startswith(("/usr/lib/", "/System/Library/")) for lib in names),
                "non-system macOS dependency")
    else:
        names = re.findall(r"\(NEEDED\).*?\[(.+?)\]", command("readelf", "-d", path))
        versions = re.findall(r"GLIBC_(\d+)\.(\d+)", command("readelf", "-V", path))
        require(versions and max((int(a), int(b)) for a, b in versions) <= (2, 39),
                "unsupported glibc requirement")
        require(f"program interpreter: {ELF[target][1]}]" in command("readelf", "-l", path),
                "unexpected dynamic loader")
    require(names, "cannot determine linked libraries")
    return sorted(set(names) | LINUX_LOADERS if target in ELF else set(names))


def clean_revision():
    require(not command("git", "status", "--porcelain", "--untracked-files=all"),
            "build candidates from a clean checkout")
    return command("git", "rev-parse", "HEAD")


def design_files(kit, assets):
    """Read each listed file from its source and check it against its committed record."""
    def record(path):
        return json.loads((assets / path).read_bytes())
    recorded = {**record("icons.json")["icons"], **record("design.json")["files"],
                **record("pictures/pictures.json")["files"],
                **{f"fonts/{name}": entry for name, entry in record("fonts/fonts.json").items()}}
    files = {}
    for name in RESOURCES:
        files[name] = ((kit if name.startswith("icons/") else assets) / name).read_bytes()
        # Kit's default icons have no record here. Cargo.lock pins their crate.
        require(name not in recorded or sha(files[name]) == recorded[name]["sha256"],
                f"{name} differs from its record")
    return files


def build(target, output):
    revision = clean_revision()
    require(f"host: {target}" in command("rustc", "-vV").splitlines(), "use a native builder")
    if target == MAC:
        os.environ["MACOSX_DEPLOYMENT_TARGET"] = "26.0"
    os.environ["LC_ALL"] = "C"
    cargo = command("cargo", "build", "--locked", "--release", "-p", APP,
                    "--message-format=json-render-diagnostics")
    artifacts = [json.loads(line) for line in cargo.splitlines()]
    path, = [Path(a["executable"]) for a in artifacts
             if a.get("executable") and a["target"]["name"] == APP]
    metadata = json.loads(command("cargo", "metadata", "--locked", "--format-version", "1",
                                  "--filter-platform", target))
    packages = {p["name"]: p for p in metadata["packages"]}
    version = packages[APP]["version"]
    kit, assets = (Path(packages[name]["manifest_path"]).parent / "assets"
                   for name in ("gpui-kit-assets", "workspace-ui"))
    binary = path.read_bytes()
    resources = {name: {"offset": binary.find(content), "size": len(content), "sha256": sha(content)}
                 for name, content in design_files(kit, assets).items()}
    check_binary(binary, target, resources)
    package = archive(binary)
    info = {
        "schema": 1, "version": version, "revision": revision, "target": target,
        "minimum_platform": BASELINES[target], "libraries": libraries(path, target),
        "protocols": PROTOCOLS[target], "resources": resources,
        "executable_size": len(binary), "sha256": sha(package),
    }
    manifest = (json.dumps(info, sort_keys=True, indent=2) + "\n").encode()
    require(clean_revision() == revision, "checkout changed during build")
    print("Executable size:", len(binary), "bytes")
    output = output / revision
    output.mkdir(parents=True, exist_ok=True)
    stem = f"{APP}-{version}-{target}"
    for suffix, content in ((".tar", package), (".json", manifest)):
        dest = output / (stem + suffix)
        dest.write_bytes(content)
        print(sha(content), dest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    create = commands.add_parser("build")
    create.add_argument("target", choices=BASELINES)
    create.add_argument("--output", type=Path, default=Path("dist"))
    check = commands.add_parser("verify")
    check.add_argument("archive", type=Path)
    check.add_argument("manifest", type=Path)
    check.add_argument("--pin", required=True, type=Path)
    check.add_argument("--stage", type=Path, help="new staging directory")
    args = parser.parse_args()
    try:
        if args.action == "build":
            build(args.target, args.output)
        else:
            binary = verify(args.archive.read_bytes(), args.manifest.read_bytes(),
                            json.loads(args.pin.read_bytes()))
            if args.stage:
                args.stage.mkdir()
                dest = args.stage / APP
                with dest.open("xb") as executable:
                    executable.write(binary)
                dest.chmod(0o755)
            print("Desktop candidate verified")
    except (OSError, ValueError, TypeError, KeyError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
