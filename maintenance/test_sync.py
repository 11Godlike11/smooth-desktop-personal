"""Offline tests. Git fixtures live only in a disposable temporary directory."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import sync

CODE = "crates/core/src/calc.rs"
BAR = "crates/platform/src/taskbar.rs"
TOOLS = "crates/files/src/look.rs"
CI = ".github/workflows/release.yml"
BASE = b"start\n1\n2\n3\n4\n5\n6\nend\n"
UPSTREAM = BASE.replace(b"start", b"upstream")


class SyncTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        location = patch.object(sync, "ROOT", Path(scratch.name))
        location.start()
        self.addCleanup(location.stop)
        sync.git("init", "-q", "-b", "main")
        sync.git("config", "user.name", "Local fixture")
        sync.git("config", "user.email", "fixture@example.invalid")
        sync.git("config", "core.autocrlf", "false")
        sync.git("config", "commit.gpgsign", "false")
        self.base = self.snapshot({k: BASE for k in [CODE, BAR, TOOLS, CI]})
        self.target = self.snapshot({k: UPSTREAM for k in [CODE, BAR, TOOLS, CI]})
        sync.git("switch", "-q", "-c", "sync/test", self.base)

    def snapshot(self, entries):
        for name, data in entries.items():
            path = sync.ROOT / name
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(data)
        sync.git("add", ".")
        sync.git("commit", "-qm", "fixture")
        return sync.line("rev-parse", "HEAD")

    def test_non_overlapping_three_way_preserves_personal_changes(self):
        self.snapshot({CODE: BASE.replace(b"end", b"personal")})
        before = sync.line("rev-parse", "HEAD")
        plan = sync.compare("smooth", self.base, self.target)
        self.assertEqual(plan["changes"]["three-way"], [CODE])
        self.assertEqual(plan["changes"]["personal"], [BAR])
        sync.stage(plan)
        self.assertEqual(sync.git("show", ":" + CODE), UPSTREAM.replace(b"end", b"personal"))
        self.assertEqual(sync.line("diff", "--cached", "--name-only"), CODE)
        self.assertEqual(sync.line("rev-parse", "HEAD"), before)

    def test_desktop_never_overwrites_smooth_or_ci(self):
        plan = sync.compare("desktop", self.base, self.target)
        self.assertIn(CODE, plan["changes"]["overlap"])
        self.assertIn(CI, plan["changes"]["manual"])
        sync.stage(plan)
        self.assertEqual(sync.line("diff", "--cached", "--name-only"), TOOLS)

    def test_conflict_does_not_modify_checkout(self):
        self.snapshot({CODE: BASE.replace(b"start", b"personal")})
        with self.assertRaises(sync.subprocess.CalledProcessError):
            sync.stage(sync.compare("smooth", self.base, self.target))
        self.assertFalse(sync.git("status", "--porcelain"))

    def test_rewritten_history_is_rejected(self):
        with self.assertRaises(sync.subprocess.CalledProcessError):
            sync.compare("smooth", self.target, self.base)

    def test_record_requires_stage_and_only_advances_one_pin(self):
        self.snapshot({sync.PINS: sync.json.dumps({"smooth": self.base, "desktop": self.base}).encode()})
        sync.git("update-ref", sync.REF + "smooth", self.target)
        with patch.object(sync.sys, "argv", ["sync.py", "record", "smooth", self.target, "--reviewed"]), patch.object(sync, "show"):
            with self.assertRaises(ValueError):
                sync.main()
            sync.stage(sync.compare("smooth", self.base, self.target))
            sync.main()
        pins = sync.json.loads(sync.git("show", ":" + sync.PINS))
        self.assertEqual(pins, {"smooth": self.target, "desktop": self.base})

    def test_main_cannot_be_staged(self):
        sync.git("switch", "-q", "main")
        self.snapshot({sync.PINS: sync.json.dumps({"smooth": self.base, "desktop": self.base}).encode()})
        with patch.object(sync.sys, "argv", ["sync.py", "stage", "smooth", self.target]):
            with self.assertRaisesRegex(ValueError, "integration branch"):
                sync.main()

    def test_non_source_changes_are_manual(self):
        for name in ["Cargo.toml", ".github/workflows/ci.yml", "Restore-Windows.cmd",
                     "crates/core/build.rs", "maintenance/upstreams.json", "crates/other/src/code.rs"]:
            self.assertEqual(sync.classify("smooth", name, None, ("100644", "1"), None), "manual")
        self.assertEqual(sync.classify("smooth", CODE, None, ("120000", "1"), None), "manual")


if __name__ == "__main__":
    unittest.main()
