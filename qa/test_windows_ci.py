"""Offline checks for the publish decision and the portable archive."""
import hashlib
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import windows_ci as ci


def image(dll=b"KERNEL32.dll"):
    data = bytearray(1024)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 0x3C, 0x80)
    struct.pack_into("<4sHH12xH", data, 0x80, b"PE\0\0", 0x8664, 1, 240)
    opt = 0x80 + 24
    struct.pack_into("<H", data, opt, 0x20B)
    struct.pack_into("<I", data, opt + 108, 16)
    struct.pack_into("<II", data, opt + 120, 0x1000, 40)
    struct.pack_into("<III", data, opt + 240 + 12, 0x1000, 512, 512)
    struct.pack_into("<I", data, 512 + 12, 0x1070)
    data[624:624+len(dll)] = dll
    return bytes(data)


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp.name)
        ci.MARKER.parent.mkdir()
        ci.MARKER.write_text("v1.0.6\n")
        Path("Cargo.toml").write_text('[workspace.package]\nversion = "1.0.6"\n')
        Path("CHANGELOG.md").write_text("# Smooth Desktop Personal 1.0.6\n- Test\n\n## 1.0.5\n- Old\n")

    def test_publish_only_once_on_deliberate_marker_change(self):
        def push(before):
            return ci.release_tag("push", "refs/heads/main", before, "")

        self.assertEqual(push("0" * 40), "v1.0.6")
        with patch.object(subprocess, "check_output", side_effect=[b"release/version.txt", b"v1.0.6\r\n"]):
            self.assertEqual(push("a" * 40), "")
        with patch.object(subprocess, "check_output", side_effect=[b"release/version.txt", b"v1.0.5"]):
            self.assertEqual(push("a" * 40), "v1.0.6")
        with patch.object(subprocess, "check_output", return_value=b""):
            self.assertEqual(push("a" * 40), "v1.0.6")

    def test_retry_is_for_this_marker_only(self):
        for subject, expected in [("release: retry v1.0.6", "v1.0.6"), ("release: retry v1.0.7", "")]:
            with patch.object(subprocess, "check_output", side_effect=[b"release/version.txt", b"v1.0.6"]):
                self.assertEqual(ci.release_tag("push", "refs/heads/main", "a"*40, "", subject), expected)

    def test_ci_and_dispatch(self):
        main = "refs/heads/main"
        self.assertEqual(ci.release_tag("workflow_dispatch", main, "", ""), "")
        self.assertEqual(ci.release_tag("pull_request", main, "", "v1.0.6"), "")
        self.assertEqual(ci.release_tag("push", "refs/heads/test", "", ""), "")
        self.assertEqual(ci.release_tag("workflow_dispatch", main, "", "v1.0.6"), "v1.0.6")
        self.assertEqual(ci.release_tag("push", "refs/tags/v1.0.6", "", ""), "v1.0.6")
        with self.assertRaises(SystemExit):
            ci.release_tag("workflow_dispatch", "refs/heads/other", "", "v1.0.6")

    def test_version_and_notes_must_match(self):
        self.assertEqual(ci.notes("v1.0.6"), "- Test")
        for tag in ("v1.0.5", "v1.0.6-beta", "v1.0.6\nkey=extra", "v01.0.6", "v1.0.7"):
            with self.assertRaises(SystemExit):
                ci.notes(tag)
        Path("CHANGELOG.md").write_text("## 1.0.6\n\n## 1.0.5\n- Old")
        with self.assertRaises(SystemExit):
            ci.notes("v1.0.6")

    def test_only_imported_dlls_are_counted(self):
        data = image() + b"WebView2Loader.dll\0VCRUNTIME140.dll\0"
        self.assertEqual(ci.imports(data), {"kernel32.dll"})
        ci.check_standalone(data)
        for dll in (b"WebView2Loader.dll", b"VCRUNTIME140.dll", b"vcruntime140_1.dll", b"msvcp140.dll"):
            with self.assertRaises(SystemExit):
                ci.check_standalone(image(dll))

    def test_malformed_imports_cannot_pass(self):
        for broken in (image()[:24], image()[:630], image()[:512] + bytes(512),
                       image()[:524] + bytes.fromhex("ffffffff") + image()[528:]):
            with self.assertRaises(SystemExit):
                ci.check_standalone(broken)

    def test_same_update_and_portable_executable(self):
        f = Path("target/release/smooth-desktop.exe")
        f.parent.mkdir(parents=True)
        f.write_bytes(image())
        for filename in ("README.md", "Restore-Windows.cmd", "LICENSE", "qa/TaskbarCheck.ps1",
                         "licenses/winrust/LICENSE-MIT", "licenses/winrust/LICENSE-APACHE"):
            Path(filename).parent.mkdir(exist_ok=True, parents=True)
            Path(filename).touch()
        result = subprocess.CompletedProcess([], 0, stdout=b"Smooth Desktop Personal 1.0.6\r\n")
        with patch.dict(os.environ, TAG="v1.0.6"), patch.object(ci, "notices", return_value="test"), \
                patch.object(subprocess, "CREATE_NO_WINDOW", 0, create=True), \
                patch.object(subprocess, "run", return_value=result):
            ci.package()
        with zipfile.ZipFile("out/SmoothDesktopPersonal-1.0.6-win64.zip") as archive:
            self.assertEqual(archive.read("SmoothDesktopPersonal/" + ci.EXE), f.read_bytes())
        for line in Path("out/SHA256SUMS.txt").read_text().splitlines():
            digest, name = line.split("  ")
            self.assertEqual(digest, hashlib.sha256((Path("out") / name).read_bytes()).hexdigest())


if __name__ == "__main__":
    unittest.main()
