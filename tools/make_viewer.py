#!/usr/bin/env python3
"""Measure and record a race for the viewer: make_viewer.py [GALAXY] [YEARS] > viewer/data.js

Records the history once in each language (they must agree), then times every year without recording.
Each speed shown is the run with the middle total time out of three.
"""
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SIMS = {"Blood": "blood/galaxy-sim", "Rust": "rust/target/release/galaxy-sim"}
FAST_CORES = os.environ.get("CPUS")  # for thread counts up to 16
THREADS = ["4", "16", "32"]


def numbers(line):
    return [int(n) for n in re.findall(r"\d+", line)]


def read_map(path):
    """Star positions and the star of each planet."""
    lines = iter(path.read_text().splitlines())
    next(lines), next(lines)
    stars = [numbers(next(lines))[:2] for _ in range(numbers(next(lines))[0])]
    for _ in range(numbers(next(lines))[0]):
        next(lines)
    planets = [numbers(next(lines))[0] for _ in range(numbers(next(lines))[0])]
    return stars, planets


def record(galaxy, years):
    texts = []
    with tempfile.TemporaryDirectory() as tmp:
        for sim in SIMS.values():
            file = Path(tmp) / "record"
            subprocess.run([ROOT / sim, galaxy, years, "--record", file], check=True, capture_output=True)
            texts.append(file.read_text())
    if texts[0] != texts[1]:
        sys.exit("the recordings differ")
    return texts[0]


def pace(sim, galaxy, years, threads):
    env = dict(os.environ, RAYON_NUM_THREADS=threads, BLOOD_THREADS=threads)
    cmd = [ROOT / sim, galaxy, years, "--pace"]
    if FAST_CORES and int(threads) <= 16:
        cmd = ["taskset", "-c", FAST_CORES, *cmd]
    err = subprocess.run(cmd, env=env, check=True, capture_output=True, text=True).stderr
    return numbers(err.split("pace_us=")[1])


def main():
    name = sys.argv[1] if len(sys.argv) > 1 else "large"
    years = sys.argv[2] if len(sys.argv) > 2 else "100"
    path = ROOT / "galaxies" / f"{name}.txt"
    stars, planets = read_map(path)

    owner = [-1] * len(planets)
    here = [[] for _ in stars]
    for planet, star in enumerate(planets):
        here[star].append(planet)
    rulers = [-1] * len(stars)
    changes, stats, ships = [[]], [], {}
    touched = set()

    def settle():
        """A star belongs to whoever rules most of its planets."""
        for star in sorted(touched):
            count = Counter(owner[p] for p in here[star] if owner[p] >= 0)
            ruler = min(count, key=lambda o: (-count[o], o)) if count else -1
            if ruler != rulers[star]:
                rulers[star] = ruler
                changes[-1] += [star, ruler]
        touched.clear()

    for line in record(path, years).splitlines():
        kind, *rest = line.split()
        values = [int(v) for v in rest]
        if kind == "owner":
            owner[values[0]] = values[1]
            touched.add(planets[values[0]])
        elif kind == "ship":
            ships.setdefault(values[1], []).extend((values[0], values[2]))
        else:
            settle()
            if stats:
                stats[-1].append(len(set(owner) - {-1}))
            stats.append(values[1:])
            changes.append([])
    settle()
    stats[-1].append(len(set(owner) - {-1}))

    paces = {}
    for threads in THREADS:
        runs = {lang: [] for lang in SIMS}
        for _ in range(3):
            for lang, sim in SIMS.items():
                runs[lang].append(pace(sim, path, years, threads))
        paces[threads] = {lang: sorted(r, key=sum)[1] for lang, r in runs.items()}

    data = {"years": int(years), "stars": [n for xy in stars for n in xy], "changes": changes, "stats": stats,
            "ships": [ships[i] for i in sorted(ships)], "paces": paces}
    print("const RACE = " + json.dumps(data, separators=(",", ":")) + ";")


main()
