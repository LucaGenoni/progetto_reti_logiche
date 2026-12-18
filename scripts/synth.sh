#!/bin/sh
# Synthesises each design for a Lattice iCE40 HX8K with open-source tools:
# GHDL reads the VHDL, Yosys synthesises it, nextpnr places and routes it.
# Reports go to build/<design>/.
# Usage, from the repository root:
#   docker run --rm -v "$PWD:/w" -w /w hdlc/ghdl:yosys sh scripts/synth.sh
#   docker run --rm -v "$PWD:/w" -w /w hdlc/nextpnr:ice40 sh scripts/synth.sh pnr
set -eu
. scripts/designs.sh
for design in $DESIGNS; do
  out="build/$design"
  mkdir -p "$out"
  if [ "${1:-synth}" = synth ]; then
    yosys -q -m ghdl -l "$out/synth.log" -p "
      ghdl --std=08 -fsynopsys $(source_of "$design") -e project_reti_logiche;
      synth_ice40 -top project_reti_logiche -json $out/project_reti_logiche.json;
      tee -q -o $out/stat.txt stat"
  else
    nextpnr-ice40 --hx8k --package ct256 --json "$out/project_reti_logiche.json" \
      --freq 50 --pcf-allow-unconstrained --asc "$out/project_reti_logiche.asc" \
      --log "$out/pnr.log" -q
    echo "$design: $(grep -m1 'ICESTORM_LC:' "$out/pnr.log" | tr -s ' \t' ' ') $(grep 'Max frequency' "$out/pnr.log" | tail -1 | grep -o '[0-9.]* MHz')"
  fi
done
