// Loads sim.wasm, a gate-level simulator, once per design, and gives each
// instance its netlist: the circuit GHDL and Yosys synthesise from the VHDL.

const UNKNOWN = 0x80000000;
let modulePromise = null;

// The state names, in the order GHDL encodes them: the order of the VHDL type.
export function stateNames(vhdl) {
  const match = vhdl.match(/type\s+state_type\s+is\s*\(([^)]*)\)/i);
  if (!match) throw new Error("state_type not found in the VHDL source");
  return match[1].split(",").map((s) => s.trim()).filter(Boolean);
}

function compile() {
  if (!modulePromise) {
    modulePromise = WebAssembly.compileStreaming
      ? WebAssembly.compileStreaming(fetch("sim.wasm"))
      : fetch("sim.wasm").then((r) => r.arrayBuffer()).then((b) => WebAssembly.compile(b));
  }
  return modulePromise;
}

function readMessage(wasm) {
  return new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.message_ptr(), wasm.message_len()));
}

// design: { netlist, vhdl, wires: [[key, wire name], ...], signed: [keys] }
export async function loadDesign(design) {
  const [module, netlist, vhdl] = await Promise.all([
    compile(),
    fetch(design.netlist).then((r) => r.text()),
    fetch(design.vhdl).then((r) => r.text()),
  ]);
  const wasm = (await WebAssembly.instantiate(module)).exports;
  const encoder = new TextEncoder();
  const json = encoder.encode(netlist);
  const names = encoder.encode(design.wires.map(([, wire]) => wire).join(","));
  // Every call may grow the module's memory and detach memory.buffer, so
  // take the pointer first and the buffer after.
  const input = wasm.input(json.length + names.length);
  const view = new Uint8Array(wasm.memory.buffer, input, json.length + names.length);
  view.set(json);
  view.set(names, json.length);
  if (wasm.setup(json.length) !== design.wires.length) throw new Error(readMessage(wasm));
  return {
    ...design,
    wasm,
    widths: design.wires.map((_, i) => wasm.width(i)),
    states: stateNames(vhdl),
    cells: (netlist.match(/"type":/g) || []).length,
  };
}

// image: { columns, rows, threshold, pixels: Uint8Array, after }
export function memoryBytes(image) {
  const bytes = new Uint8Array(3 + image.pixels.length + 1);
  bytes.set([image.columns, image.rows, image.threshold]);
  bytes.set(image.pixels, 3);
  bytes[bytes.length - 1] = image.after;
  return bytes;
}

export function simulate(sim, image) {
  const { wasm } = sim;
  const bytes = memoryBytes(image);
  const imagePtr = wasm.image_ptr();
  new Uint8Array(wasm.memory.buffer, imagePtr, bytes.length).set(bytes);
  const edges = wasm.run(bytes.length);
  const tracePtr = wasm.trace_ptr();
  const raw = new Uint32Array(wasm.memory.buffer, tracePtr, edges * sim.wires.length).slice();
  const trace = { edges, raw, area: wasm.area(), expected: wasm.reference_area(bytes.length) };
  trace.reads = pixelReads(sim, trace, image);
  return trace;
}

// The wires at edge i, by key; null where a value is unknown.
export function edgeAt(sim, trace, i) {
  const edge = {};
  const n = sim.wires.length;
  sim.wires.forEach(([key], k) => {
    const v = trace.raw[i * n + k];
    if (v & UNKNOWN) {
      edge[key] = null;
    } else if (sim.signed?.includes(key) && v >= 2 ** (sim.widths[k] - 1)) {
      edge[key] = v - 2 ** sim.widths[k];
    } else {
      edge[key] = v;
    }
  });
  return edge;
}

// When each pixel was first read (edge index, or -1); how many edges had the
// RAM enabled for reading; how many distinct pixels were read, in all and up
// to each edge. Read from the ports only, so it works for any design.
function pixelReads(sim, trace, image) {
  const first = new Int32Array(image.pixels.length + 1).fill(-1);
  const upTo = new Uint32Array(trace.edges);
  let ram = 0;
  let distinct = 0;
  for (let i = 0; i < trace.edges; i++) {
    const e = edgeAt(sim, trace, i);
    if (e.en === 1 && e.we === 0 && e.address !== null) {
      ram += 1;
      const index = e.address - 5;
      if (index >= 0 && index < image.pixels.length && first[index] < 0) {
        first[index] = i;
        distinct += 1;
      }
    }
    upTo[i] = distinct;
  }
  return { first, ram, distinct, upTo };
}

// Parses a trace written by test_bench/trace_tb.vhd:
// "cycle en we address data done data_in", with U and - for undefined values.
export function parseGhdlTrace(text) {
  const bit = (s) => (s === "U" ? null : Number(s));
  const num = (s) => (s === "-" ? null : Number(s));
  return text.trim().split("\n").map((line) => {
    const [, en, we, address, data, done, dataIn] = line.trim().split(/\s+/);
    return { en: bit(en), we: bit(we), address: num(address), data: num(data), done: bit(done), dataIn: num(dataIn) };
  });
}
