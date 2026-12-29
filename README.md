# Blood vs Rust: the galaxy test

The same galaxy, simulated twice: once in [Blood](https://github.com/anomalyco/blood) and once in Rust.
10 million people eat, work, have children, move house and die on 50,000 planets. 50,000 ships trade between them
and lose cargo to pirates. 200 states tax them, settle new worlds, go to war and fall apart in rebellions.

![Two maps of the same galaxy in the middle of the race, Blood in year 72 and Rust in year 68](viewer/race.png)

*The race viewer, with both sides at the speed they really ran on 16 threads. To watch it, download the repository and open
`viewer/index.html`.*

Both programs load the same file and must write **the same history, bit for bit**: `tools/check.sh` compares
a fingerprint of every person, planet, ship and state after every year. The rules are in [SPEC.md](SPEC.md).

## Result: a tie, with a small edge for Blood on many threads

Time to simulate the large galaxy. Lower is better.

| | 1 thread, 4 years | 8 threads, 10 years | 16 threads, 10 years | 32 threads, 10 years |
|---|---|---|---|---|
| Blood | **3170 ms** | **1239 ms** | **887 ms** | **820 ms** |
| Rust | 3171 ms | 1251 ms | 919 ms | 870 ms |
| Rust, overflow checks on | 3362 ms | 1323 ms | 974 ms | 891 ms |

- On 1 and 8 threads there is no real difference. On 16, Blood is about 3.5% faster, and its slowest run beat Rust's fastest.
- On 32 threads, which adds the slow cores, times jump around too much to name a winner: 734 to 902 ms for Blood and
  814 to 948 ms for Rust. In the 100-year race in the viewer, Rust won on 32 threads, 5.3 s to 6.0 s.
- Blood always stops on integer overflow. Rust only does in the third row, so that is the like-for-like
  comparison, and there Blood is 6 to 10% faster.

Smaller galaxies:

| | Small, 1 thread, 500 years | Medium, 16 threads, 50 years |
|---|---|---|
| Blood | 1491 ms | **385 ms** |
| Rust | **1488 ms** | 392 ms |
| Rust, overflow checks on | 1610 ms | 414 ms |

### The biggest galaxy at one year per second

| Threads | Blood | Rust |
|---|---|---|
| 1 | **12.2 million people** | 11.7 million |
| 16 | **65.7 million people**, 329,000 planets, 2.7 GB | 60.7 million, 304,000 planets, 2.6 GB |
| 32 | **63.2 million people** | 56.2 million |

Sizes were tried in steps of 4%, so a one-step gap, as on 1 thread, means little. This search ran Blood first and Rust second.
Repeated on 16 threads with alternating runs, Rust still passed at 60.7 million and Blood just missed at 65.7 million, with
0.98 to 0.99 years per second against Rust's 0.87 to 0.91.

### With a faster memory allocator

Both programs use the system's allocator by default. Loading `mimalloc` into both makes both faster:

| Large galaxy | Blood | Blood, mimalloc | Rust | Rust, mimalloc |
|---|---|---|---|---|
| 1 thread, 3 years | 2298 ms | 2241 ms | 2323 ms | **2186 ms** |
| 16 threads, 10 years | 857 ms | **808 ms** | 890 ms | **809 ms** |

It also explains most of Rust's gap in huge galaxies. With 61 million people, 4 years of the people step took Rust 778 ms and
Blood 639 ms. With `mimalloc` it took 439 and 416 ms.

## Building

| | From nothing | After changing one rule |
|---|---|---|
| Check only, Blood | **0.14 s** | **0.02 s** |
| Check only, Rust | 1.32 s | 0.06 s |
| Debug build, Blood | **0.78 s** | 0.24 s |
| Debug build, Rust | 1.81 s | **0.14 s** |
| Release build, Blood | **1.28 s** | 0.81 s |
| Release build, Rust defaults | 1.99 s | **0.31 s** |
| Release build, Rust as benchmarked | 5.41 s | 3.72 s |

The Rust benchmarks use its slowest, most optimized settings (`lto = "fat"`, one codegen unit). In a quick test before states were
added, Rust's default release settings were about 3 to 4% slower to run. Rust's "from nothing" times include compiling
Rayon, its parallelism library. Blood has that in its standard library, which comes ready-made.

## Testing after a change

A headline feature of Blood is that `blood test` skips tests whose result can't have changed. Both versions have the same 23 tests,
including one that runs a tiny galaxy for 50 years and expects the same fingerprint in both languages. `tools/retest.py` changes
one thing at a time and runs the tests again:

| Change | Blood reran | Time | Rust reran | Time | Tests that failed |
|---|---|---|---|---|---|
| Nothing | **1 of 23** | 0.37 s | 23 of 23 | **0.04 s** | 0 |
| A comment | **1 of 23** | 0.39 s | 23 of 23 | **0.12 s** | 0 |
| How fast people learn | **4 of 23** | 0.51 s | 23 of 23 | **0.12 s** | 1 |
| Bug: taxes are collected but not paid | **4 of 23** | 0.50 s | 23 of 23 | **0.18 s** | 2 |
| Bug: pirates take a third | **4 of 23** | 0.51 s | 23 of 23 | **0.15 s** | 2 |
| Bug: ships sell to the enemy | **4 of 23** | 0.52 s | 23 of 23 | **0.13 s** | 1 |
| Bug: capitals can rebel | **2 of 23** | 0.51 s | 23 of 23 | **0.13 s** | 1 |
| The dice, which nearly everything uses | 21 of 23 | 0.57 s | 23 of 23 | **0.16 s** | 2 |

- **The skipping works, and it is precise.** Each change reran only the tests it could affect, and every bug was still caught, by the same
  tests in both languages.
- **It doesn't save time here.** These tests take milliseconds, so rerunning them all costs Rust almost nothing, and Blood needs about
  0.4 to 0.5 seconds either way. It should pay off once the skipped tests would take longer than that. This project is too small to show it.
- **Tests that use Blood's task system are never skipped.** That is the one that always reruns, the 50-year history. So it pays to test
  the rules directly instead of through the parallel code.
- **Skipping doesn't replace good tests.** The 50-year history missed two of the four bugs. The small test for each rule caught them.

## Size

| | Blood | Rust |
|---|---|---|
| Memory, large galaxy, 16 threads | 441 MB | 438 MB |
| Program | 514 KB | 570 KB (453 KB stripped) |
| Code, without indentation or tests | 32.8 KB | 32.1 KB |
| Tests, without indentation | 9.5 KB | 9.9 KB |

Counted in lines, Rust looks longer (1244 against 994 without tests), but only because `rustfmt` spreads code out.

## What was different to write

- **Changing data inside an enum:** Rust edits a ship's course in place. Blood 0.0.26 has no way to do that that
  I found, so the course is taken out, changed and put back.
- **Filtering a list while editing it:** Rust has `retain_mut`. Blood's `retain` can only read, so the people loop
  keeps its own write position.
- **Borrowing:** Blood tracks loans without lifetime syntax. Rust needed an occasional copy or reordering to let two states
  or a state and its planets change together.
- **Sharing data between threads:** both refuse unsafe sharing at compile time. Blood needs no extra library.
- **Side effects:** a Blood function says in its signature if it touches files, the terminal or threads.
- **Compiler help:** Blood's checker caught a recorder that would have written into a throwaway copy, and said so clearly.

## Fair play

- Same algorithm, same data layout as far as the languages allow, and each language's usual style and standard library.
- Same CPU features for both (x86-64-v3) and the same system memory allocator.
- Runs take turns. The numbers are medians of 5 to 7 runs after a warm-up (3 runs for the size search and the viewer, 5 for
  `mimalloc`, 3 for its people step).
- Two mistakes of mine were fixed on the way. Rust's main thread handed its work to another thread at every step, which cost Rust time.
  And ships were split into chunks too big for a processor with fast and slow cores, which cost Blood the most: an earlier
  version of this page showed it 20% behind on 32 threads.
- The two standard priority queues differ inside: Blood's has four children per node, Rust's has two.
- Both versions were written by Claude, which has seen far more Rust than Blood.
- This is one program on one computer. Blood is pre-alpha and changes quickly.

## Test machine

| | |
|---|---|
| CPU | Intel Core i9-14900KF: 8 fast cores (up to 6.0 GHz, 2 threads each) and 16 slow cores (up to 4.4 GHz), 32 threads |
| Cache | 36 MB L3, 32 MB L2 in total |
| Memory | 128 GB DDR5 at 5600 MT/s, 4 modules |
| Board | MSI PRO Z790-P WIFI |
| Disk | WD Blue SN580 2 TB NVMe, btrfs |
| System | CachyOS, Linux 7.4.0-6-cachyos, glibc 2.44 |
| CPU settings | `intel_pstate`, `powersave` governor, `balance_performance`, turbo on |
| Memory pages | Transparent huge pages always on |
| Compilers | Blood 0.0.26, Rust 1.101.0, Clang 23.1.7 |

This is an everyday desktop, with a browser and other programs open during the tests. The 1, 4 and 16 thread runs
were kept on the fast cores, the 8 thread runs used one thread per fast core, and the 32 thread runs used everything.

## Run it

Needs Rust, Blood, Clang 16+ and Python 3.

```sh
tools/build.sh                      # build both
tools/check.sh                      # same history?
(cd blood && blood test)            # the rules, in Blood
(cd rust && cargo test)             # the same rules, in Rust
tools/retest.py                     # what gets retested after a change?
tools/bench.py large 10 16          # galaxy, years, threads
tools/limit.py 16                   # biggest galaxy at one year per second (takes minutes)
tools/build_times.py                # clean and repeat builds
tools/make_viewer.py > viewer/data.js   # record a new race (takes minutes)
blood/galaxy-sim galaxies/small.txt 100 --check
rust/target/release/galaxy-sim galaxies/small.txt 100 --check
```

`CPUS=0-15 tools/bench.py ...` keeps the runs on those cores. `tools/make_galaxy.py STARS PLANETS PEOPLE SHIPS STATES`
makes new galaxies.

| Galaxy | Stars | Planets | People | Ships | States |
|---|---|---|---|---|---|
| small | 200 | 1,000 | 100,000 | 500 | 8 |
| medium | 2,000 | 10,000 | 1 million | 5,000 | 50 |
| large | 10,000 | 50,000 | 10 million | 50,000 | 200 |
