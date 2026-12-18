// The image in memory, drawn as a grid of pixels, with an extra row for the
// byte after the image. Painting calls onPaint(index, erase).

const COLORS = { hit: "#2f7d4f", box: "#c26a00", now: "#1f5fbf", muted: "#5b5a55", veil: "rgb(244 242 236 / .72)" };
// The image takes at most about a third of the window's height, so that the
// controls and the waveform fit on the same screen.
const maxHeight = () => Math.max(160, Math.min(440, window.innerHeight * 0.36));

export class Grid {
  constructor(canvas, onPaint) {
    this.canvas = canvas;
    this.onPaint = onPaint;
    this.layout = null;
    this.painting = null;
    canvas.addEventListener("contextmenu", (e) => e.preventDefault());
    canvas.addEventListener("pointerdown", (e) => {
      canvas.setPointerCapture(e.pointerId);
      this.painting = e.button === 2 || e.shiftKey ? "erase" : "paint";
      this.paintAt(e);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (this.painting) this.paintAt(e);
    });
    const stop = () => { this.painting = null; };
    canvas.addEventListener("pointerup", stop);
    canvas.addEventListener("pointercancel", stop);
  }

  paintAt(event) {
    const l = this.layout;
    if (!l) return;
    const rect = this.canvas.getBoundingClientRect();
    const c = Math.floor((event.clientX - rect.left - l.x) / l.cell);
    const r = Math.floor((event.clientY - rect.top - l.y) / l.cell);
    if (c < 0 || r < 0 || c >= l.columns || r >= l.rows) return;
    this.onPaint(r * l.columns + c, this.painting === "erase");
  }

  // image: { columns, rows, threshold, pixels, after }
  // view: { address, rect: {r0, r1, c0, c1} | null,
  //         sides: {top, bottom, left, right} (null when not known yet),
  //         read: first-read edge per pixel, cursor }
  draw(image, view) {
    const width = this.canvas.clientWidth || 300;
    const columns = Math.max(image.columns, 1);
    const rows = image.rows + 1; // plus the byte after the image
    const cell = Math.max(1, Math.min(width / columns, maxHeight() / rows, 40));
    const height = Math.ceil(cell * rows) + 22;
    const ratio = window.devicePixelRatio || 1;
    this.canvas.width = Math.round(width * ratio);
    this.canvas.height = Math.round(height * ratio);
    this.canvas.style.height = `${height}px`;
    const ctx = this.canvas.getContext("2d");
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    const x = Math.floor((width - cell * columns) / 2);
    const y = 0;
    this.layout = { x, y, cell, columns: image.columns, rows: image.rows };

    // Shades are scaled to the brightest byte, so that images with small
    // values (the 2018 testbenches use 0 to 31) stay readable.
    const brightest = Math.max(1, image.after, ...image.pixels);
    const shade = (v) => Math.round((v / brightest) * 255);
    const wasRead = (index) => view && view.read[index] >= 0 && view.read[index] <= view.cursor;
    const cellAt = (index, cx, cy, value) => {
      const v = shade(value);
      ctx.fillStyle = `rgb(${v} ${v} ${v})`;
      ctx.fillRect(cx, cy, Math.ceil(cell), Math.ceil(cell));
      if (!wasRead(index)) {
        ctx.fillStyle = COLORS.veil;
        ctx.fillRect(cx, cy, Math.ceil(cell), Math.ceil(cell));
      }
    };

    for (let r = 0; r < image.rows; r++) {
      for (let c = 0; c < image.columns; c++) {
        const index = r * image.columns + c;
        const cx = x + c * cell;
        const cy = y + r * cell;
        cellAt(index, cx, cy, image.pixels[index]);
        if (image.pixels[index] >= image.threshold && cell >= 4) {
          ctx.strokeStyle = COLORS.hit;
          ctx.lineWidth = Math.max(1, cell / 8);
          const inset = ctx.lineWidth;
          ctx.strokeRect(cx + inset, cy + inset, cell - 2 * inset, cell - 2 * inset);
        }
      }
    }

    // The byte after the image, in the first cell of the extra row.
    const afterY = y + image.rows * cell;
    cellAt(image.pixels.length, x, afterY, image.after);
    ctx.setLineDash([3, 3]);
    ctx.strokeStyle = COLORS.muted;
    ctx.lineWidth = 1;
    ctx.strokeRect(x + 0.5, afterY + 0.5, cell - 1, cell - 1);
    ctx.setLineDash([]);
    ctx.fillStyle = COLORS.muted;
    ctx.font = "12px system-ui, sans-serif";
    ctx.textBaseline = "top";
    ctx.fillText("↑ byte after the image", x, afterY + cell + 4);

    if (!view) return;
    ctx.strokeStyle = COLORS.box;
    ctx.lineWidth = 2;
    const { rect, sides } = view;
    if (rect) {
      ctx.strokeRect(
        x + rect.c0 * cell - 1, y + rect.r0 * cell - 1,
        (rect.c1 - rect.c0 + 1) * cell + 2, (rect.r1 - rect.r0 + 1) * cell + 2,
      );
    } else if (sides) {
      // Each side found so far, as a line across the image.
      const gridW = image.columns * cell;
      const gridH = image.rows * cell;
      ctx.beginPath();
      if (sides.top !== null) { ctx.moveTo(x, y + sides.top * cell); ctx.lineTo(x + gridW, y + sides.top * cell); }
      if (sides.bottom !== null) { ctx.moveTo(x, y + (sides.bottom + 1) * cell); ctx.lineTo(x + gridW, y + (sides.bottom + 1) * cell); }
      if (sides.left !== null) { ctx.moveTo(x + sides.left * cell, y); ctx.lineTo(x + sides.left * cell, y + gridH); }
      if (sides.right !== null) { ctx.moveTo(x + (sides.right + 1) * cell, y); ctx.lineTo(x + (sides.right + 1) * cell, y + gridH); }
      ctx.stroke();
    }
    if (view.address !== null && view.address >= 5 && image.columns > 0) {
      const index = view.address - 5;
      const r = Math.floor(index / image.columns);
      const c = index % image.columns;
      if (r <= image.rows) {
        ctx.strokeStyle = COLORS.now;
        ctx.lineWidth = 2.5;
        ctx.strokeRect(x + c * cell - 1, y + r * cell - 1, cell + 2, cell + 2);
      }
    }
  }
}
