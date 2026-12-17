"""Consumer regression tests with independent product expectations."""
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest

import candidate as c


class Consumer(unittest.TestCase):
    def setUp(self):
        self.binary = bytes.fromhex("cffaedfe 0c000001 00000000 02000000") + b"<svg/>"
        self.binary += b" ".join(name.encode() for name in c.RESOURCES)
        self.package = c.archive(self.binary)
        self.info = {
            "schema": 1, "revision": "a" * 40, "version": "0.1.0",
            "target": c.MAC, "minimum_platform": "macOS 15.0", "libraries": ["libSystem"],
            "protocols": {"macus-live": {"min": 1, "max": 1}},
            "resources": {name: {"offset": 16, "size": 6, "sha256": c.sha(b"<svg/>")}
                          for name in c.RESOURCES},
            "executable_size": len(self.binary), "sha256": c.sha(self.package),
        }
        # Reviewed fixture pins. Never derive the accepted values from the download.
        self.pin = {
            "revision": "a" * 40, "version": "0.1.0", "target": c.MAC,
            "sha256": "9ea97fdd879e144a8ad8767e374c17b87bf0a254dc8f141dda75dec45b14148a",
            "manifest_sha256": "e3467241b458ba3b9999bdc2a0899da433a5a44ee75108b16ea3f0be9c9000dc",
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
        self.info["resources"].pop("icons/check.svg")
        self.repin(c.archive(self.binary))
        with self.assertRaisesRegex(ValueError, "resource inventory"):
            self.verify()

    def test_linux_requires_explicit_offline_selection(self):
        self.info.update(target=c.LINUX, minimum_platform=c.BASELINES[c.LINUX], protocols={},
                         libraries=["libc.so.6", "libvulkan.so.1", "libwayland-client.so.0"])
        self.pin.update(target=c.LINUX, protocol="omacus-v1")
        elf = b"\x7fELF\x02\x01\x01" + bytes(9) + b"\x03\x00>\x00" + self.binary[16:]
        self.info["executable_size"] = len(elf)
        for resource in self.info["resources"].values():
            resource["offset"] = 20
        self.repin(c.archive(elf))
        with self.assertRaisesRegex(ValueError, "no live Omacus"):
            self.verify()
        self.pin["protocol"] = "offline"
        self.assertEqual(self.verify(), elf)
        self.info["libraries"].remove("libvulkan.so.1")
        self.repin(self.package)
        with self.assertRaisesRegex(ValueError, "runtime loaders"):
            self.verify()
        self.info["protocols"] = {"omacus": {"min": 1, "max": 1}}
        self.repin(self.package)
        with self.assertRaisesRegex(ValueError, "protocol range"):
            self.verify()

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
