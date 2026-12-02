#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo run --release -p bmap_task1 -- --config model.cfg --time 1000000 --seed 20260930 --initial-state 0 --output results --trace-limit 100
cargo run --release -p bmap_task2 -- --config model.cfg --time 1000000 --seed 20260930 --initial-state 0 --mu 1.0 --servers 3 --output results/task2 --trace-limit 100
cargo run --release -p bmap_task3 -- --config model.cfg --time 1000000 --seed 20260930 --initial-state 0 --mu 1.0 --servers 3 --output results/task3
