#!/usr/bin/env python3
"""Change one thing at a time and see which tests each language reruns, how long that takes and what fails.

Works on copies. Every change starts from a tested, unchanged copy, and times are the median of three copies.
"""
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BLOOD = ["blood", "--json", "test"]
RUST = ["cargo", "test", "--offline"]
# name, (Blood file, old, new), (Rust file, old, new)
CHANGES = [
    ("Nothing", None, None),
    ("A comment", ("galaxy", "/// SplitMix64: every", "/// SplitMix64, every"),
     ("galaxy", "/// SplitMix64: every", "/// SplitMix64, every")),
    ("How fast people learn", ("people", "p.skill + 5, 1000", "p.skill + 6, 1000"),
     ("people", "p.skill + 5).min(1000)", "p.skill + 6).min(1000)")),
    ("Bug: taxes are collected but not paid", ("people", "wealth += pay - due", "wealth += pay"),
     ("people", "wealth += pay - due", "wealth += pay")),
    ("Bug: pirates take a third", ("trade", "(ship.cargo + 1) / 2", "(ship.cargo + 1) / 3"),
     ("trade", "(self.cargo + 1) / 2", "(self.cargo + 1) / 3")),
    ("Bug: ships sell to the enemy", ("trade", "enemy != NOBODY { continue }", "enemy == NOBODY && false { continue }"),
     ("trade", "&& market.enemy != NOBODY", "&& market.enemy == NOBODY && false")),
    ("Bug: capitals can rebel", ("states", "|| states[old].capital == p.to_u32() {", "{"),
     ("states", "|| states[old as usize].capital == p as u32 {", "{")),
    ("The dice", ("galaxy", "z ^ (z >> 31)", "z ^ (z >> 32)"), ("galaxy", "z ^ (z >> 31)", "z ^ (z >> 32)")),
]


def test_blood(work, env):
    start = time.perf_counter()
    out = subprocess.run(BLOOD, cwd=work, env=env, capture_output=True, text=True).stdout
    took = time.perf_counter() - start
    choices = json.loads(out)["choices"]
    failed = [c["name"].split(".", 1)[1] for c in choices if c["observation"]["stop"] != "Complete"]
    return took, sum(not c["cached"] for c in choices), len(choices), failed


def test_rust(work, env):
    start = time.perf_counter()
    done = subprocess.run(RUST, cwd=work, env=env, capture_output=True, text=True)
    took = time.perf_counter() - start
    ran = re.findall(r"^test (\S+) \.\.\. (\w+)", done.stdout, re.M)
    if not ran:
        sys.exit(done.stderr)
    return took, len(ran), len(ran), [name.split("::")[-1] for name, result in ran if result != "ok"]


def try_change(lang, change, tmp):
    """Test an unchanged copy, change it, test again."""
    work = Path(tmp) / lang
    shutil.copytree(ROOT / lang, work, ignore=shutil.ignore_patterns("target", "galaxy-sim"))
    env = dict(os.environ, XDG_CACHE_HOME=f"{tmp}/cache")
    test = test_blood if lang == "blood" else test_rust
    _, ran, total, failed = test(work, env)
    assert ran == total and not failed, f"{lang}: the unchanged tests fail: {failed}"
    if change:
        name, old, new = change
        path = work / (f"{name}.blood" if lang == "blood" else f"src/{name}.rs")
        text = path.read_text()
        assert text.count(old) == 1, f"{path.name}: {old!r} appears {text.count(old)} times"
        path.write_text(text.replace(old, new))
    return test(work, env)


def main():
    print("| Change | Blood reran | Blood | Rust reran | Rust | Tests that failed |")
    print("|---|---|---|---|---|---|")
    for name, blood, rust in CHANGES:
        cells, fails = [], []
        for lang, change in (("blood", blood), ("rust", rust)):
            results = []
            for _ in range(3):
                with tempfile.TemporaryDirectory() as tmp:
                    results.append(try_change(lang, change, tmp))
            _, ran, total, failed = results[0]
            cells += [f"{ran} of {total}", f"{statistics.median(r[0] for r in results):.2f} s"]
            fails.append(failed)
        same = {re.sub(r"\W", "", f.lower().replace("_", "")) for f in fails[0]} == \
               {f.replace("_", "") for f in fails[1]}
        print(f"| {name} | {' | '.join(cells)} | {len(fails[0])}{'' if same or len(fails[0]) == len(fails[1]) else f' / {len(fails[1])}'} |", flush=True)
        print(f"  Blood: {fails[0]}\n  Rust: {fails[1]}", file=sys.stderr, flush=True)


main()
