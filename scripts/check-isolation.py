"""Check the application boundary on the two native, non-test debug builds."""
import json
from pathlib import Path
import re
import subprocess
import sys

workspace = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--locked", "--no-deps"
]))
# Live adapters must be separate crates on the production side only.
allowed = {
    "observation": set(),
    # The terminal draws and takes keys. It opens no connection.
    "terminal": {"alacritty_terminal", "async-channel", "gpui-kit", "memchr", "unicode-width"},
    # The binding of the next engine. It only links a library that was built before.
    "ghostty-vt": {"sha2"},
    "workspace-ui": {"gpui-kit", "jiff", "observation"},
    "design-review": {"gpui-kit", "observation", "terminal", "workspace-ui"},
}
for package in workspace["packages"]:
    name = package["name"]
    if name in allowed:
        deps = {d["name"] for d in package["dependencies"] if d["kind"] != "dev"}
        if name == "workspace-ui":
            # Only the Mac sidebar reads AppKit accessibility preferences.
            appkit = [d for d in package["dependencies"] if d["name"] == "objc2-app-kit"]
            if (len(appkit) != 1 or appkit[0]["target"] != 'cfg(target_os = "macos")'
                    or appkit[0]["uses_default_features"]
                    or set(appkit[0]["features"]) != {"NSWorkspace", "NSAccessibility"}):
                raise SystemExit("Unexpected AppKit dependency for workspace-ui")
            deps.remove("objc2-app-kit")
        if deps != allowed.pop(name):
            raise SystemExit(f"Review dependency boundary changed for {name}: {deps}")
if allowed:
    raise SystemExit(f"Missing review packages: {sorted(allowed)}")

# Inspect normal features per binary. Workspace feature unification during tests
# can otherwise hide a missing resource or an unwanted platform dependency.
for binary in ("opsmaru-desktop", "design-review"):
    features = subprocess.check_output([
        "cargo", "tree", "--locked", "-p", binary, "-e", "normal,build,features",
        "--prefix", "none", "-i", "gpui-kit",
    ], text=True).splitlines()
    enabled = {line.split('"')[1] for line in features if line.startswith('gpui-kit feature "')}
    if not {"assets", "component", "gpui-pre"} <= enabled or enabled & {"default", "x11"}:
        raise SystemExit(f"Unexpected GPUI Kit features for {binary}: {sorted(enabled)}")

tree = subprocess.check_output([
    "cargo", "tree", "--locked", "-p", "opsmaru-desktop", "--edges", "normal,build",
    "--prefix", "none",
], text=True)
if any(line.startswith("design-review ") for line in tree.splitlines()):
    raise SystemExit("Production depends on design review")

linked = {line.split()[0] for line in tree.splitlines() if line.strip()}
if "ghostty-vt" in linked:
    raise SystemExit("Production links the next terminal engine")

# Libraries can log what they receive, and process details must reach no log.
# Without a logger nothing is written, so production must not install one.
loggers = {"env_logger", "fern", "flexi_logger", "log4rs", "oslog", "pretty_env_logger",
           "simple_logger", "simplelog", "stderrlog", "tracing-log", "tracing-subscriber"}
if linked & loggers:
    raise SystemExit(f"Production depends on a logger: {sorted(linked & loggers)}")
for source in Path(workspace["workspace_root"]).glob("crates/*/src/**/*.rs"):
    text = source.read_text()
    if any(call in text for call in ("set_logger", "set_boxed_logger", "set_global_default")):
        raise SystemExit(f"A logger is installed in {source}")

# The only consumer of each product's adapters is the desktop on its platform.
# The terminal is for the Mac too, but design review shows it as well.
adapters = {"macus-helper": "macos", "macus-observer": "macos", "omacus-observer": "linux",
            "terminal": "macos"}
for package in workspace["packages"]:
    for adapter, system in adapters.items():
        deps = [d for d in package["dependencies"] if d["name"] == adapter]
        if (package["name"], adapter) == ("design-review", "terminal"):
            continue
        if package["name"] == "opsmaru-desktop":
            if len(deps) != 1 or deps[0]["target"] != f'cfg(target_os = "{system}")':
                raise SystemExit(f"{adapter} must be a {system}-only dependency")
        elif deps:
            raise SystemExit(f"Unexpected {adapter} dependency in {package['name']}")

# Nothing uses the binding of the next engine until the terminal does.
for package in workspace["packages"]:
    if any(d["name"] == "ghostty-vt" for d in package["dependencies"]):
        raise SystemExit(f"Unexpected ghostty-vt dependency in {package['name']}")

host = subprocess.check_output(["rustc", "-vV"], text=True)
mac = "apple-darwin" in host
for adapter, system in adapters.items():
    if (adapter in linked) != (system == ("macos" if mac else "linux")):
        raise SystemExit(f"{adapter} linked on wrong platform")
if ("alacritty_terminal" in linked) != mac:
    raise SystemExit("Terminal engine linked on wrong platform")

build = Path(workspace["target_directory"]) / "debug"
production = (build / "opsmaru-desktop").read_bytes()
review = (build / "design-review").read_bytes()
marker = b"--check-macus-helper"
if marker in review or (marker in production) != mac:
    raise SystemExit("Helper diagnostic in wrong binary")
# Only the Mac desktop can probe its own location. Review never can.
marker = b"SecTranslocateIsTranslocatedURL"
if marker in review or (marker in production) != mac:
    raise SystemExit("Location probe in wrong binary")
# Only the Mac desktop has an identity to enroll: its files, the token request
# to the helper and the request that redeems the token.
for marker in (b"client.key", b"--client-fingerprint", b"POST /1.0/certificates "):
    if marker in review or (marker in production) != mac:
        raise SystemExit(f"Enrollment in wrong binary: {marker!r}")
# Only the Mac desktop reads one instance: two of the reasons in its topic.
for marker in (b"snapshot_too_large", b"agent_unavailable"):
    if marker in review or (marker in production) != mac:
        raise SystemExit(f"Instance subscription in wrong binary: {marker!r}")
# Only the Mac desktop can change the state of an instance. The shared crates
# hold no path of the Incus API.
for marker in (b'","timeout":', b',"force":', b',"stateful":'):
    if marker in review or (marker in production) != mac:
        raise SystemExit(f"State request in wrong binary: {marker!r}")
root = Path(workspace["workspace_root"])
# Only the Mac desktop can create an instance: the mark of a request, the text
# around its image and the answer that it follows.
for marker in (b"user.macus.request", b"simplestreams", b"create_instance_from_image_unpack"):
    if marker in review or (marker in production) != mac:
        raise SystemExit(f"Creation request in wrong binary: {marker!r}")
# Incus fetches the image. The app names the server, and only the crate that
# writes the request for Incus makes an address of it.
for source in (root / "crates").glob("*/src/**/*.rs"):
    crate = source.relative_to(root / "crates").parts[0]
    text = source.read_text()
    if source.name.endswith("_tests.rs"):
        continue
    if "linuxcontainers.org" in text and crate != "observation":
        raise SystemExit(f"Image server named in {source}")
    if "IMAGE_SERVER" in text and source.relative_to(root / "crates").as_posix() not in (
            "observation/src/creation.rs",
            "macus/src/creation.rs", "workspace-ui/src/creation.rs"):
        raise SystemExit(f"Image server used in {source}")
# Only the Mac desktop can open a shell: what it runs, and the two connections.
for marker in (b"exec su -l", b"wait-for-websocket", b"/websocket?secret="):
    if marker in review or (marker in production) != mac:
        raise SystemExit(f"Shell request in wrong binary: {marker!r}")
# Only design review opens a shell without the owner, and its shell is invented.
# Only there does Connect show without a setup before it.
for source in (root / "crates/desktop/src").rglob("*.rs"):
    if source.name.endswith("_tests.rs"):
        continue
    if any(name in source.read_text() for name in ("rehearse_shell", "rehearse_connect", "Session::written")):
        raise SystemExit(f"Rehearsal in production: {source}")
for crate in ("observation", "workspace-ui", "design-review"):
    for source in (root / "crates" / crate / "src").rglob("*.rs"):
        if "/1.0/" in source.read_text():
            raise SystemExit(f"Incus path in a shared crate: {source}")
# Only the Mac desktop can set up Macus. Review shows invented runs.
for marker in (b"--progress-file", b"setup/start.log", b"setup/progress.jsonl"):
    if marker in review or (marker in production and not mac):
        raise SystemExit(f"Setup in wrong binary: {marker!r}")
# Only the Mac desktop can give an agent access, through its own helper.
marker = b"--allow-changes"
if marker in review or (marker in production and not mac):
    raise SystemExit("Access for agents in wrong binary")
for source in (root / "crates").glob("*/src/**/*.rs"):
    if source.relative_to(root / "crates").parts[0] != "macus-helper" and any(
            name in source.read_text() for name in ("--allow-changes", "incus.exec")):
        raise SystemExit(f"Access for agents named in {source}")
# Setup is followed through its file. Nothing opens the sockets that Macus keeps
# to itself, and the shared crates know no file of its state.
for source in (root / "crates").glob("*/src/**/*.rs"):
    text = source.read_text()
    shared = source.relative_to(root / "crates").parts[0] in (
        "observation", "workspace-ui", "design-review")
    if any(name in text for name in ("runtime.sock", "incus.sock")) or (
            shared and any(name in text for name in ("progress.jsonl", "start.log"))):
        raise SystemExit(f"Private file of Macus named in {source}")
# Only the Linux desktop reads the owner socket.
marker = b"/run/omacus"
if marker in review or (marker in production) == mac:
    raise SystemExit("Owner socket in wrong binary")
# Only the Linux desktop reads the Omarchy theme, and only its own crate has the
# reader. The shared views get colors, whoever supplies them.
marker = b".local/state/omarchy"
if marker in review or (marker in production) == mac:
    raise SystemExit("Omarchy theme reader in wrong binary")
reader = Path(workspace["workspace_root"]) / "crates/desktop/src"
for source in Path(workspace["workspace_root"]).glob("crates/*/**/*.rs"):
    if reader not in source.parents and any(
            path in source.read_text() for path in ("state/omarchy", "colors.toml")):
        raise SystemExit(f"Omarchy theme file named in {source}")
desktop = next(p for p in workspace["packages"] if p["name"] == "opsmaru-desktop")
watchers = [d for d in desktop["dependencies"] if d["name"] == "notify"]
if len(watchers) != 1 or watchers[0]["target"] != 'cfg(target_os = "linux")':
    raise SystemExit("The file watcher of the desktop must be a Linux-only dependency")
for name, executable in (("desktop", production), ("review", review)):
    for marker in (b"Appearance", b"icons/check.svg"):
        if marker not in executable:
            raise SystemExit(f"Missing appearance toolbar resource in {name}: {marker!r}")
    # Both executables serve the extra icons through workspace_ui::assets::Source.
    record = Path(workspace["workspace_root"]) / "crates/workspace-ui/assets/icons.json"
    extras = json.loads(record.read_text())["icons"]
    for path in extras:
        if path.encode() not in executable:
            raise SystemExit(f"Missing extra icon in {name}: {path}")
    if (record.parent / "mark.svg").read_bytes() not in executable:
        raise SystemExit(f"Missing product mark in {name}")
for marker in (b"/sample-instances/", b"Cedar Lab 07", b"SAMPLE DATA", b"Component gallery", b"com.upmaru.opsmaru.design-review",
               b"sample-worker", b"sample-backup", b"/srv/sample-shop", b"/srv/token=example-six",
               b"sample-monitor", b"This session is invented.", b"acme/billing", b"macus_project_request"):
    if marker not in review or marker in production:
        raise SystemExit(f"Review marker misplaced: {marker!r}")
# Every scene of these pages by its name. A new scene needs no entry here.
for page in ("requests", "projects", "history", "waiting", "panel"):
    text = (root / f"crates/design-review/src/{page}.rs").read_text()
    table = text.split("const SCENES", 1)[1].split("];\n", 1)[0]
    names = re.findall(r'\(\s*"([A-Z]\w+)"', table)
    if not names:
        raise SystemExit(f"No scenes found in {page}.rs")
    for name in names:
        if name.encode() not in review or name.encode() in production:
            raise SystemExit(f"Scene of {page}.rs misplaced: {name}")
# The invented hosts of the Omacus scenarios.
if b"exos-sample-" not in review or b"exos-sample-" in production:
    raise SystemExit("Omacus sample misplaced")
for marker in (b"local-cli.token", b"endpoint.json", b"runtime.sock", b"incus.sock"):
    if marker in review:
        raise SystemExit(f"Product path in review: {marker!r}")
if mac:
    subprocess.run([sys.executable, "-B", "scripts/check-diagnostic.py", build / "opsmaru-desktop"],
                   check=True)
print("Desktop dependency and binary separation checks passed.")
