"""Check the application boundary on the two native, non-test debug builds."""
import json
from pathlib import Path
import subprocess

workspace = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--locked", "--no-deps"
]))
# Live adapters must be separate crates on the production side only.
allowed = {
    "observation": set(),
    "workspace-ui": {"gpui-kit", "observation"},
    "design-review": {"gpui-kit", "observation", "workspace-ui"},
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

build = Path(workspace["target_directory"]) / "debug"
production = (build / "opsmaru-desktop").read_bytes()
review = (build / "design-review").read_bytes()
for name, executable in (("desktop", production), ("review", review)):
    for marker in (b"Appearance", b"icons/check.svg"):
        if marker not in executable:
            raise SystemExit(f"Missing appearance toolbar resource in {name}: {marker!r}")
for marker in (b"/sample-instances/", b"Cedar Lab 07", b"SAMPLE DATA", b"Component gallery", b"com.upmaru.opsmaru.design-review"):
    if marker not in review or marker in production:
        raise SystemExit(f"Review marker misplaced: {marker!r}")
for marker in (b"local-cli.token", b"endpoint.json", b"runtime.sock", b"incus.sock"):
    if marker in review:
        raise SystemExit(f"Product path in review: {marker!r}")
print("Desktop dependency and binary separation checks passed.")
