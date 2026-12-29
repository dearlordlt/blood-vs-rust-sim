#!/usr/bin/env python3
"""Time both simulators: bench.py GALAXY YEARS THREADS [RUNS]

Runs take turns, so heat and background noise hit everyone alike. On Linux, set CPUS (such as
CPUS=0-15) to stay on those cores. Prints the median and the fastest-slowest range.
"""
import os
import re
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SIMS = {
    "Blood": "blood/galaxy-sim",
    "Rust, overflow checks": "rust/target/checked/galaxy-sim",
    "Rust": "rust/target/release/galaxy-sim",
}


def run(path, galaxy, years, threads):
    env = dict(os.environ, RAYON_NUM_THREADS=threads, BLOOD_THREADS=threads)
    cmd = [str(ROOT / path), str(galaxy), years]
    if "CPUS" in os.environ:
        cmd = ["taskset", "-c", os.environ["CPUS"], *cmd]
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        child = subprocess.Popen(cmd, env=env, stdout=out, stderr=err)
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            sys.exit(f"{path} failed")
        out.seek(0)
        err.seek(0)
        times = {k: int(v) for k, v in re.findall(r"(\w+)_ms=(\d+)", err.read().decode())}
        return out.read(), times | {"mb": usage.ru_maxrss // 1024}


def main():
    galaxy, years, threads = sys.argv[1:4]
    runs = int(sys.argv[4]) if len(sys.argv) > 4 else 7
    results = {name: [] for name in SIMS}
    histories = set()
    for i in range(runs + 1):
        for name, path in SIMS.items():
            history, times = run(path, ROOT / "galaxies" / f"{galaxy}.txt", years, threads)
            histories.add(history)
            if i:  # the first round only warms up
                results[name].append(times)
    if len(histories) != 1:
        sys.exit("the histories differ")

    print(f"{galaxy}, {years} years, {threads} thread(s), median of {runs}")
    print("| | Simulate | Range | People | Movers | Trade | States | Load | Memory |")
    print("|---|---|---|---|---|---|---|---|---|")
    for name, rows in results.items():
        mid = {k: round(statistics.median(r[k] for r in rows)) for k in rows[0]}
        sims = [r["sim"] for r in rows]
        print(f"| {name} | {mid['sim']} ms | {min(sims)}-{max(sims)} | {mid['people']} ms | {mid['arrive']} ms "
              f"| {mid['trade']} ms | {mid['states']} ms | {mid['load']} ms | {mid['mb']} MB |")


if __name__ == "__main__":
    main()
