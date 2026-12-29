# Working on the galaxy test

One simulation, written twice, in `blood/` and `rust/`. Both must write the same history, bit for bit.
`SPEC.md` holds the rules and `README.md` the results.

## Changing a rule

1. Change `SPEC.md`, `blood/` and `rust/` together. The files match: `people.blood` and `people.rs`, and so on.
2. Change or add the test for that rule in both languages, with the same name and the same numbers.
3. The test "fifty years of history never change" expects a fixed fingerprint. If the history was meant to change, run it in both
   languages and check that they print the same new number before you put it in both tests.
4. Finish with everything under "Before you commit".

Never make a mismatch go away by changing the expected number. Find out which side breaks `SPEC.md`.

## Before you commit

```sh
(cd blood && blood check && blood lint && blood test)
(cd rust && cargo fmt --check && cargo clippy --all-targets && cargo test)
tools/build.sh && tools/check.sh    # same history on 1, 4 and 16 threads, about a minute
```

## Blood

- Use the skill that comes with the installed compiler, `~/.blood/default/share/skill/SKILL.md`. The one on GitHub can be ahead of it.
- `blood test` skips tests whose result can't have changed. It never skips a test that uses `std.tasks`, so test the function for
  one planet, ship or state directly instead of going through the parallel code.
- Tests live in `*_tests.blood` next to the code. A `priv fn Type.method` can't be reached from there, but a plain `priv fn` can.

## Keeping the histories equal

- Whole numbers only, and division truncates toward zero.
- A parallel step may only change its own planet, ship or state. Anything that crosses between them runs in order.
- Dice come from `mix(turn_key ^ id)`, never from a shared random generator.

## Measuring

- Speed: `tools/bench.py`. Set `CPUS` to stay on the fast cores (`CPUS=0-15` on the machine in the README), and run nothing else meanwhile.
- If one language gets a speed-up that would work in the other, give it to both.
- After a change that affects speed or history, the numbers in `README.md` are out of date. Measure again or say so there.
- After a change that affects history, record the race again: `tools/make_viewer.py > viewer/data.js` (takes minutes).
