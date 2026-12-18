// Draws a waveform: one row per signal, one column per rising edge.
// Each edge object holds the port values the component drove at that edge.

const ROW = 26;
const LABEL = 92;
const COLORS = { ink: "#1e1e1c", muted: "#8a877e", rule: "#e2ded3", undefined: "#b9b4a6", marker: "#c26a00" };

export const PORT_ROWS = [
  { name: "clk", kind: "clock" },
  { name: "o_en", key: "en", kind: "bit" },
  { name: "o_we", key: "we", kind: "bit" },
  { name: "o_address", key: "address", kind: "bus" },
  { name: "i_data", key: "dataIn", kind: "bus" },
  { name: "o_data", key: "data", kind: "bus" },
  { name: "o_done", key: "done", kind: "bit" },
];

function fit(canvas, width, height) {
  const ratio = window.devicePixelRatio || 1;
  canvas.width = Math.round(width * ratio);
  canvas.height = Math.round(height * ratio);
  canvas.style.height = `${height}px`;
  const ctx = canvas.getContext("2d");
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  return ctx;
}

function drawBit(ctx, values, y, step) {
  const high = y + 5;
  const low = y + ROW - 7;
  let previous;
  values.forEach((v, i) => {
    const x = LABEL + i * step;
    if (v === null) {
      ctx.strokeStyle = COLORS.undefined;
      ctx.beginPath();
      ctx.moveTo(x, (high + low) / 2);
      ctx.lineTo(x + step, (high + low) / 2);
      ctx.stroke();
      previous = undefined;
      return;
    }
    const level = v ? high : low;
    ctx.strokeStyle = COLORS.ink;
    ctx.beginPath();
    if (previous !== undefined && previous !== v) {
      ctx.moveTo(x, v ? low : high);
      ctx.lineTo(x, level);
    } else {
      ctx.moveTo(x, level);
    }
    ctx.lineTo(x + step, level);
    ctx.stroke();
    previous = v;
  });
}

function drawBus(ctx, values, y, step, format) {
  const top = y + 4;
  const bottom = y + ROW - 6;
  const mid = (top + bottom) / 2;
  let start = 0;
  for (let i = 1; i <= values.length; i++) {
    if (i < values.length && values[i] === values[start]) continue;
    const x0 = LABEL + start * step;
    const x1 = LABEL + i * step;
    const v = values[start];
    const slant = Math.min(3, (x1 - x0) / 2);
    if (v === null) {
      ctx.strokeStyle = COLORS.undefined;
      ctx.beginPath();
      ctx.moveTo(x0, mid);
      ctx.lineTo(x1, mid);
      ctx.stroke();
    } else {
      ctx.strokeStyle = COLORS.ink;
      ctx.beginPath();
      ctx.moveTo(x0, mid);
      ctx.lineTo(x0 + slant, top);
      ctx.lineTo(x1 - slant, top);
      ctx.lineTo(x1, mid);
      ctx.lineTo(x1 - slant, bottom);
      ctx.lineTo(x0 + slant, bottom);
      ctx.closePath();
      ctx.stroke();
      const text = format(v);
      if (ctx.measureText(text).width + 6 < x1 - x0) {
        ctx.fillStyle = COLORS.ink;
        ctx.fillText(text, (x0 + x1) / 2, mid);
      }
    }
    start = i;
  }
}

// rows: PORT_ROWS, optionally with an extra { name, key, kind: "bus", format } row.
// edges: array of edge objects. first: index of edges[0] in the whole run.
// marker: index (in the whole run) to highlight, or null.
export function drawWave(canvas, { rows, edges, first = 0, step, width, marker = null }) {
  const height = rows.length * ROW + 18;
  const ctx = fit(canvas, width, height);
  ctx.clearRect(0, 0, width, height);
  ctx.font = "12px ui-monospace, Consolas, monospace";
  ctx.textBaseline = "middle";
  ctx.lineWidth = 1.2;

  if (marker !== null) {
    const x = LABEL + (marker - first) * step;
    ctx.fillStyle = "rgb(194 106 0 / .12)";
    ctx.fillRect(x, 0, step, height - 16);
  }

  rows.forEach((row, r) => {
    const y = r * ROW;
    ctx.strokeStyle = COLORS.rule;
    ctx.beginPath();
    ctx.moveTo(0, y + ROW - 0.5);
    ctx.lineTo(width, y + ROW - 0.5);
    ctx.stroke();
    ctx.fillStyle = COLORS.muted;
    ctx.textAlign = "left";
    ctx.fillText(row.name, 6, y + ROW / 2 - 1);
    ctx.textAlign = "center";
    if (row.kind === "clock") {
      ctx.strokeStyle = COLORS.ink;
      ctx.beginPath();
      edges.forEach((_, i) => {
        const x = LABEL + i * step;
        ctx.moveTo(x, y + ROW - 7);
        ctx.lineTo(x, y + 5);
        ctx.lineTo(x + step / 2, y + 5);
        ctx.lineTo(x + step / 2, y + ROW - 7);
        ctx.lineTo(x + step, y + ROW - 7);
      });
      ctx.stroke();
    } else if (row.kind === "bit") {
      drawBit(ctx, edges.map((e) => e[row.key]), y, step);
    } else {
      drawBus(ctx, edges.map((e) => e[row.key]), y, step, row.format || String);
    }
  });

  // Edge numbers along the bottom.
  ctx.fillStyle = COLORS.muted;
  ctx.textAlign = "left";
  const every = Math.max(1, Math.ceil(48 / step));
  for (let i = 0; i < edges.length; i++) {
    const n = first + i;
    if (n % every === 0) ctx.fillText(String(n), LABEL + i * step + 2, height - 8);
  }
}
