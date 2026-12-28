// Draws every screen of a built duskscape.exe into pictures (its hidden --snapshot-... runs: nothing shows, nothing changes)
// and checks them. Needs duskscape. running (the pictures are drawn from its hub's data), or a hub alone on a copy of the
// data: "duskscape.exe --hub-only 4783 --root <copy>", then run this with DUSKSCAPE_HUB_PORT=4783. Plain Node, no packages.
//   node scripts\check-screens.js app\target\release\duskscape.exe            check, and say which screens changed
//   node scripts\check-screens.js app\target\release\duskscape.exe --update   also keep them as the reference pictures
// Fails (exit 1) when a run writes no picture, a picture of one single colour, or one of the wrong size (not the size
// of its reference picture, or of the other main-screen pictures). A screen that merely looks different from its
// reference is only reported: the clock, the song and the PC readout are live, so some change is normal.
// The reference pictures (tests\screens\) show this PC's own apps and wallpaper: they are personal and git-ignored.
// Only give it a build made from this code: an older duskscape.exe that does not know a --snapshot option starts for real.
const fs = require('fs'), path = require('path'), os = require('os'), zlib = require('zlib'), { execFile } = require('child_process');
process.env.DUSKSCAPE_FROZEN = '1'; // (duskscape.exe: a fixed time and song, so pictures compare run to run)
const args = process.argv.slice(2), update = args.includes('--update'), exe = args.find(a => !a.startsWith('--'));
if (!exe || !fs.existsSync(exe)) { console.error('usage: node scripts\\check-screens.js <duskscape.exe> [--update]'); process.exit(2); }
const REFS = path.join(__dirname, '..', 'tests', 'screens'), out = fs.mkdtempSync(path.join(os.tmpdir(), 'duskscape-screens-'));
const CHANGED = 0.005, NEAR = 8;   // report a screen when over 0.5% of its pixels differ, a pixel differing when a colour is off by more than 8 of 255

// sample data for the options that take a file
const widgets = path.join(out, 'widgets.json'), styles = path.join(out, 'styles.json');
fs.writeFileSync(widgets, JSON.stringify({ weather: { place: 'Lisbon', unit: 'c', now: { t: 17, feels: 16, code: 2, day: true }, days: [0, 1, 2, 3].map(i => ({ d: '2026-12-1' + i, code: [2, 61, 3, 0][i], hi: 18 - i, lo: 11 - i })) },
  todo: [{ t: 'Buy milk', d: false }, { t: 'Call the dentist', d: true }, { t: 'Finish the report', d: false }] }));
fs.writeFileSync(styles, JSON.stringify({ hero: { radius: 24, bg: '#0d1626', border: '#1e3a66', borderW: 1 }, apptile: { radius: 18 }, bigclock: { font: 'Bahnschrift', bold: true } }));

// every screen: [name, the options, with FILE where the picture's path goes]. Keep in step with the snapshots in app\src\main.rs.
// (the main screen's: a number straight after FILE is a tile to draw hovered)
const home = (name, ...more) => [name, ['--snapshot-home', 'FILE', ...more], 'home'];
const SCREENS = [
  home('style-mix'), ...['solid', 'neon'].map(s => home('style-' + s, '--set', 'style', s)),
  ...['minimal', 'stage', 'headline', 'blank', 'edge', 'picture'].map(l => home('layout-' + l, '--layout', l)), home('picture-top', '999', '--layout', 'picture'), home('picture-apps', '1', '--layout', 'picture'),
  home('home'), home('home-hover', '2'), home('home-scrolled', '--home-scroll', '300'), home('home-barpad', '--barpad', '48'), home('home-widgets', '--widgets', widgets), home('home-styles', '--styles', styles),
  ...['line', 'left', 'volume', 'round'].map(q => home('queue-' + q, '--queue-style', q)),
  home('music', '--page-media'), home('games', '--page-games'), home('system', '--page-system'), home('sheet-mem', '--sheet', 'mem'), home('sheet-disk', '--sheet', 'disk'),
  home('customize', '--page', 'custom'), ...[0, 1, 2, 3, 4, 5].map(m => home('tweaks-' + m, '--page', 'tweaks', '--tw-mode', String(m))),
  home('search', '--search', 'display'), home('search-list', '--search', '-'), home('search-clipboard', '--search', '-', '--clip'),
  ...['home', 'features', 'taskbar', 'tools', 'system'].map(t => home('settings-' + t, '--settings', t)),
  home('setup', '--setup'), home('setup-look', '--setup', '--setup-step', '0'), home('setup-end', '--setup', '--setup-step', '4'), home('scan-big', '--scan', 'big'), home('scan-dupes', '--scan', 'dupes'), home('edit', '--edit', 'apptile'),
  ['bar', ['--snapshot-bar', '0', 'FILE']],          // (exits with code 127 after writing its picture: known, harmless)
  ['backdrop', ['--snapshot-bg', '0', 'FILE']], ['preview', ['--snapshot-preview', 'FILE']],
  ['pop-menu', ['--snapshot-pop', 'FILE']], ['pop-mixer', ['--snapshot-pop', 'FILE', 'mixer']], ['pop-tray', ['--snapshot-pop', 'FILE', 'tray']],
  ['controls', ['--snapshot-controls', 'FILE']],
];

// A PNG's size and pixels (8-bit, not interlaced: what duskscape. writes), read with zlib alone. null: not a PNG.
function readPng(file) {
  let b; try { b = fs.readFileSync(file); } catch { return null; }
  if (b.length < 33 || b.readUInt32BE(0) !== 0x89504e47) return null;
  const w = b.readUInt32BE(16), h = b.readUInt32BE(20), ch = { 0: 1, 2: 3, 4: 2, 6: 4 }[b[25]];
  if (b[24] !== 8 || !ch || b[28]) return { w, h };   // a kind this does not read: the size only
  const parts = [];
  for (let p = 8; p + 8 <= b.length;) { const n = b.readUInt32BE(p); if (b.toString('latin1', p + 4, p + 8) === 'IDAT') parts.push(b.subarray(p + 8, p + 8 + n)); p += 12 + n; }
  let raw; try { raw = zlib.inflateSync(Buffer.concat(parts)); } catch { return { w, h }; }
  const row = w * ch, px = Buffer.alloc(row * h);
  if (raw.length < (row + 1) * h) return { w, h };
  for (let y = 0; y < h; y++) {   // undo each row's filter (none, left, up, average, Paeth)
    const f = raw[y * (row + 1)], at = y * (row + 1) + 1, o = y * row;
    for (let x = 0; x < row; x++) {
      const a = x >= ch ? px[o + x - ch] : 0, u = y ? px[o + x - row] : 0, c = x >= ch && y ? px[o + x - row - ch] : 0;
      let add = 0;
      if (f === 1) add = a; else if (f === 2) add = u; else if (f === 3) add = (a + u) >> 1;
      else if (f === 4) { const p = a + u - c, pa = Math.abs(p - a), pu = Math.abs(p - u), pc = Math.abs(p - c); add = pa <= pu && pa <= pc ? a : pu <= pc ? u : c; }
      px[o + x] = (raw[at + x] + add) & 255;
    }
  }
  return { w, h, ch, px };
}
const oneColour = p => { for (let i = p.ch; i < p.px.length; i++) if (p.px[i] !== p.px[i % p.ch]) return false; return true; };
// the share of pixels that differ between two pictures of the same size
function differ(a, b) {
  let n = 0;
  for (let i = 0; i < a.px.length; i += a.ch) for (let k = 0; k < a.ch; k++) if (Math.abs(a.px[i + k] - b.px[i + k]) > NEAR) { n++; break; }
  return n / (a.w * a.h);
}

// run them, a few at a time (each waits a few seconds for the hub's data; the Tweaks page up to 25)
const run = ([name, opts]) => new Promise(done => {
  const file = path.join(out, name + '.png');
  execFile(exe, opts.map(o => o === 'FILE' ? file : o), { timeout: 90000, windowsHide: true }, () => done());   // (the exit code says nothing: the picture is the check)
});
(async () => {
  const queue = [...SCREENS];
  await Promise.all([0, 1, 2, 3].map(async () => { while (queue.length) await run(queue.shift()); }));

  const failed = [], changed = [], fresh = [], pics = new Map();
  for (const [name, , kind] of SCREENS) {
    const p = readPng(path.join(out, name + '.png')), ref = readPng(path.join(REFS, name + '.png'));
    if (!p) { failed.push(`${name}: no picture written`); continue; }
    if (!p.px) { failed.push(`${name}: a picture that can't be read (${p.w}x${p.h})`); continue; }
    pics.set(name, p);
    if (oneColour(p)) failed.push(`${name}: one single colour (${p.w}x${p.h})`);
    const first = kind && pics.get(SCREENS.find(s => s[2] === kind && pics.has(s[0]))[0]);   // every main-screen picture is the size of the first
    if (first && (first.w !== p.w || first.h !== p.h)) failed.push(`${name}: wrong size ${p.w}x${p.h}, the other ${kind} pictures are ${first.w}x${first.h}`);
    if (update) continue;
    if (!ref) fresh.push(name);
    else if (ref.w !== p.w || ref.h !== p.h) failed.push(`${name}: wrong size ${p.w}x${p.h}, its reference is ${ref.w}x${ref.h} (a new screen size? run again with --update)`);
    else if (ref.px && ref.ch === p.ch) { const d = differ(p, ref); if (d > CHANGED) changed.push(`${name}: ${(d * 100).toFixed(1)}% of its pixels`); }
  }
  if (update && !failed.length) { fs.mkdirSync(REFS, { recursive: true }); for (const name of pics.keys()) fs.copyFileSync(path.join(out, name + '.png'), path.join(REFS, name + '.png')); }

  console.log(`${SCREENS.length} screens run, ${failed.length} failed` + (update ? (failed.length ? ' (references NOT saved)' : `, saved as references in ${REFS}`) : `, ${changed.length} changed, ${fresh.length} without a reference`));
  for (const f of failed) console.log('FAILED   ' + f);
  for (const c of changed) console.log('changed  ' + c);
  if (fresh.length) console.log('no reference yet (run with --update): ' + fresh.join(', '));
  if (failed.length || changed.length) console.log('the pictures are in ' + out); else fs.rmSync(out, { recursive: true, force: true });
  process.exit(failed.length ? 1 : 0);
})();
