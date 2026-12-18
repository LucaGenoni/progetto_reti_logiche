#!/bin/sh
# Builds the page in docs/: the WebAssembly simulator, the 2026 state chart,
# the VHDL sources the page reads its state names from, and a GHDL trace for
# the waveform section.
# docs/netlist-<design>.json comes from scripts/netlist.sh. Needs Rust with the wasm32-unknown-unknown target.
# Usage, from the repository root: sh scripts/web.sh
set -eu
cargo build --release --lib --target wasm32-unknown-unknown --manifest-path sim/Cargo.toml
cargo run --release --manifest-path sim/Cargo.toml --bin chart -- diagrams/ottimizzazione.json docs/state-chart-2026.svg
cp sim/target/wasm32-unknown-unknown/release/sim.wasm docs/sim.wasm
cp sim/tests/traces/2018/testbench4.txt docs/ghdl-testbench4.txt
mkdir -p docs/images
for n in 1 2 3 4; do cp "sim/tests/images/testbench$n.txt" docs/images/; done
cp sim/tests/large/testbenchextra1.txt docs/images/
cp "state chart ottimizzato.png" docs/state-chart.png
iconv -f latin1 -t utf-8 project_reti_logiche/project_reti_logiche.srcs/sources_1/new/project_reti_logiche.vhd > docs/project_reti_logiche.vhd
cp project_reti_logiche/project_reti_logiche.srcs/sources_1/new/ottimizzazione.vhd docs/ottimizzazione.vhd
