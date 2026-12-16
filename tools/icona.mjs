// Genera crates/fantino-app/icons/icon.ico, l'icona dell'eseguibile (REQ-184), da fantino-riquadro.svg, senza
// programmi esterni. Legge solo ciò che usa quel file: `rect` con `rx`, `fill`, `stroke` e `stroke-width`, `g` con
// `transform="translate(x y) scale(s)"` e `path` con `fill`, `fill-rule` e comandi M, L, H, V, Q, C e Z.
// Uso: node tools/icona.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { deflateSync, crc32 } from "node:zlib";
import { join } from "node:path";

const DIR = join(import.meta.dirname, "..", "crates", "fantino-app", "icons");
const SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256];
/** Righe di campionamento per pixel: in orizzontale la copertura è esatta. */
const SUB = 16;

const attr = (tag, name) => new RegExp(`\\s${name}="([^"]*)"`).exec(tag)?.[1];
const color = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

/** Percorso SVG come poligoni, uno per sottopercorso. */
function polygons(d) {
  const tokens = d.match(/[a-zA-Z]|-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?/g);
  const out = [];
  let i = 0, cmd = "", x = 0, y = 0, sx = 0, sy = 0, poly;
  const num = () => Number(tokens[i++]);
  const curve = (pts, at) => {
    for (let k = 1; k <= 24; k++) out.at(-1).push(at(k / 24, pts));
  };
  while (i < tokens.length) {
    if (/[a-zA-Z]/.test(tokens[i])) cmd = tokens[i++];
    const rel = cmd === cmd.toLowerCase();
    const ox = rel ? x : 0, oy = rel ? y : 0;
    switch (cmd.toUpperCase()) {
      case "M":
        x = ox + num(); y = oy + num(); sx = x; sy = y;
        out.push((poly = [[x, y]]));
        cmd = rel ? "l" : "L";
        break;
      case "L": x = ox + num(); y = oy + num(); poly.push([x, y]); break;
      case "H": x = (rel ? x : 0) + num(); poly.push([x, y]); break;
      case "V": y = (rel ? y : 0) + num(); poly.push([x, y]); break;
      case "Q": {
        const p = [[x, y], [ox + num(), oy + num()], [ox + num(), oy + num()]];
        curve(p, (t, [a, b, c]) => [0, 1].map((n) => (1 - t) ** 2 * a[n] + 2 * (1 - t) * t * b[n] + t ** 2 * c[n]));
        [x, y] = p[2];
        break;
      }
      case "C": {
        const p = [[x, y], [ox + num(), oy + num()], [ox + num(), oy + num()], [ox + num(), oy + num()]];
        curve(p, (t, [a, b, c, e]) => [0, 1].map((n) => (1 - t) ** 3 * a[n] + 3 * (1 - t) ** 2 * t * b[n] + 3 * (1 - t) * t ** 2 * c[n] + t ** 3 * e[n]));
        [x, y] = p[3];
        break;
      }
      case "Z": x = sx; y = sy; break;
      default: throw new Error(`comando non gestito: ${cmd}`);
    }
  }
  return out;
}

/** Rettangolo con gli angoli arrotondati, allargato di `grow` per lato. */
function roundRect(x, y, w, h, r, grow) {
  [x, y, w, h, r] = [x - grow, y - grow, w + 2 * grow, h + 2 * grow, Math.max(r + grow, 0)];
  const pts = [];
  const corner = (cx, cy, from) => {
    for (let k = 0; k <= 12; k++) {
      const a = ((from + (k * 90) / 12) * Math.PI) / 180;
      pts.push([cx + r * Math.cos(a), cy + r * Math.sin(a)]);
    }
  };
  corner(x + w - r, y + r, -90);
  corner(x + w - r, y + h - r, 0);
  corner(x + r, y + h - r, 90);
  corner(x + r, y + r, 180);
  return [pts];
}

/** Forme da dipingere in ordine: poligoni, regola di riempimento e colore. */
function shapes(svg) {
  const out = [];
  let move = [0, 0, 1];
  for (const tag of svg.match(/<(?:rect|path|g)\b[^>]*>/g)) {
    if (tag.startsWith("<rect")) {
      const [x, y, w, h, r] = ["x", "y", "width", "height", "rx"].map((n) => Number(attr(tag, n) ?? 0));
      const stroke = attr(tag, "stroke");
      const half = stroke ? Number(attr(tag, "stroke-width")) / 2 : 0;
      if (stroke) out.push({ polys: roundRect(x, y, w, h, r, half), even: false, rgb: color(stroke) });
      out.push({ polys: roundRect(x, y, w, h, r, -half), even: false, rgb: color(attr(tag, "fill")) });
    } else if (tag.startsWith("<g")) {
      const t = /translate\(([-\d.]+)[ ,]+([-\d.]+)\)\s*scale\(([-\d.]+)\)/.exec(attr(tag, "transform") ?? "");
      if (!t) throw new Error(`trasformazione non gestita: ${tag}`);
      move = t.slice(1).map(Number);
    } else {
      const [tx, ty, s] = move;
      const polys = polygons(attr(tag, "d")).map((p) => p.map(([x, y]) => [tx + x * s, ty + y * s]));
      out.push({ polys, even: attr(tag, "fill-rule") === "evenodd", rgb: color(attr(tag, "fill")) });
    }
  }
  return out;
}

/** Copertura di ogni pixel, da 0 a 1. */
function coverage(polys, even, size, scale) {
  const cov = new Float32Array(size * size);
  const edges = polys.flatMap((p) => p.map((a, k) => [a, p[(k + 1) % p.length]]))
    .map(([[x0, y0], [x1, y1]]) => [x0 * scale, y0 * scale, x1 * scale, y1 * scale]);
  for (let row = 0; row < size * SUB; row++) {
    const y = (row + 0.5) / SUB;
    const hits = [];
    for (const [x0, y0, x1, y1] of edges) {
      if ((y0 <= y) === (y1 <= y)) continue;
      hits.push([x0 + ((y - y0) / (y1 - y0)) * (x1 - x0), y1 > y0 ? 1 : -1]);
    }
    hits.sort((a, b) => a[0] - b[0]);
    let wind = 0;
    for (let k = 0; k < hits.length - 1; k++) {
      wind = even ? wind ^ 1 : wind + hits[k][1];
      if (!wind) continue;
      const a = Math.max(hits[k][0], 0), b = Math.min(hits[k + 1][0], size);
      const line = Math.floor(row / SUB) * size;
      for (let px = Math.floor(a); px < b; px++) cov[line + px] += (Math.min(b, px + 1) - Math.max(a, px)) / SUB;
    }
  }
  return cov;
}

function png(size, rgba) {
  const chunk = (type, data) => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(data.length);
    head.write(type, 4, "latin1");
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])));
    return Buffer.concat([head, data, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr.set([8, 6, 0, 0, 0], 8);
  const raw = Buffer.alloc(size * (size * 4 + 1));
  for (let y = 0; y < size; y++) rgba.copy(raw, y * (size * 4 + 1) + 1, y * size * 4, (y + 1) * size * 4);
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  return Buffer.concat([sig, chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
}

function render(svg, size) {
  const view = Number(/viewBox="0 0 ([\d.]+)/.exec(svg)[1]);
  // Colore con trasparenza premoltiplicata, poi diviso per l'opacità.
  const acc = new Float32Array(size * size * 4);
  for (const s of shapes(svg)) {
    const cov = coverage(s.polys, s.even, size, size / view);
    for (let p = 0; p < size * size; p++) {
      const a = Math.min(cov[p], 1);
      for (let c = 0; c < 3; c++) acc[p * 4 + c] = (s.rgb[c] / 255) * a + acc[p * 4 + c] * (1 - a);
      acc[p * 4 + 3] = a + acc[p * 4 + 3] * (1 - a);
    }
  }
  const rgba = Buffer.alloc(size * size * 4);
  for (let p = 0; p < size * size; p++) {
    const a = acc[p * 4 + 3];
    for (let c = 0; c < 3; c++) rgba[p * 4 + c] = a ? Math.round((acc[p * 4 + c] / a) * 255) : 0;
    rgba[p * 4 + 3] = Math.round(a * 255);
  }
  return png(size, rgba);
}

const svg = readFileSync(join(DIR, "fantino-riquadro.svg"), "utf8");
const images = SIZES.map((s) => render(svg, s));
const head = Buffer.alloc(6 + 16 * SIZES.length);
head.writeUInt16LE(1, 2);
head.writeUInt16LE(SIZES.length, 4);
let offset = head.length;
SIZES.forEach((s, k) => {
  const e = 6 + 16 * k;
  head[e] = head[e + 1] = s % 256;
  head.writeUInt16LE(1, e + 4);
  head.writeUInt16LE(32, e + 6);
  head.writeUInt32LE(images[k].length, e + 8);
  head.writeUInt32LE(offset, e + 12);
  offset += images[k].length;
});
writeFileSync(join(DIR, "icon.ico"), Buffer.concat([head, ...images]));
// Con un argomento si salvano anche le immagini, per guardarle.
if (process.argv[2]) SIZES.forEach((s, k) => writeFileSync(join(process.argv[2], `icona-${s}.png`), images[k]));
console.log(`icon.ico: ${SIZES.join(", ")} pixel, ${offset} byte`);
