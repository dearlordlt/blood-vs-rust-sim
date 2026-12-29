# Blood vs Rust: the galaxy test

The same galaxy, simulated twice: once in [Blood](https://github.com/anomalyco/blood) and once in Rust.
10 million people eat, work, have children, move house and die on 50,000 planets, while 50,000 ships trade
between them and lose cargo to pirates. Prices, famines and trade routes come out of the rules.

Both programs load the same file and must write **the same history, bit for bit**: `tools/check.sh` compares
a fingerprint of every person, planet and ship after every year. The rules are in [SPEC.md](SPEC.md).

## Result so far: a tie on speed

Time to simulate the large galaxy. Lower is better.

| | 1 thread, 4 years | 8 threads, 10 years | 16 threads, 10 years | 32 threads, 10 years |
|---|---|---|---|---|
| Blood | **3051 ms** | 1327 ms | **882 ms** | 1199 ms |
| Rust | 3068 ms | **1269 ms** | 890 ms | 986 ms |
| Rust, overflow checks on | 3205 ms | 1377 ms | 926 ms | **960 ms** |

- Up to 16 threads the difference between Blood and Rust is 5% or less, and their slowest and fastest runs overlap.
- Blood always stops on integer overflow. Rust only does in the third row, so that is the like-for-like
  comparison, and there Blood is 4 to 5% faster up to 16 threads.
- 1 to 16 threads ran on the fast cores only. With 32 threads, which adds the slow cores, both get slower,
  and Blood more so: its trade step takes 796 ms against Rust's 536 ms. I don't know why yet.
- Rust with the `mimalloc` allocator was 7 to 9% faster on this galaxy. The table uses the system allocator for both.

Smaller galaxies:

| | Small, 1 thread, 500 years | Medium, 16 threads, 50 years |
|---|---|---|
| Blood | **1297 ms** | 473 ms |
| Rust | 1328 ms | **465 ms** |
| Rust, overflow checks on | 1446 ms | 495 ms |

## Building

| | From nothing | After changing one rule |
|---|---|---|
| Check only, Blood | **0.08 s** | **0.02 s** |
| Check only, Rust | 1.23 s | 0.04 s |
| Debug build, Blood | **0.43 s** | 0.17 s |
| Debug build, Rust | 1.60 s | **0.08 s** |
| Release build, Blood | **0.73 s** | 0.48 s |
| Release build, Rust defaults | 1.86 s | **0.23 s** |
| Release build, Rust as benchmarked | 5.07 s | 3.42 s |

The Rust benchmarks use its slowest, most optimized settings (`lto = "fat"`, one codegen unit). In a quick test,
Rust's default release settings were about 3 to 4% slower to run. Rust's "from nothing" times include compiling
Rayon, its parallelism library. Blood has that in its standard library, which comes ready-made.

## Size

| | Blood | Rust |
|---|---|---|
| Memory, large galaxy, 16 threads | 438 MB | 436 MB |
| Program | 454 KB | 536 KB (426 KB stripped) |
| Lines of code | 598 | 721 |

Don't read much into the line counts: `rustfmt` spreads Rust code out. Before formatting it was 624 lines.

## What was different to write

- **Changing data inside an enum:** Rust edits a ship's state in place. Blood 0.0.26 has no way to do that that
  I found, so the state is taken out, changed and put back.
- **Filtering a list while editing it:** Rust has `retain_mut`. Blood's `retain` can only read, so the people loop
  keeps its own write position.
- **Sharing data between threads:** both refuse unsafe sharing at compile time. Blood needs no extra library.
- **Side effects:** a Blood function says in its signature if it touches files, the terminal or threads.

## Fair play

- Same algorithm, same data layout as far as the languages allow, and each language's usual style and standard library.
- Same CPU features for both (x86-64-v3) and the same system memory allocator.
- Runs take turns. The numbers are medians of 5 to 7 runs after a warm-up.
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

This is an everyday desktop, with a browser and other programs open during the tests. The 1 and 16 thread runs
were kept on the fast cores, the 8 thread runs used one thread per fast core, and the 32 thread runs used everything.

## Run it

Needs Rust, Blood, Clang 16+ and Python 3.

```sh
tools/build.sh                      # build both
tools/check.sh                      # same history?
tools/bench.py large 10 16          # galaxy, years, threads
tools/build_times.py                # clean and repeat builds
blood/galaxy-sim galaxies/small.txt 100 --check
rust/target/release/galaxy-sim galaxies/small.txt 100 --check
```

`CPUS=0-15 tools/bench.py ...` keeps the runs on those cores. `tools/make_galaxy.py STARS PLANETS PEOPLE SHIPS`
makes new galaxies.

| Galaxy | Stars | Planets | People | Ships |
|---|---|---|---|---|
| small | 200 | 1,000 | 100,000 | 500 |
| medium | 2,000 | 10,000 | 1 million | 5,000 |
| large | 10,000 | 50,000 | 10 million | 50,000 |

## Next

- States: taxes, colonies, wars and rebellions
- A viewer that replays both galaxies side by side at their measured speed
- The biggest galaxy each can simulate at one year per second
