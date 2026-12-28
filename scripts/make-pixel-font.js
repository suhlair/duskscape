// Makes assets\fonts\DuskscapePixel.ttf, duskscape.'s own pixel font (5 x 7 squares a letter; small letters look like capitals): node scripts\make-pixel-font.js
const G = {
  '0': '01110 10001 10011 10101 11001 10001 01110', '1': '00100 01100 00100 00100 00100 00100 01110', '2': '01110 10001 00001 00110 01000 10000 11111', '3': '01110 10001 00001 00110 00001 10001 01110', '4': '00010 00110 01010 10010 11111 00010 00010',
  '5': '11111 10000 11110 00001 00001 10001 01110', '6': '00110 01000 10000 11110 10001 10001 01110', '7': '11111 00001 00010 00100 01000 01000 01000', '8': '01110 10001 10001 01110 10001 10001 01110', '9': '01110 10001 10001 01111 00001 00010 01100',
  A: '01110 10001 10001 11111 10001 10001 10001', B: '11110 10001 10001 11110 10001 10001 11110', C: '01110 10001 10000 10000 10000 10001 01110', D: '11110 10001 10001 10001 10001 10001 11110', E: '11111 10000 10000 11110 10000 10000 11111', F: '11111 10000 10000 11110 10000 10000 10000', G: '01110 10001 10000 10111 10001 10001 01110',
  H: '10001 10001 10001 11111 10001 10001 10001', I: '111 010 010 010 010 010 111', J: '00111 00010 00010 00010 00010 10010 01100', K: '10001 10010 10100 11000 10100 10010 10001', L: '10000 10000 10000 10000 10000 10000 11111', M: '10001 11011 10101 10101 10001 10001 10001', N: '10001 11001 10101 10011 10001 10001 10001',
  O: '01110 10001 10001 10001 10001 10001 01110', P: '11110 10001 10001 11110 10000 10000 10000', Q: '01110 10001 10001 10001 10101 10010 01101', R: '11110 10001 10001 11110 10100 10010 10001', S: '01111 10000 10000 01110 00001 00001 11110', T: '11111 00100 00100 00100 00100 00100 00100', U: '10001 10001 10001 10001 10001 10001 01110',
  V: '10001 10001 10001 10001 10001 01010 00100', W: '10001 10001 10001 10101 10101 11011 10001', X: '10001 10001 01010 00100 01010 10001 10001', Y: '10001 10001 01010 00100 00100 00100 00100', Z: '11111 00001 00010 00100 01000 10000 11111',
  ' ': '000 000 000 000 000 000 000', ':': '0 0 1 0 1 0 0', '.': '0 0 0 0 0 0 1', ',': '00 00 00 00 00 01 10', '-': '000 000 000 111 000 000 000', '/': '00001 00010 00010 00100 01000 01000 10000', '!': '1 1 1 1 1 0 1', '?': '01110 10001 00001 00110 00100 00000 00100', "'": '1 1 0 0 0 0 0', '%': '11001 11001 00010 00100 01000 10011 10011', '+': '00000 00100 00100 11111 00100 00100 00000', '&': '01100 10010 10100 01000 10101 10010 01101', '(': '01 10 10 10 10 10 01', ')': '10 01 01 01 01 01 10', '\u00b0': '010 101 010 000 000 000 000', '\u00b7': '0 0 0 1 0 0 0',
};
const U = 100, EM = 1000; // font units a square; seven squares stand 700 high
const u16 = v => { const b = Buffer.alloc(2); b.writeUInt16BE(v & 0xffff); return b; }, u32 = v => { const b = Buffer.alloc(4); b.writeUInt32BE(v >>> 0); return b; }, cat = (...a) => Buffer.concat(a.flat()), words = (...v) => cat(v.map(u16));
// a glyph: each run of squares in a row is one box, so nothing overlaps
function glyph(rows) {
  const box = []; rows.forEach((r, y) => { for (const m of r.matchAll(/1+/g)) box.push([m.index * U, (6 - y) * U, (m.index + m[0].length) * U, (7 - y) * U]); });
  if (!box.length) return { data: Buffer.alloc(0), box, x: [0, 0, 0, 0] };
  const x = [Math.min(...box.map(b => b[0])), Math.min(...box.map(b => b[1])), Math.max(...box.map(b => b[2])), Math.max(...box.map(b => b[3]))];
  const pts = box.flatMap(([a, b, c, d]) => [[a, b], [a, d], [c, d], [c, b]]); let px = 0, py = 0; const xs = [], ys = [];
  for (const [a, b] of pts) { xs.push(a - px); ys.push(b - py); px = a; py = b; }
  let data = cat(words(box.length, ...x), words(...box.map((_, i) => i * 4 + 3)), u16(0), Buffer.alloc(pts.length, 1), words(...xs), words(...ys)); while (data.length % 4) data = cat(data, Buffer.alloc(1));
  return { data, box, x };
}
const chars = Object.keys(G).sort((a, b) => a.charCodeAt(0) - b.charCodeAt(0)), glyphs = [['11111', '10001', '10001', '10001', '10001', '10001', '11111'], ...chars.map(c => G[c].split(' '))];
if (glyphs.some(g => g.length !== 7 || g.some(r => r.length !== g[0].length))) throw Error('a letter is not 7 even rows');
const made = glyphs.map(glyph), adv = glyphs.map(g => (g[0].length + 1) * U), map = new Map(chars.map((c, i) => [c.charCodeAt(0), i + 1])); for (let c = 65; c < 91; c++) map.set(c + 32, map.get(c)); map.set(0xa0, map.get(32));
const codes = [...map.keys()].sort((a, b) => a - b), n = codes.length + 1, p2 = 2 ** Math.floor(Math.log2(n)); // one segment a character, and the closing one
const sub = cat(words(n * 2, p2 * 2, Math.log2(p2), n * 2 - p2 * 2), words(...codes, 0xffff), u16(0), words(...codes, 0xffff), words(...codes.map(c => map.get(c) - c), 1), words(...Array(n).fill(0)));
const cmap = cat(words(0, 1, 3, 1), u32(12), words(4, sub.length + 6, 0), sub);
let at = 0; const loca = [0]; for (const m of made) loca.push(at += m.data.length);
const text = ['Made for duskscape. by suhlair', 'Duskscape Pixel', 'Regular', 'Duskscape Pixel 1.0', 'Duskscape Pixel', 'Version 1.0', 'DuskscapePixel'], strs = text.map(t => cat([...t].map(c => u16(c.charCodeAt(0))))); let off = 0;
const name = cat(words(0, text.length, 6 + 12 * text.length), text.map((_, i) => { const r = words(3, 1, 0x409, i, strs[i].length, off); off += strs[i].length; return r; }), strs);
const pts = Math.max(...made.map(m => m.box.length * 4)), con = Math.max(...made.map(m => m.box.length));
const T = {
  'OS/2': cat(words(4, 550, 400, 5, 0, 650, 600, 0, 75, 650, 600, 0, 350, 50, 300, 0), Buffer.alloc(10), u32(1), u32(0), u32(0), u32(0), Buffer.from('SUHL'), words(0x40, 32, 0xffff, 800, -200, 0, 900, 200), u32(1), u32(0), words(500, 700, 0, 32, 1)),
  cmap, glyf: cat(made.map(m => m.data)), head: cat(u32(0x10000), u32(0x10000), u32(0), u32(0x5f0f3cf5), words(0xb, EM), Buffer.alloc(16), words(0, 0, 600, 700, 0, 8, 2, 1, 0)),
  hhea: cat(u32(0x10000), words(900, -200, 0, 600, 0, 0, 600, 1, 0, 0, 0, 0, 0, 0, 0, glyphs.length)), hmtx: cat(made.map((m, i) => words(adv[i], m.x[0]))), loca: cat(loca.map(u32)), maxp: cat(u32(0x10000), words(glyphs.length, pts, con, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0)), name, post: cat(u32(0x30000), u32(0), words(-100, 50), u32(0), u32(0), u32(0), u32(0), u32(0)),
};
const sum = b => { let s = 0; const p = cat(b, Buffer.alloc((4 - b.length % 4) % 4)); for (let i = 0; i < p.length; i += 4) s = (s + p.readUInt32BE(i)) >>> 0; return s; };
const tags = Object.keys(T).sort((a, b) => a < b ? -1 : 1), t2 = 2 ** Math.floor(Math.log2(tags.length)); let o = 12 + 16 * tags.length, dir = cat(u32(0x10000), words(tags.length, t2 * 16, Math.log2(t2), tags.length * 16 - t2 * 16)), body = Buffer.alloc(0);
for (const t of tags) { const b = T[t]; dir = cat(dir, Buffer.from(t), u32(sum(b)), u32(o), u32(b.length)); const p = cat(b, Buffer.alloc((4 - b.length % 4) % 4)); body = cat(body, p); o += p.length; }
const file = cat(dir, body), headAt = dir.length + tags.slice(0, tags.indexOf('head')).reduce((a, t) => a + Math.ceil(T[t].length / 4) * 4, 0); file.writeUInt32BE((0xb1b0afba - sum(file)) >>> 0, headAt + 8);
const out = require('path').join(__dirname, '..', 'assets', 'fonts', 'DuskscapePixel.ttf'); require('fs').writeFileSync(out, file); console.log(out, file.length, 'bytes,', chars.length, 'characters');
