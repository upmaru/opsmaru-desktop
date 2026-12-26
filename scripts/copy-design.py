"""Copy the Upmaru design files of one version tag into the workspace assets.

Usage: python3 scripts/copy-design.py v0.5.0

Reads the private `upmaru/design` repository through the GitHub CLI, so only
someone with access runs it. Builds never do: they use the committed copies.
Everything is fetched and checked before the first write, so a failure leaves
the files alone. Only the files below and `design.json` are written, and a
file whose bytes are unchanged is not rewritten.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from xml.etree import ElementTree

REPOSITORY = "upmaru/design"
ASSETS = Path(__file__).resolve().parent.parent / "crates" / "workspace-ui" / "assets"
# Asset name -> path in the design repository.
FILES = {
    "upmaru.json": "gpui/upmaru.json",
    "tokens.json": "tokens.json",
    "mark.svg": "logo/mark.svg",
    # Drawn into pictures/orb.png by scripts/artwork.py. Not embedded.
    **{f"pictures/source/orb-{pose}.svg": f"logo/orb-{pose}.svg"
       for pose in ("rest", "awake", "think")},
}
RECORD = "design.json"


def gh(*args, raw=False):
    command = ["gh", "api", *args]
    if raw:
        command[2:2] = ["-H", "Accept: application/vnd.github.raw"]
    result = subprocess.run(command, capture_output=True)
    if result.returncode != 0:
        detail = result.stderr.decode(errors="replace").strip().splitlines()
        raise SystemExit(f"gh api {args[0]} failed: {detail[-1] if detail else result.returncode}")
    return result.stdout


def commit(tag):
    ref = json.loads(gh(f"repos/{REPOSITORY}/git/ref/tags/{tag}"))
    obj = ref.get("object", {})
    # Annotated tags point at a tag object; follow it to the commit.
    while obj.get("type") == "tag":
        obj = json.loads(gh(f"repos/{REPOSITORY}/git/tags/{obj['sha']}"))["object"]
    if obj.get("type") != "commit" or not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", obj.get("sha", "")):
        raise SystemExit(f"{tag} does not name a commit")
    return obj["sha"]


SVG = "{http://www.w3.org/2000/svg}svg"


def check(name, data):
    try:
        if name.endswith(".json"):
            json.loads(data)
            return
        # A whole XML document whose root is an SVG element. Declarations and
        # comments before the root are fine.
        root = ElementTree.fromstring(data)
    except (ValueError, ElementTree.ParseError) as error:
        raise SystemExit(f"{name} cannot be read: {error}")
    if root.tag != SVG:
        raise SystemExit(f"{name} is not an SVG document")


def record(tag, sha, contents):
    files = {
        name: {"source": FILES[name], "sha256": hashlib.sha256(contents[name]).hexdigest()}
        for name in FILES
    }
    body = {"repository": REPOSITORY, "tag": tag, "commit": sha, "files": files}
    return (json.dumps(body, indent=2, sort_keys=True) + "\n").encode()


def write(path, data):
    if path.exists() and path.read_bytes() == data:
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as temp:
        temp.write(data)
    os.chmod(temp.name, 0o644)
    os.replace(temp.name, path)
    return True


def main(argv):
    if len(argv) != 2 or not re.fullmatch(r"v\d+\.\d+\.\d+", argv[1]):
        raise SystemExit("Usage: copy-design.py vMAJOR.MINOR.PATCH")
    tag = argv[1]
    sha = commit(tag)
    contents = {}
    for name, source in FILES.items():
        contents[name] = gh(f"repos/{REPOSITORY}/contents/{source}?ref={sha}", raw=True)
        check(name, contents[name])
    contents[RECORD] = record(tag, sha, contents)
    changed = [name for name, data in contents.items() if write(ASSETS / name, data)]
    print(f"{tag} ({sha}): " + (", ".join(changed) + " updated" if changed else "no changes"))


if __name__ == "__main__":
    main(sys.argv)
