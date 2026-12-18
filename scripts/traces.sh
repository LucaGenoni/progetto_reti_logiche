#!/bin/sh
# Runs test_bench/trace_tb.vhd with GHDL on every image in sim/tests/images,
# for each design, and writes the traces to sim/tests/traces/<design>/.
# sim/tests/parity.rs checks the synthesised circuits against them.
# Usage, from the repository root:
#   docker run --rm -v "$PWD:/w" -w /w ghdl/ghdl:6.1.0-mcode-ubuntu-24.04 sh scripts/traces.sh
set -eu
. scripts/designs.sh
FLAGS="--std=08 -fsynopsys"
for design in $DESIGNS; do
  work=$(mktemp -d)
  ghdl -a $FLAGS --workdir="$work" "$(source_of "$design")" test_bench/trace_tb.vhd
  mkdir -p "sim/tests/traces/$design"
  for image in sim/tests/images/*.txt; do
    name=$(basename "$image")
    ghdl --elab-run $FLAGS --workdir="$work" trace_tb \
      -gimage_file="$image" -gtrace_file="sim/tests/traces/$design/$name" 2>&1 \
      | grep -o 'area [0-9]*' | sed "s|^|$design $name: |"
  done
  rm -rf "$work"
done
