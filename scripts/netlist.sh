#!/bin/sh
# Synthesises each design into a generic gate-level netlist for the simulator
# in sim/ and the web page: GHDL reads the VHDL, Yosys maps it to its internal
# gates and flip-flops and writes docs/netlist-<design>.json. `-nofsm` keeps
# the state register as GHDL encodes it (the position of each state in the
# VHDL type).
# Usage, from the repository root:
#   docker run --rm -v "$PWD:/w" -w /w hdlc/ghdl:yosys sh scripts/netlist.sh
set -eu
. scripts/designs.sh
mkdir -p build
for design in $DESIGNS; do
  yosys -q -m ghdl -p "
    ghdl --std=08 -fsynopsys $(source_of "$design") -e project_reti_logiche;
    synth -flatten -nofsm -top project_reti_logiche;
    opt_clean -purge;
    attrmap -remove src;
    write_json docs/netlist-$design.json;
    tee -q -o build/netlist-$design.txt stat"
  echo "$design: $(grep -m1 -E '^ +[0-9]+ +cells$' "build/netlist-$design.txt" | tr -s ' ')"
done
