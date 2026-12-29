#!/usr/bin/env python3
"""Time clean builds and rebuilds after changing one rule (how often people switch jobs).

Works on copies, with an empty Blood cache. Crates must already be downloaded.
"""
import hashlib
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
QUICK_RELEASE = {"CARGO_PROFILE_RELEASE_LTO": "off", "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "16"}
JOBS = [  # name, language, command, extra environment
    ("Check only", "blood", ["blood", "check"], {}),
    ("Check only", "rust", ["cargo", "check", "--offline"], {}),
    ("Debug build", "blood", ["blood", "build", "--dev", "-o", "sim"], {}),
    ("Debug build", "rust", ["cargo", "build", "--offline"], {}),
    ("Release build", "blood", ["blood", "build", "-o", "sim"], {}),
    ("Release build", "rust", ["cargo", "build", "--release", "--offline"], QUICK_RELEASE),
    ("Release build, as benchmarked", "rust", ["cargo", "build", "--release", "--offline"], {}),
]
RULE = {"blood": ("people.blood", "roll(r, 1) < 100"), "rust": ("src/people.rs", "roll(1) < 100")}


def timed(cmd, cwd, env):
    start = time.perf_counter()
    done = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{cmd} failed:\n{done.stdout}{done.stderr}")
    return time.perf_counter() - start, done.stderr


def program(work, cmd):
    """A digest of the program a command builds, or None for a check."""
    if "check" in cmd:
        return None
    built = [work / "sim", work / "target/debug/galaxy-sim", work / "target/release/galaxy-sim"]
    return hashlib.sha256(next(p for p in built if p.exists()).read_bytes()).hexdigest()


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 5
    print("| Step | Language | From nothing | After one change |")
    print("|---|---|---|---|")
    for name, lang, cmd, extra in JOBS:
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp) / lang
            shutil.copytree(ROOT / lang, work, ignore=shutil.ignore_patterns("target", "galaxy-sim"))
            env = dict(os.environ, XDG_CACHE_HOME=f"{tmp}/cache", **extra)
            clean, _ = timed(cmd, work, env)
            seen = {program(work, cmd)}
            path, rule = RULE[lang]
            text = (work / path).read_text()
            assert text.count(rule) == 1
            again = []
            for i in range(runs):
                (work / path).write_text(text.replace(rule, rule.replace("100", str(101 + i))))
                took, log = timed(cmd, work, env)
                again.append(took)
                # A rebuild only counts if it really happened.
                if lang == "rust":
                    assert "galaxy-sim v" in log, f"cargo skipped a rebuild: {log}"
                if "check" not in cmd:
                    digest = program(work, cmd)
                    assert digest not in seen, "the program did not change"
                    seen.add(digest)
            if lang == "blood":
                assert any((Path(tmp) / "cache").iterdir()), "Blood did not use the empty cache"
        print(f"| {name} | {lang.title()} | {clean:.2f} s | {statistics.median(again):.2f} s |", flush=True)


main()
