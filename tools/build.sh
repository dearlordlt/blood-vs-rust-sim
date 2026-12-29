#!/bin/sh
# Build both simulators, fully optimized, for the same CPU features (x86-64-v3).
set -eu
cd "$(dirname "$0")/.."
(cd rust && cargo build --release && cargo build --profile checked)
(cd blood && blood build -o galaxy-sim)
