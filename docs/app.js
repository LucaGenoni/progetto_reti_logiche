// Wires the page together: the two designs simulated by sim.wasm, the image
// editor, the state chart, the port values, the comparison and the waveforms.

import { loadDesign, simulate, edgeAt, parseGhdlTrace } from "./sim.js";
import { drawWave, PORT_ROWS } from "./wave.js";
import { Grid } from "./grid.js";

const PORT_WIRES = [
  ["state", "state"],
  ["en", "o_en"], ["we", "o_we"], ["address", "o_address"], ["data", "o_data"],
  ["done", "o_done"], ["dataIn", "i_data"],
];

// Boxes of the 2018 states in state-chart.png (2198 × 1387): x, y, width, height.
const CHART = { width: 2198, height: 1387 };
const BOXES = {
  START_WAIT: [994, 20, 199, 103], AUMENTA_INDIRIZZO: [994, 264, 199, 148],
  WAIT_CLOCK_CICLE: [994, 452, 199, 63], LETTURA_BYTE: [993, 552, 197, 81],
  CALC_DIM: [1559, 556, 128, 103], CALC_COLONNA: [673, 556, 160, 63],
  CALC_RIGA: [353, 556, 160, 63], CHECK_PIXEL: [98, 416, 194, 103],
  CHECK_X_MIN: [113, 200, 160, 63], CHECK_X_MAX: [341, 200, 160, 63],
  CHECK_Y_MIN: [567, 199, 137, 64], CHECK_Y_MAX: [775, 200, 144, 63],
  CALC_AREA: [994, 722, 196, 127], CALC_ALTEZZA: [453, 726, 219, 63],
  CALC_LUNGHEZZA: [55, 728, 219, 63], MOLT_ALTEZZA_LUNGHEZZA: [21, 956, 291, 63],
  MSB_WRITE: [993, 956, 195, 63], LSB_WRITE: [993, 1074, 195, 63],
  DONE_HIGH: [994, 1192, 194, 63], DONE_LOW: [992, 1308, 192, 63],
};

const known = (...values) => values.every((v) => v !== null && v !== undefined);

// What each design exposes to the page: its netlist, its VHDL, the wires to
// watch and how to read the rectangle out of them.
const DESIGNS = {
  2018: {
    title: "2018, as submitted",
    netlist: "netlist-2018.json",
    vhdl: "project_reti_logiche.vhd",
    wires: [...PORT_WIRES, ["row", ":5.curr_riga"], ["column", ":5.curr_colonna"],
      ["xMin", ":5.x_min"], ["xMax", ":5.x_max"], ["yMin", ":5.y_min"], ["yMax", ":5.y_max"]],
    signed: ["row", "column"],
    chart: true,
    shape(e) {
      const found = known(e.xMin, e.xMax, e.yMin, e.yMax) && e.xMin <= e.xMax && e.yMin <= e.yMax;
      return { rect: found ? { r0: e.xMin, r1: e.xMax, c0: e.yMin, c1: e.yMax } : null, sides: null };
    },
    extra(e) {
      return [["row", e.row], ["column", e.column],
        ["rows found", known(e.xMin, e.xMax) && e.xMin <= e.xMax ? `${e.xMin}–${e.xMax}` : "none yet"],
        ["columns found", known(e.yMin, e.yMax) && e.yMin <= e.yMax ? `${e.yMin}–${e.yMax}` : "none yet"]];
    },
  },
  2026: {
    title: "2026, ottimizzazione.vhd",
    netlist: "netlist-2026.json",
    svg: "state-chart-2026.svg",
    vhdl: "ottimizzazione.vhd",
    wires: [...PORT_WIRES, ["row", "row"], ["column", "col"],
      ["top", "top"], ["bottom", "bottom"], ["left", "left_col"], ["right", "right_col"]],
    signed: [],
    chart: false,
    // A side is final once the scan for it is over, or once the circuit has
    // finished and gone back to IDLE.
    shape(e, sim, edgeIndex) {
      const finished = edgeIndex > 0 && sim.states[e.state] === "IDLE";
      const after = (name) => e.state !== null && (finished || e.state > sim.states.indexOf(name));
      const sides = {
        top: after("SCAN_TOP") && known(e.top) ? e.top : null,
        bottom: after("SCAN_BOTTOM") && known(e.bottom) ? e.bottom : null,
        left: after("SCAN_LEFT") && known(e.left) ? e.left : null,
        right: after("SCAN_RIGHT") && known(e.right) ? e.right : null,
      };
      const all = known(sides.top, sides.bottom, sides.left, sides.right);
      return { rect: all ? { r0: sides.top, r1: sides.bottom, c0: sides.left, c1: sides.right } : null, sides };
    },
    extra(e, sim, edgeIndex) {
      const { sides } = this.shape(e, sim, edgeIndex);
      const show = (v) => (v === null ? "not yet" : String(v));
      return [["next row", e.row], ["next column", e.column],
        ["top", show(sides.top)], ["bottom", show(sides.bottom)],
        ["left", show(sides.left)], ["right", show(sides.right)]];
    },
  },
};

const $ = (id) => document.getElementById(id);
const ui = {
  preset: $("preset"), columns: $("columns"), rows: $("rows"), threshold: $("threshold"),
  brush: $("brush"), brushValue: $("brush-value"), after: $("after"),
  chartFrame: $("chart-frame"), chartCaption: $("chart-caption"), chartSvg: $("chart-svg"),
  highlight: $("highlight"), ports: $("ports"), result: $("result"), compare: $("compare"),
  cursor: $("cursor"), cursorValue: $("cursor-value"), play: $("play"), speed: $("speed"),
  waveLive: $("wave-live"), waveGhdl: $("wave-ghdl"),
  lab: document.querySelector(".lab"), grid: $("grid"), machinePanel: $("machine-panel"),
  chartFull: $("chart-full"),
  led: $("clock-led"), toolbarState: $("toolbar-state"),
};

const sims = {};
let current = "2018";
let image = { columns: 0, rows: 0, threshold: 1, pixels: new Uint8Array(0), after: 0 };
let traces = {};
let cursor = 0;
let playing = false;


const paint = (index, erase) => {
  const value = erase ? 0 : Number(ui.brush.value);
  if (image.pixels[index] === value) return;
  image.pixels[index] = value;
  rerun({ keepEnd: true });
};
const grid = new Grid($("grid"), paint);

const sim = () => sims[current];
const trace = () => traces[current];
const lastEdge = () => trace().edges - 1;

function clampByte(input) {
  const n = Math.max(0, Math.min(255, Math.round(Number(input.value) || 0)));
  input.value = n;
  return n;
}

function parseImage(text) {
  const bytes = text.trim().split(/\s+/).map(Number);
  const [columns, rows, threshold] = bytes;
  const pixels = new Uint8Array(columns * rows);
  pixels.set(bytes.slice(3, 3 + pixels.length));
  return { columns, rows, threshold, pixels, after: bytes[3 + pixels.length] ?? 0 };
}

function randomImage(columns, rows) {
  const pixels = new Uint8Array(columns * rows);
  const r0 = Math.floor(Math.random() * rows * 0.6);
  const c0 = Math.floor(Math.random() * columns * 0.6);
  const r1 = r0 + 1 + Math.floor(Math.random() * (rows - r0 - 1));
  const c1 = c0 + 1 + Math.floor(Math.random() * (columns - c0 - 1));
  for (let i = 0; i < pixels.length; i++) {
    const r = Math.floor(i / columns);
    const c = i % columns;
    const inside = r >= r0 && r <= r1 && c >= c0 && c <= c1;
    pixels[i] = inside && Math.random() < 0.35 ? 120 + Math.floor(Math.random() * 136) : Math.floor(Math.random() * 60);
  }
  return { columns, rows, threshold: 100, pixels, after: 0 };
}

async function loadPreset(name) {
  if (name === "random") return randomImage(16, 12);
  if (name === "blank") return { columns: 12, rows: 8, threshold: 128, pixels: new Uint8Array(96), after: 0 };
  const response = await fetch(`images/${name}.txt`);
  return parseImage(await response.text());
}

function showImageFields() {
  ui.columns.value = image.columns;
  ui.rows.value = image.rows;
  ui.threshold.value = image.threshold;
  ui.after.value = image.after;
}

function resize(columns, rows) {
  const pixels = new Uint8Array(columns * rows);
  for (let r = 0; r < Math.min(rows, image.rows); r++) {
    for (let c = 0; c < Math.min(columns, image.columns); c++) {
      pixels[r * columns + c] = image.pixels[r * image.columns + c];
    }
  }
  image = { ...image, columns, rows, pixels };
}

// Runs both designs on the image: the shown one for the controls, both for
// the comparison.
function rerun({ keepEnd = false } = {}) {
  traces = Object.fromEntries(Object.entries(sims).map(([k, s]) => [k, simulate(s, image)]));
  ui.cursor.max = lastEdge();
  cursor = keepEnd ? lastEdge() : 0;
  showCompare();
  show();
}

const bitText = (b) => (b === null ? "U" : String(b));
const numText = (n) => (n === null || n === undefined ? "U" : String(n));

function showPorts(edge) {
  const s = sim();
  const stateName = edge.state === null ? "unknown (U)" : s.states[edge.state] ?? `code ${edge.state}`;
  const items = [
    ["state", stateName, "state"],
    ["o_en", bitText(edge.en)], ["o_we", bitText(edge.we)],
    ["o_address", numText(edge.address)], ["i_data", numText(edge.dataIn)],
    ["o_data", numText(edge.data)], ["o_done", bitText(edge.done)],
    ...DESIGNS[current].extra(edge, s, cursor).map(([k, v]) => [k, typeof v === "string" ? v : numText(v)]),
  ];
  ui.ports.replaceChildren(...items.map(([name, value, cls]) => {
    const div = document.createElement("div");
    if (cls) div.className = cls;
    const dt = document.createElement("dt");
    dt.textContent = name;
    const dd = document.createElement("dd");
    dd.textContent = value;
    div.append(dt, dd);
    return div;
  }));
}

function showState(edge) {
  const s = sim();
  const name = edge.state === null ? null : s.states[edge.state];
  if (DESIGNS[current].chart) {
    const box = name ? BOXES[name] : null;
    ui.highlight.hidden = !box;
    if (!box) return;
    const [x, y, w, h] = box;
    const pad = 6;
    Object.assign(ui.highlight.style, {
      left: `${((x - pad) / CHART.width) * 100}%`,
      top: `${((y - pad) / CHART.height) * 100}%`,
      width: `${((w + 2 * pad) / CHART.width) * 100}%`,
      height: `${((h + 2 * pad) / CHART.height) * 100}%`,
    });
  } else {
    for (const node of ui.chartSvg.querySelectorAll("g.node")) node.classList.toggle("on", node.id === name);
  }
}

function showChartKind() {
  const d = DESIGNS[current];
  ui.chartFrame.hidden = !d.chart;
  ui.chartSvg.hidden = d.chart;
  ui.chartFull.href = d.chart ? "state-chart.png" : d.svg;
  ui.chartCaption.textContent = d.chart ? "2018 state chart (in Italian)." : "2026 state chart.";
}

// The 2026 chart is an SVG whose nodes carry the state names as ids, so the
// page highlights them directly.
async function loadSvgChart() {
  const text = await fetch(DESIGNS[2026].svg).then((r) => r.text());
  const doc = new DOMParser().parseFromString(text, "image/svg+xml");
  const svg = doc.documentElement;
  svg.removeAttribute("width");
  svg.removeAttribute("height");
  svg.setAttribute("role", "img");
  svg.setAttribute("aria-label", "State chart of the 2026 rewrite: fifteen states from IDLE to DONE_LOW.");
  ui.chartSvg.replaceChildren(document.importNode(svg, true));
}

function showCompare() {
  const rows = Object.entries(traces).map(([k, t]) => {
    const pixels = image.pixels.length;
    return `<tr><th scope="row">${DESIGNS[k].title}</th><td>${t.edges}</td><td>${t.reads.ram}</td><td>${t.reads.distinct} of ${pixels}</td><td>${t.area}</td></tr>`;
  });
  const a = traces[2018];
  const b = traces[2026];
  const ratio = a && b && b.edges > 0 ? (a.edges / b.edges).toFixed(1) : "–";
  ui.compare.innerHTML = `<table><thead><tr><th></th><th scope="col">Clock edges</th><th scope="col">Edges reading the RAM</th><th scope="col">Pixels read</th><th scope="col">Area</th></tr></thead><tbody>${rows.join("")}</tbody></table>
    <p>2026: ${ratio}× fewer clock edges.</p>`;
}

function showResult() {
  const { area, expected, edges } = trace();
  const parts = [`Area <strong>${area}</strong>, ${edges} clock edges.`];
  if (area !== expected) parts.push(`<span class="warn">Expected ${expected}.</span>`);
  ui.result.innerHTML = parts.join(" ");
}

function showLiveWave(canvas, s, t, at) {
  const width = canvas.clientWidth || 600;
  const step = 16;
  const visible = Math.max(8, Math.floor((width - 100) / step));
  const first = Math.max(0, Math.min(at - Math.floor(visible * 0.7), t.edges - visible));
  const count = Math.min(visible, t.edges - first);
  const edges = Array.from({ length: count }, (_, i) => edgeAt(s, t, first + i));
  drawWave(canvas, { rows: PORT_ROWS, edges, first, step, width, marker: at });
}

const stateLabel = (s, t, at) => {
  const e = edgeAt(s, t, at);
  return e.state === null ? "U" : s.states[e.state];
};

function show() {
  ui.cursor.value = cursor;
  ui.cursorValue.value = `${cursor} / ${lastEdge()}`;
  // The clock flips on every edge, like the clk row of the waveform.
  ui.led.classList.toggle("high", cursor % 2 === 1);
  ui.toolbarState.value = stateLabel(sim(), trace(), cursor);
  const t = trace();
  const edge = edgeAt(sim(), t, cursor);
  const shape = DESIGNS[current].shape(edge, sim(), cursor);
  grid.draw(image, { address: edge.address, ...shape, read: t.reads.first, cursor });
  showState(edge);
  showPorts(edge);
  showLiveWave(ui.waveLive, sim(), t, cursor);
  showResult();
}

function setPlaying(on) {
  playing = on && Boolean(trace());
  ui.play.textContent = playing ? "Pause" : "Play";
  if (!playing) return;
  if (cursor >= lastEdge()) cursor = 0;
  let last = performance.now();
  let carry = 0;
  const tick = (now) => {
    if (!playing) return;
    carry += ((now - last) / 1000) * Number(ui.speed.value);
    last = now;
    const advance = Math.floor(carry);
    if (advance > 0) {
      carry -= advance;
      cursor = Math.min(lastEdge(), cursor + advance);
      show();
      if (cursor === lastEdge()) {
        setPlaying(false);
        return;
      }
    }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}

function moveTo(n) {
  setPlaying(false);
  cursor = Math.max(0, Math.min(lastEdge(), n));
  show();
}

function selectDesign(name) {
  setPlaying(false);
  current = name;
  showChartKind();
  ui.cursor.max = lastEdge();
  cursor = 0;
  show();
}

function wireControls() {
  ui.preset.addEventListener("change", async () => {
    setPlaying(false);
    image = await loadPreset(ui.preset.value);
    showImageFields();
    rerun();
  });
  ui.columns.addEventListener("change", () => { resize(clampByte(ui.columns), image.rows); rerun(); });
  ui.rows.addEventListener("change", () => { resize(image.columns, clampByte(ui.rows)); rerun(); });
  ui.threshold.addEventListener("change", () => { image.threshold = clampByte(ui.threshold); rerun({ keepEnd: true }); });
  ui.after.addEventListener("change", () => { image.after = clampByte(ui.after); rerun({ keepEnd: true }); });
  ui.brush.addEventListener("input", () => { ui.brushValue.value = ui.brush.value; });
  ui.cursor.addEventListener("input", () => moveTo(Number(ui.cursor.value)));
  $("first").addEventListener("click", () => moveTo(0));
  $("back").addEventListener("click", () => moveTo(cursor - 1));
  $("step").addEventListener("click", () => moveTo(cursor + 1));
  $("last").addEventListener("click", () => moveTo(lastEdge()));
  ui.play.addEventListener("click", () => setPlaying(!playing));
  for (const radio of document.querySelectorAll('input[name="design"]')) {
    radio.addEventListener("change", () => selectDesign(radio.value));
  }
  // Space plays and pauses, the arrows move one edge, unless a field has
  // focus. The version switch counts as no field: after a click on it the
  // arrows still drive the clock instead of changing version.
  document.addEventListener("keydown", (e) => {
    const field = e.target.closest("input, select, textarea") && !e.target.matches('input[type="radio"]');
    if (field || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === " ") {
      e.preventDefault();
      setPlaying(!playing);
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      moveTo(cursor + 1);
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      moveTo(cursor - 1);
    }
  });
  let pending = 0;
  window.addEventListener("resize", () => {
    cancelAnimationFrame(pending);
    pending = requestAnimationFrame(() => { if (trace()) show(); drawGhdlWave(); });
  });
}

let ghdlEdges = null;
function drawGhdlWave() {
  if (!ghdlEdges) return;
  const step = 10;
  drawWave(ui.waveGhdl, { rows: PORT_ROWS, edges: ghdlEdges, step, width: 100 + ghdlEdges.length * step });
  ui.waveGhdl.style.width = `${100 + ghdlEdges.length * step}px`;
}

async function main() {
  // The GHDL waveform does not need WebAssembly.
  fetch("ghdl-testbench4.txt").then((r) => r.text()).then((text) => {
    ghdlEdges = parseGhdlTrace(text);
    drawGhdlWave();
  });
  try {
    const loaded = await Promise.all(Object.entries(DESIGNS).map(async ([k, d]) => [k, await loadDesign(d)]));
    for (const [k, s] of loaded) sims[k] = s;
  } catch (error) {
    ui.result.textContent = `The simulator could not start: ${error.message}`;
    return;
  }
  for (const [k, s] of Object.entries(sims)) {
    const cell = document.getElementById(`cells-${k}`);
    if (cell) cell.textContent = s.cells;
  }
  await loadSvgChart();
  wireControls();
  image = await loadPreset(ui.preset.value);
  showImageFields();
  showChartKind();
  rerun();
}

main();
