#!/bin/sh
# Runs every 2018 testbench in test_bench/ with GHDL against each design, one
# testbench at a time (they all declare the same entity, project_tb).
# Usage, from the repository root (DESIGNS=2026 for one design only):
#   docker run --rm -v "$PWD:/w" -w /w ghdl/ghdl:6.1.0-mcode-ubuntu-24.04 sh scripts/simulate.sh
set -u
. scripts/designs.sh
FLAGS="--std=08 -fsynopsys"
failed=0
for design in $DESIGNS; do
  SRC=$(source_of "$design")
  for tb in test_bench/*.vhd; do
    # trace_tb.vhd is not a pass/fail test: scripts/traces.sh runs it.
    [ "$tb" = test_bench/trace_tb.vhd ] && continue
    work=$(mktemp -d)
    if ! ghdl -a $FLAGS --workdir="$work" "$SRC" "$tb"; then
      echo "$design $tb: analysis failed"; failed=1; continue
    fi
    out=$(ghdl --elab-run $FLAGS --workdir="$work" project_tb --stop-time=10ms 2>&1)
    if echo "$out" | grep -q "test passed"; then
      echo "$design $tb: passed"
    elif echo "$out" | grep -q "report note"; then
      # FSM_testbenchExtra1 has no assertion: it only prints the low byte of the area.
      echo "$design $tb: printed $(echo "$out" | grep -m1 -o 'report note): [0-9]*' | grep -o '[0-9]*$')"
    else
      echo "$design $tb: FAILED"; echo "$out" | head -5; failed=1
    fi
    rm -rf "$work"
  done
done
exit $failed
