#!/bin/sh
# Check that Rust and Blood write the same history, on one thread and on many.
set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
check() { # galaxy years
  for threads in 1 4 16; do
    RAYON_NUM_THREADS=$threads rust/target/checked/galaxy-sim "galaxies/$1.txt" "$2" --check > "$out/rust.$threads" 2>/dev/null
    BLOOD_THREADS=$threads blood/galaxy-sim "galaxies/$1.txt" "$2" --check > "$out/blood.$threads" 2>/dev/null
    for f in "$out/rust.$threads" "$out/blood.$threads"; do
      cmp "$out/rust.1" "$f" || { echo "$1: histories differ ($(basename "$f"))"; exit 1; }
    done
  done
  echo "$1: same history for $2 years: $(tail -n 1 "$out/rust.1")"
}
check small 500
check medium 100
check large 10
