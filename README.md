# Bounding-box area in VHDL

A hardware component, written in VHDL, that reads a grayscale image from RAM and computes the area of the smallest rectangle containing every pixel at or above a threshold. Final project for Logic Networks (Reti Logiche), Politecnico di Milano, 2017/18. Joint work with Matteo Formentin.

**[Try it in the browser](https://lucagenoni.github.io/progetto_reti_logiche/)**: draw an image, set a threshold and step through the clock edges of the synthesised circuit, for the 2018 design or for a 2026 rewrite, with a comparison of the two on the same image.

![State machine](state%20chart%20ottimizzato.png)

## Why this repository exists

This is the final project of the Logic Networks course (Reti Logiche) at Politecnico di Milano, as Matteo Formentin and Luca Genoni wrote it between February and March 2018. The repository is a demonstration: it shows that exam project working again eight years later, simulated, synthesised for a real FPGA and running in the browser, next to the same problem solved again in 2026.

The 2026 part was done in one evening in December 2026, building on what Luca has learned since 2018 and working with an AI coding assistant: the two bug fixes, the faster rewrite in `ottimizzazione.vhd`, the gate-level simulator and the web page. The 2018 code is left as it was apart from the three changes listed below, so that the two versions can be compared on the same images, clock edge by clock edge. If a term below is unfamiliar, the [glossary](#glossary) explains it.

## What it does

- Reads a 3-byte header from RAM addresses 2–4: number of columns, number of rows, threshold.
- Scans the pixels that follow, one byte each, row by row, and keeps the minimum and maximum row and column of the pixels whose value is greater than or equal to the threshold.
- Writes the area of the bounding rectangle as a 16-bit number: high byte at address 1, low byte at address 0.
- Writes 0 when the image is empty or no pixel reaches the threshold, and the area of the whole image when the threshold is 0. Then it raises `o_done` and waits for the next `i_start`. The component can process several images in a row without a reset.

## The 2026 rewrite

`ottimizzazione.vhd` is a second architecture for the same entity, written in 2026. It keeps the ports and the memory protocol, so the nine 2018 testbenches run on it unchanged and pass. Two ideas make it faster:

- **Pipelined reads.** A new address leaves on every clock edge and the byte comes back two edges later with a tag (row, column, address). One pixel per cycle instead of six to ten.
- **The four sides close in.** A forward scan from the first pixel finds the top row, a backward scan from the last pixel finds the bottom row, then columns from the left and from the right, only between those rows. Most pixels inside the rectangle are never read; with threshold 0 no pixel is read at all. When a scan hits, the reads in flight are dropped.

![2026 state machine](docs/state-chart-2026.svg)

The chart is drawn from the layout in `diagrams/ottimizzazione.json` by `sim/src/bin/chart.rs` (run by `scripts/web.sh`); `sim/tests/parity.rs` checks that every transition the circuit takes in simulation is an arrow in the chart, and that every arrow is taken.

| | 2018 | 2026 |
|---|---|---|
| Clock edges, 2018 testbench 4 | 1061 | 190 |
| Clock edges, 2018 testbench 3 | 1205 | 86 |
| Clock edges, 100 × 200 extra testbench | 120037 | 19732 |
| iCE40 logic cells (of 7680) | 741 | 1042 |
| Flip-flops | 193 | 309 |
| Maximum clock (nextpnr, target 50 MHz) | 82 MHz | 77 MHz |

The rewrite is larger: the tags, the extra address registers and the four sides cost about 300 logic cells. Its single multiplier, used for the address of the last pixel and for the area, takes 170 cells on its own. In the worst case, an image with no pixel above the threshold, it reads every pixel once, at one per cycle.

## Two bugs fixed in 2026

The 2018 read loop also read the byte after the last pixel, and an empty image after one with threshold 0 gave the old area. Both are fixed (`current_address < DIM - 1`; the empty image is checked before the threshold) and covered by tests.

## Run it

The design was built in Xilinx Vivado (`project_reti_logiche/project_reti_logiche.xpr`). It also simulates and synthesises with open-source tools, run through Docker from the root of the repository.

**Simulation** with [GHDL](https://github.com/ghdl/ghdl), every 2018 testbench against both designs (`DESIGNS=2018` or `DESIGNS=2026` for one only):

```sh
docker run --rm -v "$PWD:/w" -w /w ghdl/ghdl:6.1.0-mcode-ubuntu-24.04 sh scripts/simulate.sh
```

In December 2026 all nine testbenches pass with GHDL 6.1.0, for both designs. `FSM_testbenchExtra1.vhd` has no assertion: it prints the low byte of the result (152, the low byte of 408 for its 100 × 200 image).

**Synthesis** of both designs for a Lattice iCE40 HX8K with GHDL, [Yosys](https://github.com/YosysHQ/yosys) and [nextpnr](https://github.com/YosysHQ/nextpnr):

```sh
docker run --rm -v "$PWD:/w" -w /w hdlc/ghdl:yosys sh scripts/synth.sh
docker run --rm -v "$PWD:/w" -w /w hdlc/nextpnr:ice40 sh scripts/synth.sh pnr
```

Both meet timing at 50 MHz; the figures are in the table above and move slightly between runs of the placer. The pins are placed automatically: on a real board the component also needs a constraint file and a RAM. Reports go to `build/<design>/`.

**Web simulator.** Nothing in the page is a hand-written copy of a design. `scripts/netlist.sh` has GHDL and Yosys synthesise each VHDL file into a gate-level netlist (`docs/netlist-2018.json`, 1750 cells; `docs/netlist-2026.json`, 2173 cells). `sim/` is a gate-level simulator in Rust that loads any such Yosys netlist and evaluates it edge by edge with three-valued logic (0, 1, X); it is compiled to WebAssembly for the page in `docs/`, around a small bench that plays the RAM. `test_bench/trace_tb.vhd` records the ports at every edge while GHDL simulates the VHDL, and `sim/tests/parity.rs` checks, for each design, that the synthesised circuit shows the same values on every edge for 32 images (the 2018 testbenches, edge cases and seeded random images) and gives the area the specification asks for on 500 random images run one after another without a reset:

```sh
docker run --rm -v "$PWD:/w" -w /w hdlc/ghdl:yosys sh scripts/netlist.sh
docker run --rm -v "$PWD:/w" -w /w ghdl/ghdl:6.1.0-mcode-ubuntu-24.04 sh scripts/traces.sh
cargo test --manifest-path sim/Cargo.toml
sh scripts/web.sh
```

`scripts/web.sh` builds `docs/sim.wasm` (it needs the `wasm32-unknown-unknown` target) and copies the VHDL source, the images and one GHDL trace next to the page. Serve `docs/` with any static server to try it locally.

In 2018 Vivado accepted the reset written as a separate `if` before `if rising_edge(i_clk)`. GHDL's synthesis rejects that form, so in 2026 it became `if i_rst = '1' ... elsif rising_edge(i_clk)`. Together with the two bug fixes above, these are the only changes to the 2018 code.

## How it works

- `project_reti_logiche.vhd` is a single process with a 20-state machine (`START_WAIT` … `DONE_LOW`) and an asynchronous reset. The 2018 chart at the top of this page shows it; the green states were added when the design was optimised, to split the work into shorter steps.
- `WAIT_CLOCK_CICLE` is an empty state that gives the synchronous RAM one cycle to return the requested byte.
- Height, width and their product are computed in three separate states (`CALC_ALTEZZA`, `CALC_LUNGHEZZA`, `MOLT_ALTEZZA_LUNGHEZZA`), so that no single clock cycle carries the whole calculation.
- `test_bench/` holds the testbenches: four images with known areas (0, 21, 110 and 168 pixels), an extra case, and `*_delay.vhd` variants of the first four. Each one ends with `assert false ... severity failure`, so the message `Simulation Ended!, test passed` means success even though the simulator reports a failure.

## Glossary

- **VHDL**: a language for describing digital circuits. A VHDL file is not a program that runs on a processor: it describes hardware, which can be simulated or turned into a circuit.
- **Simulation**: running the VHDL description in software to see what every signal does over time, before any hardware exists.
- **Synthesis**: turning the VHDL into a circuit made of logic gates and flip-flops.
- **Netlist**: the result of synthesis, a list of the gates and flip-flops of a circuit and of the wires between them. `docs/netlist-*.json` are the two netlists the web page simulates.
- **GHDL**: an open-source VHDL simulator. With its Yosys plugin it also reads VHDL for synthesis.
- **Yosys**: an open-source synthesis tool.
- **nextpnr**: an open-source place-and-route tool. It decides where each piece of the netlist goes on a given FPGA and how to wire it, and reports the highest clock frequency the result can run at.
- **Vivado**: the design suite from Xilinx (now AMD) used in the course in 2018.
- **FPGA**: a chip whose logic can be configured after it is made, so a design can run on real hardware without manufacturing a chip for it.
- **iCE40 HX8K**: a small Lattice FPGA that open-source tools support from start to finish, with 7680 logic cells.
- **Logic cell**: the basic block of an FPGA. On the iCE40 it is a small lookup table with four inputs, which can compute any function of them, plus a flip-flop.
- **ASIC**: a chip manufactured for one design. This repository stops at the FPGA.
- **Clock, rising edge**: the clock is a signal that ticks at a fixed rate; the circuit moves one step on each rising edge. On the web page, one "edge" is one of those steps.
- **Flip-flop, register**: a flip-flop stores one bit and changes only on a clock edge; a register is a group of flip-flops holding a number.
- **State machine**: a circuit that is always in one of a fixed set of states and moves from one to another on each clock edge. The two charts in this README show the states of the two versions.
- **Testbench**: VHDL that exists only in simulation. It feeds the component its inputs, here a RAM holding an image, and checks the outputs.
- **Waveform**: a plot of signals over time, one column per clock edge, as on the web page.
- **Synchronous RAM**: memory that answers one clock edge after it receives an address.
- **Pipeline**: starting the next operation before the previous one has finished. The 2026 version sends a new address on every edge while earlier reads are still on their way back.
- **Bounding box**: the smallest rectangle containing every pixel of interest. Its area is what the component computes.
- **U and X**: U is the VHDL value of a signal that has not been assigned yet; X is an unknown value in the gate-level simulation. The page shows both as U.
- **WebAssembly**: a format that lets compiled code, here Rust, run in the browser at close to native speed.
- **Docker**: runs each tool in a container, so nothing has to be installed to reproduce the results.

## Status

Course project, 2018, kept as a snapshot. The comments and the report (`report reti logiche.docx`) are in Italian. In 2026 the reset was fixed for open-source synthesis, two bugs were fixed, and the rewrite in `ottimizzazione.vhd`, the scripts, the trace testbench, the gate-level simulator and the web page were added.

## Credits

Matteo Formentin and Luca Genoni. The original repository, with the full history, is [MatteoFormentin/progetto_reti_logiche](https://github.com/MatteoFormentin/progetto_reti_logiche). This copy drops the files generated by Vivado and the course material, and the student ID numbers from the file header.

## License

All rights reserved. The code is published for reference.
