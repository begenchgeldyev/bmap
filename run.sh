#!/bin/sh
set -eu
cargo run --release -- --config model.cfg --time 1000000 --seed 20260930 --initial-state 0 --output results --trace-limit 100
