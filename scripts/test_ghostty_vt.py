"""Tests for the engine script with small invented files. No network, no Zig."""
import contextlib
import hashlib
import http.server
import importlib.util
import io
import json
from pathlib import Path
import socketserver
import tarfile
import tempfile
import threading
import unittest
from unittest import mock

spec = importlib.util.spec_from_file_location(
    "ghostty_vt", Path(__file__).resolve().parent / "ghostty-vt.py")
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)

TARGET = "x86_64-unknown-linux-gnu"


def pack(entries):
    """An archive from name -> bytes, or name -> a prepared member."""
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w:gz") as archive:
        for name, content in entries.items():
            member = content if isinstance(content, tarfile.TarInfo) else tarfile.TarInfo(name)
            member.name = name
            data = content if isinstance(content, bytes) else b""
            member.size = len(data)
            archive.addfile(member, io.BytesIO(data))
    return out.getvalue()


def special(kind, link=""):
    member = tarfile.TarInfo()
    member.type, member.linkname = kind, link
    return member


def pin(name, data, base="https://files.invalid"):
    return (f"{base}/{name}", len(data), hashlib.sha256(data).hexdigest())


class Case(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.at = Path(directory.name)
        quiet = contextlib.redirect_stdout(io.StringIO())
        quiet.__enter__()
        self.addCleanup(quiet.__exit__, None, None, None)

    def replace(self, **values):
        for name, value in values.items():
            patch = mock.patch.object(g, name, value)
            patch.start()
            self.addCleanup(patch.stop)


class Fetch(Case):
    def serve(self, body, status=200):
        asked = []

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                asked.append(self.path)
                self.send_response(status)
                self.end_headers()
                with contextlib.suppress(ConnectionError):
                    self.wfile.write(body)

            def log_message(self, *_):
                pass

        # `HTTPServer` looks up a host name first, which takes seconds on macOS.
        server = socketserver.TCPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=server.serve_forever, args=(0.01,), daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return f"http://127.0.0.1:{server.server_address[1]}", asked

    def test_keeps_a_checked_file(self):
        body = b"sample" * 100
        base, asked = self.serve(body)
        file = pin("sample.tar.gz", body, base)
        g.download(file, self.at)
        g.download(file, self.at)
        self.assertEqual(asked, ["/sample.tar.gz"])
        self.assertEqual([p.name for p in self.at.iterdir()], ["sample.tar.gz"])
        self.assertEqual((self.at / "sample.tar.gz").read_bytes(), body)

    def test_refuses_another_file(self):
        body = b"sample" * 100
        for label, sent, text in [("changed", b"Sample" + body[6:], "sample.tar.gz does not match"),
                                  ("cut", body[:-1], "sample.tar.gz has the wrong size"),
                                  ("longer", body + b"x", "sample.tar.gz has the wrong size")]:
            with self.subTest(label):
                base, _ = self.serve(sent)
                with self.assertRaisesRegex(SystemExit, text):
                    g.download(pin("sample.tar.gz", body, base), self.at)
                self.assertEqual(list(self.at.iterdir()), [])

    def test_a_refusal_is_named(self):
        base, _ = self.serve(b"", 403)
        with self.assertRaisesRegex(SystemExit, "sample.tar.gz could not be fetched: .*403"):
            g.download(pin("sample.tar.gz", b"sample", base), self.at)
        self.assertEqual(list(self.at.iterdir()), [])

    def test_a_kept_file_is_checked_again(self):
        file = pin("sample.tar.gz", b"sample")
        (self.at / "sample.tar.gz").write_bytes(b"simple")
        with mock.patch.object(g.urllib.request, "urlopen") as network:
            with self.assertRaisesRegex(SystemExit, "sample.tar.gz does not match"):
                g.download(file, self.at)
        network.assert_not_called()

    def test_pins(self):
        files = [g.SOURCE, g.PACKAGES] + [zig for _, zig in g.TARGETS.values()]
        for address, size, digest in files:
            self.assertRegex(address, r"^https://(release\.files\.ghostty\.org|ziglang\.org)/")
            self.assertRegex(digest, r"^[0-9a-f]{64}$")
            self.assertGreater(size, 0)
        self.assertEqual(len({digest for _, _, digest in files}), len(files))


class Unpack(Case):
    def unpack(self, entries):
        data = pack(entries)
        path = self.at / "sample.tar.gz"
        path.write_bytes(data)
        return g.unpack(path, pin(path.name, data), self.at / "out")

    def test_whole(self):
        tool = tarfile.TarInfo()
        tool.mode = 0o4777
        top = self.unpack({"top/a/file": b"text", "top/tool": tool})
        self.assertEqual((top / "a" / "file").read_bytes(), b"text")
        self.assertEqual((top / "tool").stat().st_mode & 0o7777, 0o755)

    def test_nothing_is_unpacked(self):
        good = {"top/file": b"text"}
        for label, entries in {
            "parent": {**good, "top/../../escape": b"x"},
            "absolute": {**good, "/escape": b"x"},
            "second top": {**good, "escape": b"x"},
            "symbolic link": {**good, "top/link": special(tarfile.SYMTYPE, "/etc")},
            "hard link": {**good, "top/link": special(tarfile.LNKTYPE, "top/file")},
            "device": {**good, "top/device": special(tarfile.CHRTYPE)},
        }.items():
            with self.subTest(label), self.assertRaisesRegex(SystemExit, "not unpacked"):
                self.unpack(entries)
            self.assertEqual([p.name for p in self.at.iterdir()], ["sample.tar.gz"])


class Build(Case):
    def setUp(self):
        super().setUp()
        self.files = {
            "source": pack({"engine/LICENSE": b"engine"}),
            "packages": pack({"deps/p-1/LICENSE": b"part"}),
            "zig": pack({"zig/zig": b"compiler", "zig/LICENSE": b"zig"}),
        }
        pins = {label: pin(f"{label}.tar.gz", data) for label, data in self.files.items()}
        self.licenses = self.at / "licenses"
        self.licenses.mkdir()
        for label, text in {"engine.txt": b"engine", "part.txt": b"part", "zig.txt": b"zig",
                            "apart.txt": b"apart"}.items():
            (self.licenses / label).write_bytes(text)
        self.parts = [{"hash": "", "linked_paths": ["src"]}, {"hash": "p-1", "linked_paths": ["."]},
                      {"hash": "tool", "linked_paths": []}]
        self.replace(SOURCE=pins["source"], PACKAGES=pins["packages"], LICENSES=self.licenses,
                     TARGETS={TARGET: ("sample-target", pins["zig"])},
                     PARTS={"", "p-1"}, APART={"apart.txt"},
                     TEXTS={"engine.txt": ("source", "LICENSE"), "zig.txt": ("zig", "LICENSE"),
                            "part.txt": ("packages", "p-1/LICENSE")})
        self.engine = self.at / "engine"
        (self.engine / "downloads").mkdir(parents=True)
        for label, data in self.files.items():
            (self.engine / "downloads" / f"{label}.tar.gz").write_bytes(data)
        self.ran = []

        def run(command, cwd, check, env):
            self.ran.append((command, cwd, env))
            self.assertEqual(list(Path(env["ZIG_GLOBAL_CACHE_DIR"]).iterdir()), [])
            out = Path(command[command.index("--prefix") + 1]) / "lib"
            out.mkdir(parents=True)
            (out / "libghostty-vt.a").write_bytes(b"library %d" % len(self.ran))
            (out.parent / "lib-vt-packages.json").write_text(json.dumps({"packages": self.parts}))

        self.replace(subprocess=mock.Mock(run=run))
        # Building must not even try.
        self.network = mock.Mock(side_effect=AssertionError("network"))
        self.replace(urllib=mock.Mock(request=mock.Mock(urlopen=self.network)))

    def built(self):
        return sorted(p.name for p in self.engine.iterdir())

    def test_library_and_record(self):
        with mock.patch.dict(g.os.environ, {"ZIG_LIB_DIR": "/elsewhere", "CC": "other"}):
            g.build(TARGET, self.engine)
            g.build(TARGET, self.engine)
        self.assertEqual(self.built(), ["downloads", TARGET])
        library = (self.engine / TARGET / "libghostty-vt.a").read_bytes()
        self.assertEqual(library, b"library 2")
        script = Path(g.__file__).read_bytes()
        self.assertEqual((self.engine / TARGET / "record").read_text(),
                         f"recipe {hashlib.sha256(script).hexdigest()}\n"
                         f"library {hashlib.sha256(library).hexdigest()}\n")
        for command, cwd, env in self.ran:
            self.assertTrue(command[0].endswith("/zig/zig/zig"))
            self.assertEqual(cwd.name, "engine")
            self.assertIn("--system", command)
            self.assertIn("-Dtarget=sample-target", command)
            self.assertIn("-Doptimize=ReleaseSafe", command)
            self.assertFalse(env.keys() & {"ZIG_LIB_DIR", "CC"})
        self.network.assert_not_called()

    def test_a_wrong_file_stops_before_unpacking(self):
        for label in self.files:
            path = self.engine / "downloads" / f"{label}.tar.gz"
            good = path.read_bytes()
            for wrong in (good[:-1], good[:-1] + bytes([good[-1] ^ 1])):
                path.write_bytes(wrong)
                with self.subTest(label), mock.patch.object(g.tarfile, "open") as opened:
                    with self.assertRaisesRegex(SystemExit, f"{label}.tar.gz"):
                        g.build(TARGET, self.engine)
                    opened.assert_not_called()
            path.write_bytes(good)
        self.assertEqual((self.ran, self.built()), ([], ["downloads"]))

    def test_a_missing_file_is_named(self):
        (self.engine / "downloads" / "zig.tar.gz").unlink()
        with self.assertRaisesRegex(SystemExit, "Missing zig.tar.gz.*fetch"):
            g.build(TARGET, self.engine)

    def test_license_texts(self):
        for label, change in {
            "part.txt": lambda p: p.write_bytes(b"other"),
            "zig.txt": lambda p: p.unlink(),
            "apart.txt": lambda p: p.unlink(),
            "extra.txt": lambda p: p.write_bytes(b"extra"),
        }.items():
            path = self.licenses / label
            before = path.read_bytes() if path.exists() else None
            change(path)
            with self.subTest(label), self.assertRaisesRegex(SystemExit, label):
                g.build(TARGET, self.engine)
            path.write_bytes(before) if before else path.unlink()
        self.assertEqual(self.ran, [])

    def test_another_part_is_linked(self):
        self.parts[2]["linked_paths"] = ["src/tool.c"]
        with self.assertRaisesRegex(SystemExit, "Review the licenses.*tool"):
            g.build(TARGET, self.engine)
        self.assertEqual(self.built(), ["downloads"])


if __name__ == "__main__":
    unittest.main()
