#!/usr/bin/env python3
"""Compare upstream trees, stage a three-way patch, and record reviewed snapshots.

Only 'check' contacts GitHub. Nothing in this program commits, pushes, tags or releases.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PINS = "maintenance/upstreams.json"
SOURCES = {"smooth": "fursonek/smooth", "desktop": "laroping/smooth-desktop"}
OWNERS = {"smooth": {"compose", "core", "motion", "platform", "shapes", "shell"},
          "desktop": {"common", "files", "picker", "tasks"}}
# Explicit review even when Git could merge cleanly.
SENSITIVE = {
    "compose/src/glass.rs", "compose/src/painter.rs",
    "core/src/date.rs", "core/src/layout.rs", "core/src/tasks.rs",
    "shell/src/views/bar.rs", "shell/src/layout.rs", "shell/src/surface.rs", "shell/src/ui.rs", "shell/src/ui/start_logo.rs",
    "core/src/config.rs", "core/src/lib.rs", "core/src/release.rs", "core/src/stats.rs",
    "platform/src/desks.rs", "platform/src/keys.rs", "platform/src/taskbar.rs", "platform/src/util.rs", "platform/src/vault.rs",
    "shell/src/acts.rs", "shell/src/app.rs", "shell/src/guard.rs", "shell/src/input.rs",
    "shell/src/install.rs", "shell/src/main.rs", "shell/src/parts.rs", "shell/src/update.rs",
    "shell/src/state.rs", "shell/src/overlay.rs", "shell/src/views/switcher.rs", "shell/src/views/mod.rs",
    "shell/src/views/settings.rs", "shell/src/win.rs", "common/src/proc.rs", "common/src/lib.rs",
    "tasks/src/lib.rs", "files/src/lib.rs",
}
RISK = re.compile(r"/(?:permanent|shell_block|boost|classic|settings|install|launch|wrapper)(?:/|\.|$)")
REF = "refs/smooth-personal/upstream/"
AUTO = {"owned", "three-way"}


def git(*args, data=None, index=None):
    env = dict(os.environ, GIT_INDEX_FILE=str(index)) if index else None
    return subprocess.run(["git", *args], cwd=ROOT, input=data, env=env,
                          stdout=subprocess.PIPE, check=True).stdout


def line(*args):
    return git(*args).decode().strip()


def classify(source, path, old, new, ours):
    # A gitlink, symlink, mode change or unexpected name never belongs in an automatic patch.
    if not re.fullmatch(r"crates/[a-z0-9_-]+/src/[A-Za-z0-9_./-]+", path):
        return "manual"
    if any(obj and obj[0] != "100644" for obj in (old, new, ours)):
        return "manual"
    crate = path.split("/")[1]
    if crate not in OWNERS[source]:
        return "overlap" if crate in OWNERS["smooth"] else "manual"
    if path[7:] in SENSITIVE or RISK.search(path):
        return "personal"
    if not (path.endswith(".rs") or path.startswith("crates/core/src/lang/") and path.endswith(".txt")):
        return "manual"
    if ours == new:
        return "present"
    if ours == old:
        return "owned"
    # An add/add collision, a removal on either side or an upstream reintroduction needs review.
    return "three-way" if old and ours and new else "personal"


def tree(rev):
    entries = {}
    for record in git("ls-tree", "-rz", rev).split(b"\0"):
        if record:
            obj, path = record.split(b"\t", 1)
            mode, _, sha = obj.decode().split()
            entries[os.fsdecode(path)] = (mode, sha)
    return entries


def compare(source, base, target):
    if not all(re.fullmatch("[0-9a-f]{40}", sha) for sha in [base, target]):
        raise ValueError("Expected full commit IDs")
    git("merge-base", "--is-ancestor", base, target)
    old, new, ours = tree(base), tree(target), tree("HEAD")
    changes = {}
    for path in sorted(old.keys() | new.keys()):
        if old.get(path) != new.get(path):
            kind = classify(source, path, old.get(path), new.get(path), ours.get(path))
            changes.setdefault(kind, []).append(path)
    return dict(source=source, base=base, target=target, changes=changes,
                compare=f"https://github.com/{SOURCES[source]}/compare/{base}...{target}")


def fetch(source):
    git("fetch", "--no-recurse-submodules", "--no-tags", "--no-write-fetch-head",
        f"https://github.com/{SOURCES[source]}.git", "+HEAD:" + REF + source)


def report(source, pins):
    return compare(source, pins[source], line("rev-parse", "--verify", REF + source + "^{commit}"))


def show(plan):
    print(plan["source"], plan["base"], "->", plan["target"])
    if plan["base"] != plan["target"]:
        print(plan["compare"])
    for kind, paths in sorted(plan["changes"].items()):
        print(f"{kind} ({len(paths)})")
        for path in paths:
            print(" ", json.dumps(path, ensure_ascii=False))


def stage(plan):
    if git("status", "--porcelain", "--untracked-files=all"):
        raise ValueError("Start in a clean worktree, one source per commit.")
    paths = [p for k, group in plan["changes"].items() if k in AUTO for p in group]
    if not paths:
        return
    # Feed file names to Git in small batches to stay under Windows' command-line limit.
    diff = b"".join(git("--literal-pathspecs", "diff", "--no-ext-diff", "--no-textconv", "--binary",
                         "--full-index", "--no-renames", plan["base"], plan["target"], "--", *paths[i:i+50])
                    for i in range(0, len(paths), 50))
    # Detect conflicts on a disposable index before touching the checkout.
    with tempfile.TemporaryDirectory() as tmp:
        trial = Path(tmp) / "index"
        git("read-tree", "HEAD", index=trial)
        git("apply", "--3way", "--cached", "--quiet", "-", data=diff, index=trial)
        git("write-tree", index=trial)
        # A pathspec for an old file can also match a replacement directory.
        changed = git("diff", "--cached", "--name-only", "--no-renames", "-z", index=trial)
        if not {os.fsdecode(p) for p in changed.split(b"\0") if p} <= set(paths):
            raise ValueError("Patch includes an unapproved path. Review this update manually.")
    git("apply", "--3way", "--index", "--quiet", "-", data=diff)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)
    check = sub.add_parser("check", help="Fetch upstream HEADs and list every changed file")
    check.add_argument("--offline", action="store_true")
    check.add_argument("--json", action="store_true")
    for cmd in ("stage", "record"):
        p = sub.add_parser(cmd)
        p.add_argument("source", choices=SOURCES)
        p.add_argument("sha", help="Full target SHA from check")
        if cmd == "record":
            p.add_argument("--skip", action="append", default=[], metavar="PATH", help="Explicitly keep this local file unchanged")
            p.add_argument("--reviewed", action="store_true", required=True,
                           help="All changes reviewed, manually resolved where needed, tests passed")
    args = parser.parse_args()
    pins = json.loads((ROOT / PINS).read_bytes())
    if args.cmd == "check":
        if not args.offline:
            for source in SOURCES:
                fetch(source)
        plans = [report(source, pins) for source in SOURCES]
        if args.json:
            print(json.dumps(plans, indent=2))
        else:
            for plan in plans:
                show(plan)
        return

    branch = line("branch", "--show-current")
    if not branch or branch in ("main", "master", "codex/personal"):
        raise ValueError("Use a dedicated integration branch.")
    plan = report(args.source, pins)
    if args.sha != plan["target"] or args.sha == plan["base"]:
        raise ValueError("Expected a new SHA matching the last check.")
    show(plan)
    if args.cmd == "stage":
        stage(plan)
        print("Review manual, personal and overlap changes separately. Pins unchanged.")
        return

    if git("ls-files", "-u") or git("diff", "--name-only") or git("status", "--porcelain", "--", PINS):
        raise ValueError("Resolve conflicts and stage reviewed changes first. Do not edit pins by hand.")
    staged = set(os.fsdecode(v) for v in git("diff", "--cached", "--no-renames", "--name-only", "-z").split(b"\0"))
    expected = {p for k, group in plan["changes"].items() if k in AUTO for p in group}
    missing = expected - staged - set(args.skip)
    if missing:
        raise ValueError(f"Expected changes missing from index: {sorted(missing)}")
    git("diff", "--cached", "--check")
    pins[args.source] = args.sha
    (ROOT / PINS).write_bytes((json.dumps(pins, indent=2) + "\n").encode())
    git("add", "--", PINS)
    print("Pin staged. Review git diff --cached before committing.")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        print(f"Stopped: {exc}", file=sys.stderr)
        sys.exit(1)
