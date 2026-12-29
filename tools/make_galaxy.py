#!/usr/bin/env python3
"""Make a galaxy file: make_galaxy.py STARS PLANETS PEOPLE SHIPS STATES [SEED] > galaxy.txt"""
import math
import random
import sys


def main():
    stars, planets, people, ships, states = map(int, sys.argv[1:6])
    seed = int(sys.argv[6]) if len(sys.argv) > 6 else 42
    rng = random.Random(seed)
    radius = 100 * math.sqrt(stars)

    # A two-armed spiral with some loose stars.
    pos = []
    for _ in range(stars):
        t = math.sqrt(rng.random())
        if rng.random() < 0.75:
            angle = t * 5 + rng.choice((0, math.pi)) + rng.gauss(0, 0.28)
        else:
            angle = rng.random() * 2 * math.pi
        pos.append((radius * t * math.cos(angle), radius * t * math.sin(angle)))

    # Lanes: each star to its 3 nearest, then join leftover islands.
    cell = 200
    grid = {}
    for i, (x, y) in enumerate(pos):
        grid.setdefault((int(x // cell), int(y // cell)), []).append(i)

    def dist(a, b):
        return math.hypot(pos[a][0] - pos[b][0], pos[a][1] - pos[b][1])

    def near(i, want, skip=lambda j: False):
        """The closest `want` other stars, leaving out those to skip."""
        cx, cy = int(pos[i][0] // cell), int(pos[i][1] // cell)
        r = 1
        while True:
            found = [j for gx in range(cx - r, cx + r + 1) for gy in range(cy - r, cy + r + 1)
                     for j in grid.get((gx, gy), ()) if j != i and not skip(j)]
            if sum(dist(i, j) <= r * cell for j in found) >= want or r * cell > 2 * radius:
                return sorted(found, key=lambda j: (dist(i, j), j))[:want]
            r += 1

    lanes = {(min(i, j), max(i, j)) for i in range(stars) for j in near(i, min(3, stars - 1))}
    parent = list(range(stars))

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for a, b in lanes:
        parent[root(a)] = root(b)
    while True:
        groups = {}
        for i in range(stars):
            groups.setdefault(root(i), []).append(i)
        if len(groups) == 1:
            break
        for group in sorted(groups.values(), key=lambda g: (len(g), g[0]))[:-1]:
            home = root(group[0])
            a, b = min(((i, j) for i in group for j in near(i, 1, lambda j: root(j) == home)),
                       key=lambda e: (dist(*e), e))
            lanes.add((min(a, b), max(a, b)))
            parent[home] = root(b)

    out = ["galaxy v2", f"seed {seed}", f"stars {stars}"]
    out += [f"{int(x + radius)} {int(y + radius)} {rng.choice((0, 0, 5, 10, 20, 60))}" for x, y in pos]
    out.append(f"lanes {len(lanes)}")
    out += [f"{a} {b} {min(4, 1 + int(dist(a, b) // 90))}" for a, b in sorted(lanes)]
    out.append(f"planets {planets}")
    weights = [rng.lognormvariate(0, 0.8) for _ in range(planets)]
    total = sum(weights)
    for w in weights:
        pop = max(10, int(people * w / total))
        rich = [rng.randint(8, 60), rng.randint(3, 30), rng.randint(3, 30), rng.randint(2, 20)]
        out.append(f"{rng.randrange(stars)} {pop * 2} {pop} " + " ".join(map(str, rich)))
    out += [f"ships {ships}", f"states {states}"]
    print("\n".join(out))


main()
