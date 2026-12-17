"""Round-trip one native CI build. A smoke test cannot issue a product pin."""
from pathlib import Path
import sys

import candidate

target, revision = sys.argv[1:]
version = "0.1.0"
stem = f"opsmaru-desktop-{version}-{target}"
package = (Path("dist") / revision / (stem + ".tar")).read_bytes()
manifest = (Path("dist") / revision / (stem + ".json")).read_bytes()
expected = {
    "version": version, "target": target, "revision": revision,
    "sha256": candidate.sha(package), "manifest_sha256": candidate.sha(manifest),
    "protocol": {"aarch64-apple-darwin": "macus-live-v1",
                 "x86_64-unknown-linux-gnu": "offline"}[target],
}
binary = candidate.verify(package, manifest, expected)
if binary != Path("target/release/opsmaru-desktop").read_bytes():
    sys.exit("Archive differs from the native production build")
print("Verified", stem)
