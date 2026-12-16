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
        if deps != allowed.pop(name):
            raise SystemExit(f"Review dependency boundary changed for {name}: {deps}")
if allowed:
    raise SystemExit(f"Missing review packages: {sorted(allowed)}")

tree = subprocess.check_output([
    "cargo", "tree", "--locked", "-p", "opsmaru-desktop", "--edges", "normal,build",
    "--prefix", "none",
], text=True)
if any(line.startswith("design-review ") for line in tree.splitlines()):
    raise SystemExit("Production depends on design review")

build = Path(workspace["target_directory"]) / "debug"
production = (build / "opsmaru-desktop").read_bytes()
review = (build / "design-review").read_bytes()
for marker in (b"Cedar Lab 07", b"SAMPLE DATA", b"com.upmaru.opsmaru.design-review"):
    if marker not in review or marker in production:
        raise SystemExit(f"Review marker misplaced: {marker!r}")
for marker in (b"local-cli.token", b"endpoint.json", b"runtime.sock", b"incus.sock"):
    if marker in review:
        raise SystemExit(f"Product path in review: {marker!r}")
print("Desktop dependency and binary separation checks passed.")
