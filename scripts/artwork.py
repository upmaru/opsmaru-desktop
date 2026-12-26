"""Draw the pictures of the scene again from their sources.

Usage: python3 scripts/artwork.py [--check]

The shapes are code, in `crates/workspace-ui/examples/artwork.rs`. The colors
and the orb are the committed design files. Everything is drawn before the first
write. `pictures.json` records the digest of every source and every picture.
With `--check` nothing is written, and any difference is an error.

The tests compare the digests, so a source cannot change without its pictures.
They do not draw again, because the last bit of a pixel can depend on the
platform.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
CRATE = ROOT / "crates" / "workspace-ui"
ASSETS = CRATE / "assets"
RECORD = "pictures/pictures.json"
SOURCES = ("examples/artwork.rs", "src/scene/parts.rs", "assets/tokens.json",
           *(f"assets/pictures/source/orb-{pose}.svg" for pose in ("rest", "awake", "think")))
FILES = ("pictures/orb.png", *(f"pictures/{sheet}-{theme}.png" for sheet in ("parts", "past", "ring", "setup")
                               for theme in ("dark", "light")))
# The shapes began as the drawings of the public website.
ORIGIN = {"repository": "upmaru/upmaru-web", "path": "src/brand/scene.mjs",
          "commit": "3d72f53967d05059cad1c5245db2cd36a8e84a6a"}
LIMIT = 4_000_000


def sha(data):
    return hashlib.sha256(data).hexdigest()


def record(pictures):
    body = {"origin": ORIGIN,
            "sources": {name: sha((CRATE / name).read_bytes()) for name in SOURCES},
            "files": {name: {"sha256": sha(data)} for name, data in pictures.items()}}
    return (json.dumps(body, indent=2, sort_keys=True) + "\n").encode()


def draw():
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run(["cargo", "run", "--locked", "--quiet", "-p", "workspace-ui",
                        "--example", "artwork", "--", folder], cwd=ROOT, check=True)
        drawn = {path.relative_to(folder).as_posix(): path.read_bytes()
                 for path in Path(folder).rglob("*") if path.is_file()}
    if sorted(drawn) != sorted(FILES):
        raise SystemExit(f"Unexpected pictures: {', '.join(sorted(drawn))}")
    return drawn


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="write nothing")
    check = parser.parse_args().check
    pictures = draw()
    total = sum(map(len, pictures.values()))
    if total > LIMIT:
        raise SystemExit(f"The pictures have {total} bytes, more than {LIMIT}")
    pictures[RECORD] = record(pictures)
    changed = []
    for name, data in pictures.items():
        path = ASSETS / name
        if not path.exists() or path.read_bytes() != data:
            changed.append(name)
            if not check:
                path.write_bytes(data)
    if check and changed:
        raise SystemExit(f"Draw again: {', '.join(changed)}")
    print(f"{total} bytes: " + (", ".join(changed) + " updated" if changed else "no changes"))


if __name__ == "__main__":
    main()
