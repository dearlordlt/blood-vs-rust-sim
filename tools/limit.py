#!/usr/bin/env python3
"""Find the biggest galaxy each language simulates at one year per second: limit.py THREADS...

Sizes grow in steps of 4%, with everything in proportion to the large galaxy. A size passes if the median of
three runs simulates its first 5 years in 5 seconds. Set CPUS (such as CPUS=0-15) to stay on those cores.
"""
import functools
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

from bench import ROOT, run

SIMS = {"Blood": "blood/galaxy-sim", "Rust": "rust/target/release/galaxy-sim"}
YEARS = 5
STEP = 1.04


def main():
    with tempfile.TemporaryDirectory() as tmp:

        @functools.cache
        def galaxy(size):
            scale = STEP**size
            counts = [str(round(n * scale)) for n in (10_000, 50_000, 10_000_000, 50_000, 200)]
            path = Path(tmp) / f"{size}.txt"
            with path.open("w") as out:
                subprocess.run([sys.executable, ROOT / "tools/make_galaxy.py", *counts], stdout=out, check=True)
            return path

        def passes(sim, size, threads):
            runs = [run(sim, galaxy(size), str(YEARS), threads)[1] for _ in range(3)]
            took = statistics.median(r["sim"] for r in runs)
            print(f"  {sim} {threads} threads, {STEP**size:.2f}x large: {YEARS * 1000 / took:.2f} years/s", file=sys.stderr)
            return took <= YEARS * 1000, runs[0]["mb"]

        print("| Threads | Language | People | Planets | Ships | Memory |")
        print("|---|---|---|---|---|---|")
        for threads in sys.argv[1:]:
            for name, sim in SIMS.items():
                good, bad, memory = 0, 1, 0
                while True:  # double until it fails
                    ok, mb = passes(sim, bad, threads)
                    if not ok:
                        break
                    good, bad, memory = bad, bad * 2, mb
                while bad - good > 1:
                    middle = (good + bad) // 2
                    ok, mb = passes(sim, middle, threads)
                    if ok:
                        good, memory = middle, mb
                    else:
                        bad = middle
                scale = STEP**good
                print(f"| {threads} | {name} | {10 * scale:.1f} million | {round(50 * scale)},000 "
                      f"| {round(50 * scale)},000 | {memory / 1024:.1f} GB |", flush=True)


main()
