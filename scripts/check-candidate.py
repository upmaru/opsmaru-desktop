"""Round-trip one native CI build. A smoke test cannot issue a product pin."""
import json
from pathlib import Path
import sys

import candidate

target, revision = sys.argv[1:]
workspace = json.loads(candidate.command("cargo", "metadata", "--format-version", "1",
                                         "--locked", "--no-deps"))
version, = [p["version"] for p in workspace["packages"] if p["name"] == "opsmaru-desktop"]
stem = f"opsmaru-desktop-{version}-{target}"
package = (Path("dist") / revision / (stem + ".tar")).read_bytes()
manifest = (Path("dist") / revision / (stem + ".json")).read_bytes()
expected = {
    "version": version, "target": target, "revision": revision,
    "sha256": candidate.sha(package), "manifest_sha256": candidate.sha(manifest),
    "protocol": {"aarch64-apple-darwin": "macus-live-v1",
                 "x86_64-unknown-linux-gnu": "omacus-owner-v1",
                 "aarch64-unknown-linux-gnu": "omacus-owner-v1"}[target],
}
binary = candidate.verify(package, manifest, expected)
release = Path(workspace["target_directory"]) / "release" / "opsmaru-desktop"
if binary != release.read_bytes():
    sys.exit("Archive differs from the native production build")
print("Verified", stem)
