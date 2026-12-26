"""Consumer regression tests with independent product expectations."""
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest import mock

import candidate as c

# One listed file of each kind, and an unlisted one beside it.
KINDS = {"icons/laptop.svg": "icons/file-text.svg",
         "fonts/HostGrotesk-Medium.ttf": "fonts/HostGrotesk-Bold.ttf",
         "upmaru.json": "other.json", "mark.svg": "mark-dark.svg",
         "pictures/orb.png": "pictures/sky.png"}
# The ELF machine of each Linux target.
MACHINES = {c.LINUX: b"\x3e\x00", c.LINUX_ARM: b"\xb7\x00"}


class Consumer(unittest.TestCase):
    def setUp(self):
        self.binary = bytes.fromhex("cffaedfe 0c000001 00000000 02000000")
        # A stand-in for each file, then the paths.
        self.contents = {name: b"<file %02d/>" % i for i, name in enumerate(c.RESOURCES)}
        self.binary += b"".join(self.contents.values())
        self.binary += b" ".join(name.encode() for name in c.RESOURCES)
        self.package = c.archive(self.binary)
        self.info = {
            "schema": 1, "revision": "a" * 40, "version": "0.1.0",
            "target": c.MAC, "minimum_platform": "macOS 26.0", "libraries": ["libSystem"],
            "protocols": {"macus-live": {"min": 1, "max": 1}},
            "resources": {name: {"offset": 16 + 10 * i, "size": 10, "sha256": c.sha(content)}
                          for i, (name, content) in enumerate(self.contents.items())},
            "executable_size": len(self.binary), "sha256": c.sha(self.package),
        }
        # Reviewed fixture pins. Never derive the accepted values from the download.
        self.pin = {
            "revision": "a" * 40, "version": "0.1.0", "target": c.MAC,
            "sha256": "69e4728085618ab446860d261fde40f16d09d2dd8fccbb7455e060f09fdb60ab",
            "manifest_sha256": "413433292dea90fdbb2f2f432a52a78ce2dc2a5e20c4f6e75e6fe0a7102e77f5",
            "protocol": "macus-live-v1",
        }

    def manifest(self):
        return json.dumps(self.info).encode()

    def verify(self):
        return c.verify(self.package, self.manifest(), self.pin)

    def test_product_pin(self):
        self.assertEqual(self.verify(), self.binary)
        for key, wrong in [("version", "0.2.0"), ("revision", "b" * 40),
                           ("target", c.LINUX), ("protocol", "macus-live-v2")]:
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, key):
                c.verify(self.package, self.manifest(), {**self.pin, key: wrong})

    def test_untrusted_downloads(self):
        with self.assertRaisesRegex(ValueError, "archive digest"):
            c.verify(self.package + b"!", self.manifest(), self.pin)
        self.info["libraries"] = ["other"]
        with self.assertRaisesRegex(ValueError, "manifest digest"):
            self.verify()

    def repin(self, package):
        # Exercise inventory and compatibility checks even with matching hashes.
        self.package = package
        self.info["sha256"] = self.pin["sha256"] = c.sha(package)
        self.pin["manifest_sha256"] = c.sha(self.manifest())

    def test_header_tampering(self):
        # Even a correctly checksummed tar must not change path, type or mode.
        original = self.package
        for change in ({"name": "../service"}, {"mode": 0o644},
                       {"type": b"2", "linkname": "other"}):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "inventory"):
                entry = tarfile.TarInfo.frombuf(original[:512], "ascii", "strict")
                for field, value in change.items():
                    setattr(entry, field, value)
                self.repin(entry.tobuf(format=tarfile.USTAR_FORMAT) + original[512:])
                self.verify()

    def test_inventory(self):
        with self.assertRaisesRegex(ValueError, "inventory"):
            self.repin(self.package + c.archive(b"service"))
            self.verify()
        for changed, reason in [
            (self.binary.replace(b"svg", b"bad"), "resource"),
            (self.binary.replace(b"check.svg", b"wrong.svg"), "resource"),
            (self.binary.replace(b"icons/info.", b"SAMPLE DATA"), "design review"),
            (b"X" + self.binary[1:], "architecture"),
        ]:
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                self.repin(c.archive(changed))
                self.verify()

    def test_any_changed_design_file(self):
        for name, content in self.contents.items():
            for case, old, new in [("missing", content, bytes(len(content))),
                                   ("damaged", content, content[:-1] + b"?"),
                                   ("path", name.encode(), bytes(len(name)))]:
                with self.subTest(name=name, case=case), \
                        self.assertRaisesRegex(ValueError, f"resource: {re.escape(name)}$"):
                    self.repin(c.archive(self.binary.replace(old, new)))
                    self.verify()

    def test_inventory_lists_exactly_each_kind(self):
        listed = self.info["resources"]
        for name, other in KINDS.items():
            omitted = {key: item for key, item in listed.items() if key != name}
            for wrong, resources in [(name, omitted), (other, {**listed, other: listed[name]})]:
                with self.subTest(wrong=wrong), \
                        self.assertRaisesRegex(ValueError, f"resource inventory: {re.escape(wrong)}$"):
                    self.info["resources"] = resources
                    self.repin(self.package)
                    self.verify()

    def test_build_rejects_a_file_that_differs_from_its_record(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for folder in ("icons", "fonts", "pictures"):
                (root / folder).mkdir()
            for name, content in self.contents.items():
                (root / name).write_bytes(content)
            icon, font, *design, picture = KINDS
            entry = {name: {"sha256": c.sha(self.contents[name])} for name in KINDS}
            for path, record in [("icons.json", {"icons": {icon: entry[icon]}}),
                                 ("fonts/fonts.json", {Path(font).name: entry[font]}),
                                 ("pictures/pictures.json", {"files": {picture: entry[picture]}}),
                                 ("design.json", {"files": {name: entry[name] for name in design}})]:
                (root / path).write_text(json.dumps(record))
            self.assertEqual(c.design_files(root, root), self.contents)
            for name in KINDS:
                with self.subTest(name=name), self.assertRaisesRegex(ValueError, f"^{re.escape(name)} "):
                    (root / name).write_bytes(b"other")
                    try:
                        c.design_files(root, root)
                    finally:
                        (root / name).write_bytes(self.contents[name])

    def test_inventory_matches_the_views(self):
        crates = Path(__file__).resolve().parent.parent / "crates"
        ui = crates / "workspace-ui"
        named = set()
        for source in [*(ui / "src").rglob("*.rs"), *(crates / "desktop/src").rglob("*.rs")]:
            # assets.rs names icons to serve them, not to draw them.
            if source.stem.endswith("tests") or source.stem == "assets":
                continue
            production = source.read_text().split("\n#[cfg(test)]\n")[0]
            named.update(re.findall(r"\bIconName::([A-Z]\w*)", production))
        icons = {re.sub(r"(?<!^)(?=[A-Z])", "-", name).lower() for name in named}
        self.assertEqual(icons, set(c.ICONS))
        # Kit's control draws the other one. It needs the use that brings it in.
        views = "".join(path.read_text() for path in (ui / "src").glob("*.rs"))
        self.assertEqual(c.CONTROL_ICONS, ("close",))
        self.assertIn(".cleanable(true)", views)
        extra = json.loads((ui / "assets/icons.json").read_text())["icons"]
        self.assertLessEqual(set(extra), set(c.RESOURCES), "embedded icons no view uses")
        bundled = re.findall(r'bundled!\("(.+?)"', (ui / "src/fonts.rs").read_text())
        self.assertEqual(bundled, [f"fonts/{name}.ttf" for name in c.FONTS])

    def linux(self, target, machine):
        """Turn the fixture into a candidate for `target` with a program for `machine`."""
        self.setUp()
        self.info.update(target=target, minimum_platform="Ubuntu 24.04 / glibc 2.39, Wayland, Vulkan",
                         protocols={"omacus-owner": {"min": 1, "max": 1}},
                         libraries=["libc.so.6", "libvulkan.so.1", "libwayland-client.so.0"])
        self.pin.update(target=target, protocol="omacus-owner-v1")
        elf = b"\x7fELF\x02\x01\x01" + bytes(9) + b"\x03\x00" + MACHINES[machine] + self.binary[16:]
        self.info["executable_size"] = len(elf)
        for resource in self.info["resources"].values():
            resource["offset"] += 4
        self.repin(c.archive(elf))
        return elf

    def test_linux_requires_the_owner_protocol(self):
        for target in MACHINES:
            with self.subTest(target=target):
                elf = self.linux(target, target)
                self.assertEqual(self.verify(), elf)
                for protocol in ("offline", "omacus-owner-v2", "macus-live-v1"):
                    self.pin["protocol"] = protocol
                    with self.assertRaisesRegex(ValueError, "incompatible Omacus protocol"):
                        self.verify()
                self.pin["protocol"] = "omacus-owner-v1"
                for loader in ("libvulkan.so.1", "libwayland-client.so.0"):
                    self.info["libraries"].remove(loader)
                    self.repin(self.package)
                    with self.assertRaisesRegex(ValueError, "runtime loaders"):
                        self.verify()
                    self.info["libraries"].append(loader)
                self.info["minimum_platform"] = "Ubuntu 26.04"
                self.repin(self.package)
                with self.assertRaisesRegex(ValueError, "platform baseline"):
                    self.verify()
                self.info["minimum_platform"] = c.BASELINES[target]
                for protocols in ({}, {"omacus-owner": {"min": 1, "max": 2}}):
                    self.info["protocols"] = protocols
                    self.repin(self.package)
                    with self.assertRaisesRegex(ValueError, "protocol range"):
                        self.verify()

    def test_linux_architectures_reject_each_other(self):
        for target, other in (MACHINES, reversed(MACHINES)):
            with self.subTest(target=target):
                # The other candidate as it is, then one that claims to be for this target.
                self.linux(other, other)
                self.pin["target"] = target
                with self.assertRaisesRegex(ValueError, "target mismatch"):
                    self.verify()
                self.linux(target, other)
                with self.assertRaisesRegex(ValueError, "architecture"):
                    self.verify()

    def test_linux_builder_checks_the_loader_and_glibc(self):
        loaders = {c.LINUX: "/lib64/ld-linux-x86-64.so.2", c.LINUX_ARM: "/lib/ld-linux-aarch64.so.1"}

        def libraries(target, loader, glibc):
            # What `readelf` prints for each option.
            printed = {"-d": " 0x1 (NEEDED)  Shared library: [libc.so.6]",
                       "-V": f"  Name: GLIBC_2.17  Flags: none\n  Name: GLIBC_{glibc}  Flags: none",
                       "-l": f"      [Requesting program interpreter: {loader}]"}
            with mock.patch.object(c, "command", lambda tool, option, path: printed[option]):
                return c.libraries("app", target)

        for target, other in (MACHINES, reversed(MACHINES)):
            with self.subTest(target=target):
                self.assertEqual(libraries(target, loaders[target], "2.39"),
                                 ["libc.so.6", "libvulkan.so.1", "libwayland-client.so.0"])
                with self.assertRaisesRegex(ValueError, "glibc"):
                    libraries(target, loaders[target], "2.40")
                with self.assertRaisesRegex(ValueError, "dynamic loader"):
                    libraries(target, loaders[other], "2.39")

    def test_stage_only_after_verification_and_never_replace(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            old = root / "installed"
            old.mkdir()
            (old / c.APP).write_bytes(b"prior pair")
            stage = root / "new"
            package, manifest, pin = (root / name for name in ("app.tar", "app.json", "pin"))
            manifest.write_bytes(self.manifest())
            pin.write_text(json.dumps(self.pin))
            args = [sys.executable, c.__file__, "verify", package, manifest, "--pin", pin, "--stage"]
            package.write_bytes(b"invalid")
            failed = subprocess.run([*args, stage], capture_output=True)
            self.assertNotEqual(failed.returncode, 0)
            self.assertIn(b"archive digest", failed.stderr)
            self.assertFalse(stage.exists())
            package.write_bytes(self.package)
            self.assertNotEqual(subprocess.run([*args, old], capture_output=True).returncode, 0)
            self.assertEqual((old / c.APP).read_bytes(), b"prior pair")
            subprocess.run([*args, stage], check=True)
            self.assertEqual(list(stage.iterdir()), [stage / c.APP])
            self.assertEqual((stage / c.APP).read_bytes(), self.binary)
            self.assertEqual((stage / c.APP).stat().st_mode & 0o777, 0o755)


if __name__ == "__main__":
    unittest.main()
